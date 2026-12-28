//! Closed Java static factory dispatch. Infer the *declared* method,
//! never a concrete virtual target. Neither source nor a JVM classpath is executed.
mod local;
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

type Table<'t> = BTreeMap<&'t str, Vec<Node<'t>>>;
type Anchors<'t> = BTreeMap<(usize, &'t str), Vec<&'t cg_core::Node>>;

#[derive(Default)]
pub(super) struct Bridge {
    definitions: BTreeMap<String, usize>,
    proposed: BTreeMap<String, Vec<Proposal>>,
    declarations: BTreeMap<String, Vec<CrossType>>,
    omissions: crate::corpus::JavaOmissions,
}
struct Proposal {
    edge: Edge,
    // Any ambiguous top-level type on this proof path invalidates the edge.
    required: BTreeSet<String>,
    pending: Option<Pending>,
}
#[derive(Clone, PartialEq, Eq)]
struct Scope {
    package: String,
    directory: String,
}
impl Scope {
    fn qualified(&self, name: &str) -> String {
        if self.package.is_empty() {
            name.into()
        } else {
            format!("{}::{name}", self.package)
        }
    }
}
struct Parent {
    name: String,
    kind: &'static str,
}
struct Pending {
    scope: Scope,
    parent: Parent,
    member: String,
}
struct CrossType {
    path: String,
    scope: Scope,
    kind: String,
    parent: Option<Parent>,
    methods: BTreeMap<String, Vec<Option<String>>>,
}
enum Target<'t> {
    Local(Node<'t>),
    Parent(Pending),
}
fn scope(root: Node, source: &str, path: &str) -> Option<Scope> {
    if children(root).any(|n| n.kind() == "import_declaration") {
        return None;
    }
    let mut packages = children(root).filter(|n| n.kind() == "package_declaration");
    let package = if let Some(p) = packages.next() {
        if packages.next().is_some() {
            return None;
        }
        let n = children(p).find(|n| matches!(n.kind(), "identifier" | "scoped_identifier"))?;
        let name = text(n, source);
        if !name.split('.').all(crate::resolution::ident) {
            return None;
        }
        name.to_owned()
    } else {
        String::new()
    };
    Some(Scope {
        package,
        directory: path.rsplit_once('/').map_or("", |(dir, _)| dir).into(),
    })
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn field<'s>(n: Node, k: &str, s: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(k)?, s))
}
fn has(n: Node, m: &str) -> bool {
    children(n)
        .find(|c| c.kind() == "modifiers")
        .is_some_and(|c| (0..c.child_count()).any(|i| c.child(i).is_some_and(|x| x.kind() == m)))
}
fn raw<'t>(n: Node, s: &str, table: &Anchors<'t>) -> Option<&'t cg_core::Node> {
    let [v] = table
        .get(&(n.start_byte(), field(n, "name", s)?))?
        .as_slice()
    else {
        return None;
    };
    Some(*v)
}
fn members<'t>(owner: Node<'t>, name: &str, s: &str) -> Vec<Node<'t>> {
    owner
        .child_by_field_name("body")
        .into_iter()
        .flat_map(children)
        .filter(|n| n.kind() == "method_declaration" && field(*n, "name", s) == Some(name))
        .collect()
}
fn local_parent<'t>(owner: Node, s: &'t str) -> Option<(&'t str, &'static str)> {
    let mut parent = None;
    for group in children(owner) {
        let kind = match group.kind() {
            "superclass" => "class_declaration",
            "super_interfaces" | "extends_interfaces" => "interface_declaration",
            _ => continue,
        };
        for item in children(group) {
            let mut add = |t: Node| {
                if t.kind() != "type_identifier" || parent.is_some() {
                    return None;
                }
                parent = Some((text(t, s), kind));
                Some(())
            };
            if item.kind() == "type_list" {
                for t in children(item) {
                    add(t)?;
                }
            } else {
                add(item)?;
            }
        }
    }
    parent
}
fn clean_method(n: Node) -> bool {
    !has(n, "private")
        && n.child_by_field_name("type_parameters").is_none()
        && n.child_by_field_name("dimensions").is_none()
        && n.child_by_field_name("body").is_some()
}
fn eligible_member(m: Node, owner: Node) -> bool {
    clean_method(m)
        && !has(m, "static")
        && m.child_by_field_name("parameters")
            .is_some_and(|p| children(p).next().is_none())
        && (owner.kind() != "interface_declaration" || has(m, "default"))
}
fn is_type(n: Node) -> bool {
    matches!(n.kind(), "class_declaration" | "interface_declaration")
}
fn unique<'t>(table: &Table<'t>, name: &str) -> Option<Node<'t>> {
    let [n] = table.get(name)?.as_slice() else {
        return None;
    };
    Some(*n)
}
/// A file-wide shadow veto deliberately prefers false negatives to identifying a
/// variable/field/lambda parameter as a type name (Java permits either spelling).
fn vetoes<'s>(root: Node, s: &'s str) -> Option<BTreeSet<&'s str>> {
    let mut names = BTreeSet::new();
    let mut todo = vec![root];
    let mut budget = 250_000;
    while let Some(n) = todo.pop() {
        if budget == 0 {
            return None;
        };
        budget -= 1;
        if n.kind() == "import_declaration"
            && (0..n.child_count()).any(|i| {
                n.child(i)
                    .is_some_and(|x| matches!(x.kind(), "static" | "asterisk"))
            })
        {
            return None;
        }
        if n.kind() == "import_declaration" {
            let path =
                children(n).find(|c| matches!(c.kind(), "identifier" | "scoped_identifier"))?;
            let simple = if path.kind() == "identifier" {
                text(path, s)
            } else {
                field(path, "name", s)?
            };
            names.insert(simple);
        }
        match n.kind() {
            "instanceof_expression"
            | "variable_declarator"
            | "formal_parameter"
            | "catch_formal_parameter"
            | "enhanced_for_statement"
            | "resource"
            | "enum_constant" => {
                if let Some(v) = field(n, "name", s) {
                    names.insert(v);
                }
            }
            "type_parameter" | "type_pattern" | "lambda_expression" => {
                let mut scope = if n.kind() == "lambda_expression" {
                    n.child_by_field_name("parameters").into_iter().collect()
                } else {
                    vec![n]
                };
                while let Some(x) = scope.pop() {
                    if matches!(x.kind(), "identifier" | "type_identifier") {
                        names.insert(text(x, s));
                    }
                    scope.extend(children(x))
                }
            }
            "class_declaration"
            | "interface_declaration"
            | "record_declaration"
            | "enum_declaration"
            | "annotation_type_declaration"
                if n.parent() != Some(root) =>
            {
                if let Some(v) = field(n, "name", s) {
                    names.insert(v);
                }
            }
            _ => (),
        }
        todo.extend(children(n));
    }
    Some(names)
}
struct Unit<'t> {
    source: &'t str,
    types: Table<'t>,
    anchors: Anchors<'t>,
    blocked: BTreeSet<&'t str>,
    scope: Option<Scope>,
}
impl<'t> Unit<'t> {
    fn record_type(&self, name: &str, need: &mut BTreeSet<String>) -> Option<Node<'t>> {
        if self.blocked.contains(name) {
            return None;
        }
        let n = unique(&self.types, name)?;
        if n.child_by_field_name("type_parameters").is_some() {
            return None;
        }
        need.insert(raw(n, self.source, &self.anchors)?.qualified_name.clone());
        Some(n)
    }
    fn matches_args(&self, factory: Node, call: Node, need: &mut BTreeSet<String>) -> Option<()> {
        let ps: Vec<_> = children(factory.child_by_field_name("parameters")?).collect();
        let args: Vec<_> = children(call.child_by_field_name("arguments")?).collect();
        if ps.len() != args.len() {
            return None;
        }
        for (p, a) in ps.into_iter().zip(args) {
            if p.kind() != "formal_parameter"
                || p.child_by_field_name("dimensions").is_some()
                || a.kind() != "object_creation_expression"
                || a.child_by_field_name("type_arguments").is_some()
                || children(a).any(|n| n.kind() == "class_body")
            {
                return None;
            }
            let declared = p.child_by_field_name("type")?;
            let actual = a.child_by_field_name("type")?;
            if declared.kind() != "type_identifier"
                || actual.kind() != "type_identifier"
                || text(declared, self.source) != text(actual, self.source)
            {
                return None;
            }
            let arg_type = self.record_type(text(actual, self.source), need)?;
            if arg_type.kind() != "class_declaration"
                || has(arg_type, "abstract")
                || children(a.child_by_field_name("arguments")?)
                    .next()
                    .is_some()
                || children(arg_type.child_by_field_name("body")?)
                    .any(|n| n.kind() == "constructor_declaration")
            {
                return None;
            }
        }
        Some(())
    }
    fn member_target(
        &self,
        mut owner: Node<'t>,
        name: &str,
        need: &mut BTreeSet<String>,
    ) -> Option<Target<'t>> {
        let mut visited = BTreeSet::new();
        for _ in 0..24 {
            if !visited.insert(owner.id()) {
                return None;
            }
            let all = members(owner, name, self.source);
            if !all.is_empty() {
                let [m] = all.as_slice() else { return None };
                return eligible_member(*m, owner).then_some(Target::Local(*m));
            }
            let (parent, expected_kind) = local_parent(owner, self.source)?;
            if self.types.contains_key(parent) {
                owner = self.record_type(parent, need)?;
                if owner.kind() != expected_kind {
                    return None;
                }
            } else {
                let scope = self.scope.as_ref()?;
                if self.blocked.contains(parent) {
                    return None;
                }
                return Some(Target::Parent(Pending {
                    scope: scope.clone(),
                    parent: Parent {
                        name: scope.qualified(parent),
                        kind: expected_kind,
                    },
                    member: name.into(),
                }));
            }
        }
        None
    }
    fn member(&self, owner: Node<'t>, name: &str, need: &mut BTreeSet<String>) -> Option<Node<'t>> {
        match self.member_target(owner, name, need)? {
            Target::Local(n) => Some(n),
            Target::Parent(_) => None,
        }
    }
    fn cross_type(&self, owner: Node<'t>, path: &str) -> Option<(String, CrossType)> {
        let scope = self.scope.as_ref()?;
        let name = field(owner, "name", self.source)?;
        let mut need = BTreeSet::new();
        if self.record_type(name, &mut need)? != owner {
            return None;
        }
        let q = scope.qualified(name);
        if raw(owner, self.source, &self.anchors)?.qualified_name != q {
            return None;
        }
        let parent = local_parent(owner, self.source).and_then(|(name, kind)| {
            (!self.blocked.contains(name)).then(|| Parent {
                name: scope.qualified(name),
                kind,
            })
        });
        let mut methods = BTreeMap::<String, Vec<Option<String>>>::new();
        for m in owner
            .child_by_field_name("body")
            .into_iter()
            .flat_map(children)
            .filter(|n| n.kind() == "method_declaration")
        {
            let name = field(m, "name", self.source)?;
            let id = (eligible_member(m, owner))
                .then(|| raw(m, self.source, &self.anchors))
                .flatten()
                .filter(|n| n.qualified_name == format!("{q}::{name}"))
                .map(|n| n.id.clone());
            methods.entry(name.into()).or_default().push(id);
        }
        Some((
            q,
            CrossType {
                path: path.into(),
                scope: scope.clone(),
                kind: owner.kind().into(),
                parent,
                methods,
            },
        ))
    }
    fn propose(&self, outer: Node<'t>, r: &Reference) -> Option<Proposal> {
        if outer.kind() != "method_invocation"
            || outer.child_by_field_name("type_arguments").is_some()
            || children(outer.child_by_field_name("arguments")?)
                .next()
                .is_some()
        {
            return None;
        }
        let inner = outer.child_by_field_name("object")?;
        if inner.kind() != "method_invocation"
            || inner.child_by_field_name("type_arguments").is_some()
        {
            return None;
        }
        let obj = inner.child_by_field_name("object")?;
        if obj.kind() != "identifier" {
            return None;
        }
        let (factory_t, factory_name, member_name) = (
            text(obj, self.source),
            field(inner, "name", self.source)?,
            field(outer, "name", self.source)?,
        );
        if r.reference_name != format!("{factory_t}.{factory_name}().{member_name}") {
            return None;
        }
        let mut required = BTreeSet::new();
        let mut caller = outer.parent()?;
        while caller.kind() != "method_declaration" {
            if matches!(
                caller.kind(),
                "class_body" | "lambda_expression" | "constructor_declaration"
            ) {
                return None;
            }
            caller = caller.parent()?;
        }
        if raw(caller, self.source, &self.anchors)?.id != r.from_node_id {
            return None;
        }
        let caller_type = caller.parent()?.parent()?;
        if self.record_type(field(caller_type, "name", self.source)?, &mut required)? != caller_type
            || children(caller_type).any(|n| {
                matches!(
                    n.kind(),
                    "superclass" | "super_interfaces" | "extends_interfaces"
                )
            })
        {
            return None;
        }
        let ft = self.record_type(factory_t, &mut required)?;
        if children(ft).any(|n| {
            matches!(
                n.kind(),
                "superclass" | "super_interfaces" | "extends_interfaces"
            )
        }) {
            return None;
        }
        let candidates = members(ft, factory_name, self.source);
        let [factory] = candidates.as_slice() else {
            return None;
        };
        if !has(*factory, "static") || !clean_method(*factory) {
            return None;
        }
        self.matches_args(*factory, inner, &mut required)?;
        let result = factory.child_by_field_name("type")?;
        if result.kind() != "type_identifier" {
            return None;
        }
        let result_t = self.record_type(text(result, self.source), &mut required)?;
        let (target, pending) = match self.member_target(result_t, member_name, &mut required)? {
            Target::Local(resolved) => {
                (raw(resolved, self.source, &self.anchors)?.id.clone(), None)
            }
            Target::Parent(pending) => (String::new(), Some(pending)),
        };
        Some(Proposal {
            edge: Edge {
                source: r.from_node_id.clone(),
                target,
                kind: "calls".into(),
                line: Some(r.line),
                column: Some(r.column),
                provenance: "heuristic".into(),
                metadata: serde_json::json!({"basis":"java-local-static-factory-result","runtimeVerified":false}),
            },
            required,
            pending,
        })
    }
}
impl Bridge {
    pub fn omit(&mut self, path: &std::path::Path) {
        self.omissions.record(path);
    }
    pub fn scan(&mut self, f: &GraphFile, s: &str) {
        if f.language != "java" {
            return;
        }
        for n in &f.nodes {
            if matches!(
                n.kind.as_str(),
                "class" | "interface" | "enum" | "record" | "annotation"
            ) {
                *self
                    .definitions
                    .entry(n.qualified_name.clone())
                    .or_default() += 1;
            }
        }
        let may_construct = s.contains("new");
        let positions = crate::lexical::reference_positions(
            s,
            f.references.iter().enumerate().filter(|(_, r)| {
                r.reference_kind == "calls"
                    && (r.reference_name.contains("().")
                        || (may_construct && r.reference_name.contains('.')))
            }),
        );
        if positions.is_empty()
            && !f
                .nodes
                .iter()
                .any(|n| matches!(n.kind.as_str(), "class" | "interface"))
        {
            return;
        }
        let mut parser = tree_sitter::Parser::new();
        let Some(tree) = cg_kernel::grammar_for("java")
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(s, None))
        else {
            self.omit(std::path::Path::new(&f.path));
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            self.omit(std::path::Path::new(&f.path));
            return;
        }
        let mut types = Table::new();
        for n in children(root).filter(|n| is_type(*n)) {
            if let Some(k) = field(n, "name", s) {
                types.entry(k).or_default().push(n)
            }
        }
        let mut anchors = Anchors::new();
        let declarations = f
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| matches!(n.kind.as_str(), "class" | "interface" | "method"))
            .map(|(i, n)| (i, n.start_line, n.start_column));
        for (i, offset) in crate::lexical::positioned_offsets(s, declarations) {
            let n = &f.nodes[i];
            anchors.entry((offset, &n.name)).or_default().push(n);
        }
        let Some(blocked) = vetoes(root, s) else {
            return;
        };
        let unit = Unit {
            source: s,
            types,
            anchors,
            blocked,
            scope: scope(root, s, &f.path),
        };
        for owner in children(root).filter(|n| is_type(*n)) {
            if let Some((q, decl)) = unit.cross_type(owner, &f.path) {
                self.declarations.entry(q).or_default().push(decl);
            }
        }
        for (i, off) in positions {
            let mut cursor = root.descendant_for_byte_range(off, off + 1);
            while let Some(node) = cursor {
                if node.start_byte() != off {
                    break;
                }
                if let Some(edge) = unit
                    .propose(node, &f.references[i])
                    .or_else(|| unit.local(node, &f.references[i]))
                {
                    self.proposed.entry(f.path.clone()).or_default().push(edge);
                    break;
                }
                cursor = node.parent()
            }
        }
    }
    pub fn apply(
        self,
        covered: &BTreeSet<&str>,
        omissions: &crate::corpus::JavaOmissions,
    ) -> BTreeMap<String, Vec<Edge>> {
        let Self {
            definitions,
            proposed,
            declarations,
            omissions: dynamic_omissions,
        } = self;
        proposed
            .into_iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
            .map(|(p, proposals)| {
                let edges = proposals
                    .into_iter()
                    .filter_map(|mut c| {
                        if !c.required.iter().all(|q| definitions.get(q) == Some(&1)) {
                            return None;
                        }
                        if let Some(pending) = c.pending {
                            if omissions.affects_directory(&pending.scope.directory)
                                || dynamic_omissions.affects_directory(&pending.scope.directory)
                            {
                                return None;
                            }
                            c.edge.target = lookup_parent(
                                &pending,
                                &declarations,
                                &definitions,
                                covered,
                                &c.required,
                            )?
                            .clone();
                            c.edge.metadata["basis"] =
                                serde_json::json!("java-sibling-static-factory-result");
                        }
                        Some(c.edge)
                    })
                    .collect();
                (p, edges)
            })
            .collect()
    }
}
fn lookup_parent<'a>(
    pending: &Pending,
    declarations: &'a BTreeMap<String, Vec<CrossType>>,
    definitions: &BTreeMap<String, usize>,
    covered: &BTreeSet<&str>,
    required: &BTreeSet<String>,
) -> Option<&'a String> {
    let mut visited = BTreeSet::new();
    let mut parent = &pending.parent;
    for _ in 0..24 {
        if required.contains(&parent.name)
            || !visited.insert(parent.name.clone())
            || definitions.get(&parent.name) != Some(&1)
        {
            return None;
        }
        let [decl] = declarations.get(&parent.name)?.as_slice() else {
            return None;
        };
        if covered.contains(decl.path.as_str())
            || decl.scope != pending.scope
            || decl.kind != parent.kind
        {
            return None;
        }
        if let Some(members) = decl.methods.get(&pending.member) {
            let [Some(target)] = members.as_slice() else {
                return None;
            };
            return Some(target);
        }
        parent = decl.parent.as_ref()?;
    }
    None
}
