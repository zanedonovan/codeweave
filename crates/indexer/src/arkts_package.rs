//! An ordinary ArkTS private field initialized with an explicitly imported
//! nominal class. No runtime receiver or implicit OHPM entry guessing.
mod events;
mod route;
mod state;
pub(crate) use route::Publication as RoutePublication;
pub(crate) fn route_source(path: &str) -> bool { route::source_path(path) }
#[cfg(target_os = "linux")]
pub(crate) fn route_config_name(name: &str) -> bool { route::config_name(name) }
pub(crate) const MAX_ROUTE_CAPTURES: usize = route::MAX_PAGES;
use crate::{es_modules::Modules, project_paths::Paths};
use cg_core::{Edge, GraphFile, Node as GraphNode, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn field<'s>(n: Node<'_>, k: &str, s: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(k)?, s))
}
fn tok(n: Node<'_>, k: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|x| x.kind() == k)
}
fn at(n: Node<'_>, s: &str) -> (u32, u32) {
    let pos = n.start_position();
    (
        pos.row as u32 + 1,
        s[n.start_byte() - pos.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn one<T>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let v = values.next()?;
    values.next().is_none().then_some(v)
}
fn declaration(n: Node<'_>) -> Node<'_> {
    n.child_by_field_name("declaration").unwrap_or(n)
}
fn class(n: Node<'_>) -> bool {
    n.kind() == "class_declaration"
        && !tok(n, "class_heritage")
        && !tok(n, "decorator")
        && n.child_by_field_name("type_parameters").is_none()
}
fn ordinary_method(n: Node<'_>) -> bool {
    n.kind() == "method_definition"
        && ![
            "static",
            "get",
            "set",
            "abstract",
            "decorator",
            "async",
            "*",
        ]
        .iter()
        .any(|k| tok(n, k))
        && n.child_by_field_name("type_parameters").is_none()
        && n.child_by_field_name("name")
            .is_some_and(|x| x.kind() == "property_identifier")
        && n.child_by_field_name("body")
            .is_some_and(|x| x.kind() == "statement_block")
}
fn visible(n: Node<'_>, s: &str) -> bool {
    children(n)
        .filter(|c| c.kind() == "accessibility_modifier")
        .all(|c| text(c, s) == "public")
}
fn arity(n: Node<'_>, s: &str) -> Option<usize> {
    let p = n.child_by_field_name("parameters")?;
    let count = children(p).count();
    (count <= 32
        && children(p).all(|c| {
            c.kind() == "required_parameter"
                && c.child_by_field_name("pattern")
                    .is_some_and(|p| p.kind() == "identifier" && text(p, s) != "this")
                && c.child_by_field_name("value").is_none()
        }))
    .then_some(count)
}
type Anchor<'a> = (&'a str, &'a str, u32, u32);
struct Facts<'a> {
    nodes: BTreeMap<Anchor<'a>, Option<&'a GraphNode>>,
    refs: BTreeMap<Anchor<'a>, Option<(usize, &'a Reference)>>,
}
impl<'a> Facts<'a> {
    fn new(f: &'a GraphFile) -> Self {
        let mut nodes = BTreeMap::new();
        let mut refs = BTreeMap::new();
        let mut counts = BTreeMap::<&str, usize>::new();
        for n in &f.nodes {
            *counts.entry(n.id.as_str()).or_default() += 1;
        }

        for n in f.nodes.iter().filter(|n| {
            matches!(n.kind.as_str(), "class" | "struct" | "method" | "property")
                && counts.get(n.id.as_str()) == Some(&1)
        }) {
            nodes
                .entry((
                    n.kind.as_str(),
                    n.name.as_str(),
                    n.start_line,
                    n.start_column,
                ))
                .and_modify(|v| *v = None)
                .or_insert(Some(n));
        }
        for (ix, r) in f.references.iter().enumerate().filter(|(_, r)| {
            matches!(r.reference_kind.as_str(), "calls" | "references")
                && r.source_file_path.as_deref().is_none_or(|p| p == f.path)
                && counts.get(r.from_node_id.as_str()) == Some(&1)
        }) {
            refs.entry((
                r.reference_kind.as_str(),
                r.reference_name.as_str(),
                r.line,
                r.column,
            ))
            .and_modify(|v| *v = None)
            .or_insert(Some((ix, r)));
        }
        Self { nodes, refs }
    }
    fn node(&self, k: &str, n: Node<'_>, s: &str, name: &str) -> Option<&'a GraphNode> {
        let (line, col) = at(n, s);
        self.nodes.get(&(k, name, line, col)).copied().flatten()
    }
    fn reference(
        &self,
        n: Node<'_>,
        s: &str,
        k: &str,
        name: &str,
    ) -> Option<(usize, &'a Reference)> {
        let (line, col) = at(n, s);
        self.refs.get(&(k, name, line, col)).copied().flatten()
    }
}
fn receiver_shape<'s>(n: Node<'_>, s: &'s str) -> Option<(&'s str, &'s str)> {
    if n.kind() != "call_expression" {
        return None;
    }
    let outer = n.child_by_field_name("function")?;
    let inner = outer.child_by_field_name("object")?;
    if [inner, outer].iter().any(|x| {
        x.kind() != "member_expression"
            || x.child_by_field_name("property")
                .is_none_or(|p| p.kind() != "property_identifier")
    }) || inner.child_by_field_name("object")?.kind() != "this"
    {
        return None;
    }
    Some((field(inner, "property", s)?, field(outer, "property", s)?))
}
fn receiver<'s>(n: Node<'_>, s: &'s str) -> Option<(&'s str, &'s str, usize)> {
    let (prop, method) = receiver_shape(n, s)?;
    if n.child_by_field_name("type_arguments").is_some() || tok(n, "?.") {
        return None;
    }
    let outer = n.child_by_field_name("function")?;
    let inner = outer.child_by_field_name("object")?;
    if [inner, outer]
        .iter()
        .any(|x| x.child_by_field_name("optional_chain").is_some() || tok(*x, "?."))
    {
        return None;
    }
    let args = n.child_by_field_name("arguments")?;
    let count = children(args).count();
    if count > 32 || children(args).any(|x| x.kind() == "spread_element") {
        return None;
    }
    Some((prop, method, count))
}
fn contains(parent: Node<'_>, child: Node<'_>) -> bool {
    parent.start_byte() <= child.start_byte() && child.end_byte() <= parent.end_byte()
}
/// For this bounded profile, using the receiver as a value, computed indexing
/// on this, or assignment through this.field is not a stable field certificate.
#[derive(Default)]
struct Safety<'s> {
    opaque: bool,
    blocked: BTreeSet<&'s str>,
}
impl<'s> Safety<'s> {
    fn scan(c: Node<'_>, s: &'s str) -> Self {
        let mut result = Self::default();
        let mut stack = vec![c];
        while let Some(n) = stack.pop() {
            if n.kind() == "this" {
                let Some(p) = n.parent() else {
                    result.opaque = true;
                    break;
                };
                if p.kind() != "member_expression" || p.child_by_field_name("object") != Some(n) {
                    result.opaque = true;
                    break;
                }
                let Some(prop) = field(p, "property", s) else {
                    result.opaque = true;
                    break;
                };
                // Passing, returning, storing or computed access to the field
                // itself is outside our ordinary member receiver certificate.
                if !p.parent().is_some_and(|parent| {
                    parent.kind() == "member_expression"
                        && parent.child_by_field_name("object") == Some(p)
                }) {
                    result.blocked.insert(prop);
                }
                let mut a = p.parent();
                while let Some(node) = a {
                    if !contains(c, node)
                        || matches!(node.kind(), "statement_block" | "method_definition")
                    {
                        break;
                    }
                    if (matches!(
                        node.kind(),
                        "assignment_expression"
                            | "augmented_assignment_expression"
                            | "update_expression"
                    ) && node
                        .child_by_field_name("left")
                        .or_else(|| node.child_by_field_name("argument"))
                        .is_some_and(|left| contains(left, p)))
                        || node.kind() == "unary_expression" && tok(node, "delete")
                    {
                        result.blocked.insert(prop);
                    }
                    a = node.parent();
                }
            }
            stack.extend(children(n));
        }
        result
    }
    fn permits(&self, prop: &str) -> bool {
        !self.opaque && !self.blocked.contains(prop)
    }
}
fn initializer<'a>(n: Node<'a>, s: &str) -> Option<(Node<'a>, String)> {
    if n.kind() != "public_field_definition"
        || tok(n, "static")
        || tok(n, "decorator")
        || one(children(n).filter(|c| c.kind() == "accessibility_modifier"))
            .is_none_or(|m| text(m, s) != "private")
    {
        return None;
    }
    let t = one(children(n.child_by_field_name("type")?))?;
    let v = n.child_by_field_name("value")?;
    let ctor = v.child_by_field_name("constructor")?;
    if t.kind() != "type_identifier"
        || v.kind() != "new_expression"
        || ctor.kind() != "identifier"
        || text(t, s) != text(ctor, s)
        || v.child_by_field_name("type_arguments").is_some()
        || children(v.child_by_field_name("arguments")?)
            .next()
            .is_some()
    {
        return None;
    }
    Some((t, text(t, s).into()))
}
#[derive(Default)]
pub(super) struct Bridge {
    sites: Vec<Site>,
    events: BTreeMap<String, Vec<events::Observation>>,
    states: BTreeMap<String, Vec<Edge>>,
    routes: route::Catalog,
    targets: BTreeMap<(String, String, String, usize), Option<String>>,
}
struct Site {
    path: String,
    caller: String,
    import: Reference,
    method: String,
    arity: usize,
    line: u32,
    column: u32,
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, s: &str) -> BTreeSet<usize> {
        if !matches!(f.language.as_str(), "arkts" | "typescript" | "tsx") {
            if matches!(f.language.as_str(), "javascript" | "jsx") {
                self.routes.census_unparsed(s);
            }
            return BTreeSet::new();
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(s, None))
        else {
            self.routes.census_unparsed(s);
            return BTreeSet::new();
        };
        let root = tree.root_node();
        if root.has_error() || !f.diagnostics.is_empty() {
            self.routes.census_unparsed(s);
            return BTreeSet::new();
        }
        self.routes.census(s, root);
        let top: Vec<_> = children(root).map(declaration).collect();
        let facts = Facts::new(f);
        self.routes.scan(f, s, root, &facts);
        let state_writes = state::scan(f, s, root, &facts);
        if !state_writes.is_empty() {
            self.states.insert(f.path.clone(), state_writes);
        }
        let mut occurrences = BTreeMap::<&str, usize>::new();
        for n in &top {
            if let Some(name) = field(*n, "name", s) {
                *occurrences.entry(name).or_default() += 1;
            }
            if matches!(n.kind(), "lexical_declaration" | "variable_declaration") {
                for d in children(*n).filter(|n| n.kind() == "variable_declarator") {
                    let Some(pattern) = d.child_by_field_name("name") else {
                        continue;
                    };
                    let mut stack = vec![pattern];
                    while let Some(p) = stack.pop() {
                        if matches!(
                            p.kind(),
                            "identifier" | "shorthand_property_identifier_pattern"
                        ) {
                            *occurrences.entry(text(p, s)).or_default() += 1;
                        } else {
                            stack.extend(children(p));
                        }
                    }
                }
            }
        }
        let observed = events::scan(f, s, root, &facts, &occurrences);
        if !observed.is_empty() {
            self.events.insert(f.path.clone(), observed);
        }
        let mut blocked = BTreeSet::new();
        if f.language == "arkts" {
            // The upstream ArkTS walker can emit a bare method name for
            // this.field.method(). Never allow it to fall through to a
            // same-named local function when the qualifier is present.
            let mut stack = vec![root];
            while let Some(n) = stack.pop() {
                if let Some((_, method)) = receiver_shape(n, s) {
                    if let Some((ix, _)) = facts.reference(n, s, "calls", method) {
                        blocked.insert(ix);
                    }
                }
                stack.extend(children(n));
            }
        }
        for c in top.into_iter().filter(|n| class(*n)) {
            let Some(name) = field(c, "name", s) else {
                continue;
            };
            if occurrences.get(name) != Some(&1) || facts.node("class", c, s, name).is_none() {
                continue;
            }
            let Some(body) = c.child_by_field_name("body") else {
                continue;
            };
            let members: Vec<_> = children(body).collect();
            let safety = Safety::scan(c, s);
            let mut counts = BTreeMap::<&str, usize>::new();
            for n in &members {
                if let Some(member) = field(*n, "name", s) {
                    *counts.entry(member).or_default() += 1;
                }
            }
            let constructor_ok = match counts.get("constructor") {
                None => true,
                Some(1) => members
                    .iter()
                    .copied()
                    .find(|m| field(*m, "name", s) == Some("constructor"))
                    .is_some_and(|m| ordinary_method(m) && visible(m, s) && arity(m, s) == Some(0)),
                _ => false,
            };
            for m in members.iter().copied().filter(|m| ordinary_method(*m)) {
                let Some(method) = field(m, "name", s) else {
                    continue;
                };
                if method == "constructor" || counts.get(method) != Some(&1) {
                    continue;
                }
                let Some(graph) = facts
                    .node("method", m, s, method)
                    .filter(|n| n.qualified_name == format!("{name}::{method}"))
                else {
                    continue;
                };
                if constructor_ok && visible(m, s) {
                    if let Some(args) = arity(m, s) {
                        self.targets
                            .entry((f.path.clone(), name.into(), method.into(), args))
                            .and_modify(|v| *v = None)
                            .or_insert(Some(graph.id.clone()));
                    }
                }
                if f.language != "arkts" || arity(m, s).is_none() {
                    continue;
                }
                let Some(code) = m.child_by_field_name("body") else {
                    continue;
                };
                let Some(stmt) = one(children(code)) else {
                    continue;
                };
                if !matches!(stmt.kind(), "expression_statement" | "return_statement") {
                    continue;
                }
                let Some(call) = one(children(stmt)) else {
                    continue;
                };
                let Some((prop, callee, args)) = receiver(call, s) else {
                    continue;
                };
                if counts.get(prop) != Some(&1) || !safety.permits(prop) {
                    continue;
                }
                let Some(field_node) = members
                    .iter()
                    .copied()
                    .find(|v| field(*v, "name", s) == Some(prop))
                else {
                    continue;
                };
                let Some((ty, ty_name)) = initializer(field_node, s) else {
                    continue;
                };
                // A competing ordinary top-level declaration cannot attest
                // the same imported type spelling in the initializer.
                if occurrences.contains_key(ty_name.as_str()) {
                    continue;
                }
                let Some((_, import)) = facts.reference(ty, s, "references", &ty_name) else {
                    continue;
                };
                let Some((ix, call_ref)) = facts.reference(call, s, "calls", callee) else {
                    continue;
                };
                if !blocked.contains(&ix) || call_ref.from_node_id != graph.id {
                    continue;
                }
                self.sites.push(Site {
                    path: f.path.clone(),
                    caller: graph.id.clone(),
                    import: import.clone(),
                    method: callee.into(),
                    arity: args,
                    line: call_ref.line,
                    column: call_ref.column,
                });
            }
        }
        blocked
    }
    pub(crate) fn prepare_routes(
        &self,
        dir: &cap_std::fs::Dir,
        captures: &BTreeMap<String, crate::corpus::held_names::Observation>,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
    ) -> RoutePublication {
        self.routes.prepare(dir, captures, files, covered)
    }
    pub fn apply(
        self,
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for s in self.sites {
            if covered.contains(s.path.as_str()) {
                continue;
            }
            let Some(binding) = modules
                .0
                .get(&s.path)
                .and_then(|m| m.binding(&s.import.reference_name, true))
            else {
                continue;
            };
            let Some(entry) = paths.ohpm_dependency(&s.path, &binding.module) else {
                continue;
            };
            let Some((path, class)) = modules.target(paths, &s.path, &s.import, true) else {
                continue;
            };
            if covered.contains(entry.as_str()) || covered.contains(path.as_str()) {
                continue;
            }
            let Some(Some(target)) = self.targets.get(&(path, class, s.method, s.arity)) else {
                continue;
            };
            out.entry(s.path).or_default().push(Edge{source:s.caller,target:target.clone(),kind:"calls".into(),
                line:Some(s.line),column:Some(s.column),provenance:"heuristic".into(),
                metadata:serde_json::json!({"basis":"arkts-ohpm-nominal-property","dispatch":"possible-static-target","runtimeVerified":false})});
        }
        events::apply(self.events, covered, modules, &mut out);
        for (path, edges) in self.states {
            if !covered.contains(path.as_str()) {
                out.entry(path).or_default().extend(edges);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ARKUI: &str = include_str!("../tests/fixtures/arkui-state.ets");
    fn state_edges(source: &str, covered: bool) -> (GraphFile, Vec<Edge>) {
        let f = cg_extract::extract_raw("Page.ets", source, "arkts").unwrap();
        let mut bridge = Bridge::default();
        bridge.scan(&f, source);
        let covered = if covered {
            BTreeSet::from(["Page.ets"])
        } else {
            BTreeSet::new()
        };
        let edges = bridge
            .apply(&covered, &Modules::default(), &Paths::default())
            .remove("Page.ets")
            .unwrap_or_default();
        (f, edges)
    }
    #[test]
    fn arkui_direct_state_writes_have_exact_build_targets_and_sites() {
        let (f, edges) = state_edges(ARKUI, false);
        assert!(f.diagnostics.is_empty());
        assert_eq!(edges.len(), 2);
        let id = |name: &str| {
            f.nodes
                .iter()
                .find(|n| n.qualified_name == format!("Page::{name}"))
                .unwrap()
                .id
                .as_str()
        };
        for (writer, state, kind, line) in [
            ("addTodo", "todos", "array-push", 8),
            ("reset", "count", "assignment", 12),
        ] {
            let e = edges.iter().find(|e| e.source == id(writer)).unwrap();
            assert_eq!(e.target, id("build"));
            assert_eq!(e.kind, "possible_render_impact");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!((e.line, e.column), (Some(line), Some(4)));
            assert_eq!(
                e.metadata,
                serde_json::json!({"synthesizedBy":"arkui-state","runtimeVerified":false,"stateName":state,"writeKind":kind})
            );
        }
        assert!(edges.iter().all(|e| e.source != id("describeCount")));
        assert!(state_edges(ARKUI, true).1.is_empty());
        let decimal = ARKUI.replace("this.count = 0;", "this.count = 12;");
        assert_eq!(state_edges(&decimal, false).1.len(), 2);
        let unicode = ARKUI.replace("this.count = 0;", "/* 🧭 */ this.count = 0;");
        let (_, got) = state_edges(&unicode, false);
        let e = got
            .iter()
            .find(|e| e.metadata["stateName"] == "count")
            .unwrap();
        assert_eq!(
            e.column,
            Some("    /* 🧭 */ ".encode_utf16().count() as u32)
        );
    }
    #[test]
    fn arkui_boolean_and_simple_string_state_assignments_require_matching_literals() {
        let boolean = ARKUI
            .replace(
                "@State count: number = 0;",
                "@State ready: boolean = false;",
            )
            .replace("this.count = 0;", "this.ready = true;")
            .replace("this.count}", "this.ready}");
        let string = ARKUI
            .replace(
                "@State count: number = 0;",
                "@State label: string = 'idle';",
            )
            .replace("this.count = 0;", "this.label = 'ready';")
            .replace("this.count}", "this.label}");
        for (source, name) in [
            (boolean.clone(), "ready"),
            (string.clone(), "label"),
            (
                boolean.replace("this.ready = true;", "this.ready = false;"),
                "ready",
            ),
            (
                string.replace("this.label = 'ready';", "this.label = \"ready\";"),
                "label",
            ),
        ] {
            let (f, edges) = state_edges(&source, false);
            assert!(f.diagnostics.is_empty(), "{source}");
            assert_eq!(edges.len(), 2, "{source}");
            let e = edges
                .iter()
                .find(|e| e.metadata["stateName"] == name)
                .unwrap();
            assert_eq!(e.metadata["writeKind"], "assignment");
            assert_eq!(e.kind, "possible_render_impact");
            assert_eq!((e.line, e.column), (Some(12), Some(4)));
        }
        for (source, name) in [
            (
                boolean.replace("this.ready = true;", "this.ready = 0;"),
                "ready",
            ),
            (
                boolean.replace("this.ready = true;", "this.ready = !this.ready;"),
                "ready",
            ),
            (
                string.replace("this.label = 'ready';", "this.label = 0;"),
                "label",
            ),
            (
                string.replace("this.label = 'ready';", "this.label = 'ready\\n';"),
                "label",
            ),
            (
                string.replace("this.label = 'ready';", "this.label = `ready`;"),
                "label",
            ),
        ] {
            let (f, edges) = state_edges(&source, false);
            assert!(f.diagnostics.is_empty(), "{source}");
            assert_eq!(edges.len(), 1, "{source}");
            assert_eq!(edges[0].metadata["stateName"], "todos");
            assert!(
                edges.iter().all(|e| e.metadata["stateName"] != name),
                "{source}"
            );
        }
    }
    #[test]
    fn arkui_unproved_writes_and_component_shapes_abstain() {
        for changed in [
            ARKUI.replace("@Entry\n", ""),
            ARKUI.replace("@Component\n", ""),
            format!("const State=1;\n{ARKUI}"),
            format!("import {{ State }} from './other';\n{ARKUI}"),
            ARKUI.replace("build()", "build(x: number)"),
            ARKUI.replace("  build() {", "  build() {}\n  build() {"),
            ARKUI.replace(
                "this.todos.push(t);",
                "const alias = this; alias.todos.push(t);",
            ),
            ARKUI.replace("this.todos.push(t);", "this['todos'].push(t);"),
        ] {
            assert!(state_edges(&changed, false).1.is_empty(), "{changed}");
        }
        for (changed, denied) in [
            (ARKUI.replace("@State count", "count"), "count"),
            (ARKUI.replace("@State todos", "todos"), "todos"),
            (
                ARKUI.replace("this.count = 0;", "this.count = 012;"),
                "count",
            ),
            (
                ARKUI.replace("@State count: number = 0;", "@State count: number = 012;"),
                "count",
            ),
            (
                ARKUI.replace("this.count = 0;", "this.count += 1;"),
                "count",
            ),
            (
                ARKUI.replace("this.count = 0;", "this.count = this.count + 1;"),
                "count",
            ),
            (
                ARKUI.replace("this.count = 0;", "if (true) { this.count = 0; }"),
                "count",
            ),
            (
                ARKUI.replace("this.todos.push(t);", "this.todos.push('x');"),
                "todos",
            ),
            (ARKUI.replace("t: string", "t: number"), "todos"),
            (
                ARKUI.replace("this.todos.push(t);", "this.todos = [];"),
                "todos",
            ),
            (
                ARKUI.replace(
                    "this.todos.push(t);",
                    "const alias = this.todos; alias.push(t);",
                ),
                "todos",
            ),
            (
                ARKUI.replace("this.todos.push(t);", "this.todos?.push(t);"),
                "todos",
            ),
        ] {
            assert!(
                state_edges(&changed, false)
                    .1
                    .iter()
                    .all(|e| e.metadata["stateName"] != denied),
                "{changed}"
            );
        }
        // A separate unproved array alias invalidates even the ordinary push.
        let alias = ARKUI.replace(
            "  reset(): void {",
            "  escape(): string[] { return this.todos; }\n  reset(): void {",
        );
        let (_, edges) = state_edges(&alias, false);
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].metadata["stateName"], "count");
    }
    #[test]
    fn actual_same_line_method_ids_cannot_be_certified_as_two_targets() {
        let source = "export class A { add(){return 1;} } export class B { add(){return 2;} }";
        let f = cg_extract::extract_raw("x.ets", source, "arkts").unwrap();
        let methods: Vec<_> = f.nodes.iter().filter(|n| n.kind == "method").collect();
        assert_eq!(methods.len(), 2);
        // The pinned extractor intentionally exposes this collision in the
        // raw row stream. Do not select either by location alone.
        assert_eq!(methods[0].id, methods[1].id);
        let mut bridge = Bridge::default();
        bridge.scan(&f, source);
        assert!(bridge.targets.is_empty());
    }
}
