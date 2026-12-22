//! Static declarations for a deliberately narrow `this.field.method()` form.
//! Readonly constructor parameter-properties + direct named ESM imports only.
use crate::{es_modules::Modules, project_paths::Paths};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub(super) struct Links {
    targets: BTreeMap<(String, String, String), String>,
    sites: Vec<Site>,
}
struct Site {
    path: String,
    caller: String,
    ty: String,
    callee: String,
    line: u32,
    column: u32,
}
fn named(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn tok(n: Node<'_>, k: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|m| m.kind() == k)
}
fn text<'a>(n: Node<'_>, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn field<'a>(n: Node<'_>, k: &str, s: &'a str) -> Option<&'a str> {
    n.child_by_field_name(k).map(|p| text(p, s))
}
fn plain_method(n: Node<'_>, s: &str) -> bool {
    n.kind() == "method_definition"
        && ![
            "static",
            "get",
            "set",
            "*",
            "override_modifier",
            "decorator",
            "?",
        ]
        .iter()
        .any(|k| tok(n, k))
        && !named(n).any(|x| x.kind() == "accessibility_modifier" && text(x, s) != "public")
        && n.child_by_field_name("type_parameters").is_none()
        && n.child_by_field_name("name")
            .is_some_and(|x| x.kind() == "property_identifier")
}
/// A TypeScript-only explicit receiver changes the type of `this` independently
/// of the surrounding class and its constructor parameter properties.
fn retyped_this(n: Node<'_>, s: &str) -> bool {
    n.child_by_field_name("parameters").is_some_and(|p| {
        named(p).any(|x| {
            x.child_by_field_name("pattern")
                .or_else(|| x.child_by_field_name("name"))
                .is_some_and(|id| text(id, s) == "this")
        })
    })
}
fn no_args(n: Node<'_>, name: &str) -> bool {
    n.child_by_field_name(name)
        .is_some_and(|x| named(x).next().is_none())
}
type IdentityMap<'a> = BTreeMap<(u32, u32), Vec<&'a cg_core::Node>>;
fn graph_id<'a>(ids: &IdentityMap<'a>, k: &str, q: &str, n: Node<'_>, s: &str) -> Option<&'a str> {
    let pos = n.start_position();
    let col = s[n.start_byte() - pos.column..n.start_byte()]
        .encode_utf16()
        .count() as u32;
    let mut defs = ids
        .get(&(pos.row as u32 + 1, col))?
        .iter()
        .filter(|x| x.kind == k && x.qualified_name == q);
    let id = defs.next()?;
    defs.next().is_none().then_some(id.id.as_str())
}
fn prop<'a>(p: Node<'_>, s: &'a str) -> Option<(&'a str, &'a str)> {
    if p.kind() != "required_parameter"
        || !tok(p, "readonly")
        || !tok(p, "accessibility_modifier")
        || p.child_by_field_name("decorator").is_some()
        || p.child_by_field_name("value").is_some()
        || tok(p, "override_modifier")
    {
        return None;
    }
    let id = p
        .child_by_field_name("pattern")
        .or_else(|| p.child_by_field_name("name"))?;
    let t = p.child_by_field_name("type")?;
    let mut it = named(t);
    let ty = it.next()?;
    (id.kind() == "identifier" && ty.kind() == "type_identifier" && it.next().is_none())
        .then(|| (text(id, s), text(ty, s)))
}
fn site<'t, 'a>(n: Node<'t>, s: &'a str) -> Option<(&'a str, &'a str, Node<'t>)> {
    if n.kind() != "call_expression"
        || !no_args(n, "arguments")
        || n.child_by_field_name("type_arguments").is_some()
        || tok(n, "?.")
    {
        return None;
    }
    let outer = n.child_by_field_name("function")?;
    let inner = outer.child_by_field_name("object")?;
    if [inner, outer].iter().any(|x| {
        x.kind() != "member_expression"
            || x.child_by_field_name("optional_chain").is_some()
            || x.child_by_field_name("property")
                .is_none_or(|p| p.kind() != "property_identifier")
    }) || inner.child_by_field_name("object")?.kind() != "this"
    {
        return None;
    }
    let method = outer.child_by_field_name("property")?;
    Some((field(inner, "property", s)?, text(method, s), method))
}
impl Links {
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str) {
        if !matches!(f.language.as_str(), "typescript" | "tsx") || !s.contains("class") {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(s, None))
        else {
            return;
        };
        if tree.root_node().has_error() {
            return;
        }
        let mut ids = IdentityMap::new();
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "class" | "method") {
                ids.entry((n.start_line, n.start_column))
                    .or_default()
                    .push(n)
            }
        }
        let top = named(tree.root_node()).collect::<Vec<_>>();
        fn decl(n: Node<'_>) -> Node<'_> {
            n.child_by_field_name("declaration").unwrap_or(n)
        }
        let mut names = BTreeMap::<&str, usize>::new();
        for n in &top {
            if let Some(name) = field(decl(*n), "name", s) {
                *names.entry(name).or_default() += 1
            }
        }
        for n in top {
            let class = decl(n);
            if class.kind() != "class_declaration"
                || tok(class, "class_heritage")
                || tok(class, "decorator")
                || tok(n, "decorator")
                || class.child_by_field_name("type_parameters").is_some()
            {
                continue;
            }
            let Some(name) = field(class, "name", s) else {
                continue;
            };
            if names.get(name) != Some(&1) || graph_id(&ids, "class", name, class, s).is_none() {
                continue;
            }
            let exported = n.kind() == "export_statement" && !tok(n, "default");
            let Some(body) = class.child_by_field_name("body") else {
                continue;
            };
            let members = named(body).collect::<Vec<_>>();
            let mut counts = BTreeMap::<&str, usize>::new();
            for member in &members {
                if let Some(key) = field(*member, "name", s) {
                    *counts.entry(key).or_default() += 1
                }
            }
            let mut props = BTreeMap::new();
            let mut blocked = BTreeSet::new();
            if counts.get("constructor") == Some(&1) {
                if let Some(args) = members
                    .iter()
                    .find(|m| field(**m, "name", s) == Some("constructor"))
                    .and_then(|m| m.child_by_field_name("parameters"))
                {
                    for param in named(args) {
                        if let Some((id, ty)) = prop(param, s) {
                            if counts.contains_key(id)
                                || names.contains_key(ty)
                                || props.insert(id, ty).is_some()
                            {
                                blocked.insert(id);
                            }
                        }
                    }
                }
            }
            for m in members {
                if !plain_method(m, s) {
                    continue;
                }
                let method = field(m, "name", s).unwrap();
                if method == "constructor" || counts.get(method) != Some(&1) {
                    continue;
                }
                let Some(id) = graph_id(&ids, "method", &format!("{name}::{method}"), m, s) else {
                    continue;
                };
                if exported && no_args(m, "parameters") {
                    self.targets
                        .insert((f.path.clone(), name.into(), method.into()), id.into());
                }
                if props.is_empty() || retyped_this(m, s) {
                    continue;
                }
                // Do not infer the original class receiver through control-flow
                // narrowing, assertions, local callbacks or reassignment.
                let Some(body) = m.child_by_field_name("body") else {
                    continue;
                };
                let mut statements = named(body);
                let Some(ret) = statements.next() else {
                    continue;
                };
                if ret.kind() != "return_statement" || statements.next().is_some() {
                    continue;
                }
                if let Some(node) = named(ret).next() {
                    if let Some((recv, callee, at)) = site(node, s) {
                        if let Some(ty) = props.get(recv).filter(|_| !blocked.contains(recv)) {
                            let pos = at.start_position();
                            let col = s[at.start_byte() - pos.column..at.start_byte()]
                                .encode_utf16()
                                .count() as u32;
                            self.sites.push(Site {
                                path: f.path.clone(),
                                caller: id.into(),
                                ty: (*ty).into(),
                                callee: callee.into(),
                                line: pos.row as u32 + 1,
                                column: col,
                            });
                        }
                    }
                }
            }
        }
    }
    pub(super) fn apply(
        self,
        _files: &[GraphFile],
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for s in self.sites {
            if covered.contains(s.path.as_str()) {
                continue;
            }
            let Some(b) = modules.0.get(&s.path).and_then(|m| m.binding(&s.ty, true)) else {
                continue;
            };
            if !b.module.starts_with("./") && !b.module.starts_with("../")
                || matches!(b.name.as_str(), "*" | "default")
            {
                continue;
            }
            let Some(path) = paths.module(&s.path, &b.module) else {
                continue;
            };
            if covered.contains(path.as_str()) {
                continue;
            }
            let Some(target) = self.targets.get(&(path, b.name, s.callee)) else {
                continue;
            };
            out.entry(s.path).or_default().push(Edge{source:s.caller,target:target.clone(),kind:"calls".into(),line:Some(s.line),column:Some(s.column),
                provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"ts-readonly-parameter-property","synthesizedBy":"ts-readonly-parameter-property","runtimeVerified":false})});
        }
        out
    }
}
