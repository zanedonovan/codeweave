//! Direct named-import navigation for two different TypeScript constructs:
//! an ordinary static implementation and a callable structural declaration.
//! This pass neither executes JavaScript nor searches unrelated files by name.
use crate::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{Edge, GraphFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[derive(PartialOrd, Ord, PartialEq, Eq, Clone, Copy)]
enum Kind {
    Static,
    Contract,
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
enum Primitive {
    Number,
    String,
    Boolean,
}
#[derive(Default)]
pub(super) struct Links {
    targets: BTreeMap<(String, String, Kind, String), (String, Vec<Primitive>)>,
    sites: Vec<Site>,
}
struct Site {
    file: String,
    caller: String,
    ty: String,
    member: String,
    kind: Kind,
    args: Vec<Primitive>,
    pos: (u32, u32),
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn tok(n: Node<'_>, k: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|x| x.kind() == k)
}
fn text<'a>(n: Node<'_>, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn one(n: Node<'_>) -> Option<Node<'_>> {
    let mut i = children(n);
    let v = i.next()?;
    i.next().is_none().then_some(v)
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn name<'a>(n: Node<'_>, s: &'a str) -> Option<&'a str> {
    Some(text(field(n, "name")?, s))
}
/// UTF-8 byte columns from the CST and UTF-16 columns in the durable graph
/// differ only after multibyte characters. Avoid re-scanning long minified
/// source lines for each declaration.
pub(crate) struct Index<'a> {
    nodes: BTreeMap<(u32, u32), Vec<&'a cg_core::Node>>,
    differences: BTreeMap<u32, Vec<(usize, usize)>>,
}
impl<'a> Index<'a> {
    pub(crate) fn new(f: &'a GraphFile, s: &str) -> Self {
        let mut nodes = BTreeMap::<_, Vec<_>>::new();
        for n in &f.nodes {
            nodes
                .entry((n.start_line, n.start_column))
                .or_default()
                .push(n);
        }
        let mut differences = BTreeMap::<_, Vec<_>>::new();
        if !s.is_ascii() {
            for (i, line) in s.split('\n').enumerate() {
                let mut excess = 0;
                for (c, chr) in line.char_indices().filter(|(_, ch)| !ch.is_ascii()) {
                    excess += chr.len_utf8() - chr.len_utf16();
                    differences
                        .entry(i as u32 + 1)
                        .or_default()
                        .push((c + chr.len_utf8(), excess));
                }
            }
        }
        Self { nodes, differences }
    }
    fn position(&self, n: Node<'_>) -> (u32, u32) {
        let p = n.start_position();
        let row = p.row as u32 + 1;
        let excess = self
            .differences
            .get(&row)
            .and_then(|v| {
                let i = v.partition_point(|(end, _)| *end <= p.column);
                i.checked_sub(1).map(|p| v[p].1)
            })
            .unwrap_or(0);
        (row, (p.column - excess) as u32)
    }
}
pub(crate) fn at<'a>(idx: &Index<'a>, node: Node<'_>, k: &str, q: &str) -> Option<&'a str> {
    let mut i = idx.nodes.get(&idx.position(node))?.iter().filter(|n| {
        n.kind == k && n.qualified_name == q && n.end_line == node.end_position().row as u32 + 1
    });
    let id = i.next()?;
    i.next().is_none().then_some(id.id.as_str())
}
fn ordinary_param(n: Node<'_>) -> Option<(Node<'_>, Node<'_>)> {
    if n.kind() != "required_parameter"
        || tok(n, "?")
        || field(n, "value").is_some()
        || children(n).count() != 2
    {
        return None;
    }
    let id = field(n, "pattern").or_else(|| field(n, "name"))?;
    (id.kind() == "identifier").then_some((id, one(field(n, "type")?)?))
}
fn signature(n: Node<'_>, s: &str) -> Option<Vec<Primitive>> {
    if field(n, "type_parameters").is_some() {
        return None;
    }
    children(field(n, "parameters")?)
        .map(|p| {
            let (id, ty) = ordinary_param(p)?;
            if text(id, s) == "this" || ty.kind() != "predefined_type" {
                return None;
            }
            match text(ty, s) {
                "number" => Some(Primitive::Number),
                "string" => Some(Primitive::String),
                "boolean" => Some(Primitive::Boolean),
                _ => None,
            }
        })
        .collect()
}
fn props(n: Node<'_>) -> Option<(Kind, Node<'_>, &'static str)> {
    if field(n, "type_parameters").is_some() || tok(n, "decorator") {
        return None;
    }
    match n.kind() {
        "class_declaration" if !tok(n, "class_heritage") => {
            Some((Kind::Static, field(n, "body")?, "class"))
        }
        "type_alias_declaration" if field(n, "value")?.kind() == "object_type" => {
            Some((Kind::Contract, field(n, "value")?, "type_alias"))
        }
        _ => None,
    }
}
fn member_sig(m: Node<'_>, s: &str, k: Kind) -> Option<Vec<Primitive>> {
    if field(m, "name")?.kind() != "property_identifier" || tok(m, "?") {
        return None;
    }
    match k {
        Kind::Static
            if m.kind() == "method_definition"
                && tok(m, "static")
                && field(m, "body").is_some()
                && !["get", "set", "*", "decorator", "override_modifier"]
                    .iter()
                    .any(|k| tok(m, k))
                && !children(m)
                    .any(|x| x.kind() == "accessibility_modifier" && text(x, s) != "public") =>
        {
            signature(m, s)
        }
        Kind::Contract if m.kind() == "property_signature" => {
            let fn_ty = one(field(m, "type")?)?;
            (fn_ty.kind() == "function_type").then(|| signature(fn_ty, s))?
        }
        _ => None,
    }
}
// Refuse a source module containing explicit mutation, decorators or dynamic
// declarations instead of carrying stale facts across module evaluation.
fn admissible(root: Node<'_>, s: &str) -> bool {
    let mut c = root.walk();
    loop {
        let n = c.node();
        if matches!(
            n.kind(),
            "assignment_expression"
                | "augmented_assignment_expression"
                | "update_expression"
                | "decorator"
                | "class_static_block"
                | "ambient_declaration"
                | "internal_module"
        ) || n.kind() == "unary_expression" && tok(n, "delete")
        {
            return false;
        }
        if n.kind() == "call_expression"
            && field(n, "function").is_some_and(|x| {
                x.kind() == "identifier" && text(x, s) == "eval"
                    || matches!(x.kind(), "member_expression" | "subscript_expression")
                        && field(x, "object").is_some_and(|o| {
                            o.kind() == "identifier" && matches!(text(o, s), "Reflect" | "Object")
                        })
            })
        {
            return false;
        }
        if c.goto_first_child() {
            continue;
        }
        loop {
            if c.goto_next_sibling() {
                break;
            }
            if !c.goto_parent() {
                return true;
            }
        }
    }
}
/// Minimal certificate for scoped replay. These are resolved import spellings,
/// declared names and primitive *kinds*, never source, arguments or literal values.
#[derive(Clone, Default, Deserialize, Serialize)]
pub(crate) struct StaticGuard {
    provides: BTreeSet<MemberSignature>,
    needs: BTreeSet<(String, MemberSignature)>,
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
struct MemberSignature(String, String, Vec<Primitive>);

impl StaticGuard {
    pub(crate) fn requires_full<'a>(
        &self,
        from: &str,
        paths: &Paths,
        get: impl Fn(&str) -> Option<&'a Self>,
    ) -> bool {
        self.needs.iter().any(|(specifier, signature)| {
            paths
                .module(from, specifier)
                .as_deref()
                .and_then(&get)
                .is_some_and(|provider| provider.provides.contains(signature))
        })
    }
}
/// Full publication and scoped admission must agree on named, direct module bindings.
fn imported(site: &Site, module: &Module) -> Option<crate::es_modules::Binding> {
    let b = module.binding(&site.ty, site.kind == Kind::Static)?;
    ((b.module.starts_with("./") || b.module.starts_with("../"))
        && !matches!(b.name.as_str(), "default" | "*"))
    .then_some(b)
}
impl Links {
    pub(super) fn for_file(f: &GraphFile, s: &str, module: &Module) -> Self {
        let mut out = Self::default();
        out.scan(f, s, module);
        out
    }
    pub(super) fn merge(&mut self, local: Self) {
        self.targets.extend(local.targets);
        self.sites.extend(local.sites);
    }
    /// Ordinary replay excludes type aliases. Capture exactly the static subset
    /// of the already-scanned local facts, independent of which files exist now.
    pub(super) fn static_guard(&self, module: &Module) -> StaticGuard {
        let provides = self
            .targets
            .iter()
            .filter(|((_, _, kind, _), _)| *kind == Kind::Static)
            .map(|((_, class, _, member), (_, args))| {
                MemberSignature(class.clone(), member.clone(), args.clone())
            })
            .collect();
        let needs = self
            .sites
            .iter()
            .filter(|s| s.kind == Kind::Static)
            .filter_map(|s| {
                let b = imported(s, module)?;
                Some((
                    b.module,
                    MemberSignature(b.name, s.member.clone(), s.args.clone()),
                ))
            })
            .collect();
        StaticGuard { provides, needs }
    }
    fn scan(&mut self, f: &GraphFile, s: &str, module: &Module) {
        if [".d.ts", ".d.mts", ".d.cts"]
            .iter()
            .any(|suffix| f.path.ends_with(suffix))
            || !matches!(f.language.as_str(), "typescript" | "tsx")
            || !s.contains("import") && !s.contains("export")
        {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(s, None))
        else {
            return;
        };
        let root = tree.root_node();
        if root.has_error() || !admissible(root, s) {
            return;
        }
        let idx = Index::new(f, s);
        let mut decls = vec![];
        let mut names = BTreeMap::new();
        for top in children(root) {
            if matches!(top.kind(), "import_statement" | "empty_statement") {
                continue;
            }
            let d = field(top, "declaration").unwrap_or(top);
            if !matches!(
                d.kind(),
                "class_declaration"
                    | "type_alias_declaration"
                    | "interface_declaration"
                    | "function_declaration"
            ) {
                return;
            }
            let Some(n) = name(d, s) else { return };
            *names.entry(n).or_insert(0u32) += 1;
            decls.push((top, d, n));
        }
        for (top, d, n) in decls {
            if names[n] != 1 {
                continue;
            }
            if top.kind() == "export_statement" && !tok(top, "default") && !module.has_import(n) {
                if let Some((kind, body, k)) = props(d) {
                    if at(&idx, d, k, n).is_some() {
                        let mut counts = BTreeMap::new();
                        // Computed members can collide at runtime; unsupported
                        // index/mapped/call signatures do not prove a nominal property.
                        let members: Vec<_> = children(body).collect();
                        if members.iter().all(|m| {
                            field(*m, "name").is_some_and(|v| {
                                matches!(
                                    v.kind(),
                                    "property_identifier" | "private_property_identifier"
                                )
                            })
                        }) {
                            for m in &members {
                                *counts.entry(name(*m, s)).or_insert(0u32) += 1
                            }
                            for m in members {
                                let Some(prop) = name(m, s) else { continue };
                                if counts[&Some(prop)] != 1 {
                                    continue;
                                }
                                if let (Some(sig), Some(id)) = (
                                    member_sig(m, s, kind),
                                    at(&idx, m, "method", &format!("{n}::{prop}")),
                                ) {
                                    self.targets.insert(
                                        (f.path.clone(), n.into(), kind, prop.into()),
                                        (id.into(), sig),
                                    );
                                }
                            }
                        }
                    }
                }
            }
            if d.kind() == "function_declaration" {
                if let Some(site) = call_site(d, n, s, f, &idx, &names, module) {
                    self.sites.push(site)
                }
            }
        }
    }
    pub(super) fn apply(
        self,
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for s in self.sites {
            if covered.contains(s.file.as_str()) {
                continue;
            }
            let Some(b) = modules.0.get(&s.file).and_then(|m| imported(&s, m)) else {
                continue;
            };
            let Some(target_file) = paths.module(&s.file, &b.module) else {
                continue;
            };
            if covered.contains(target_file.as_str()) {
                continue;
            }
            if let Some((id, _)) = self
                .targets
                .get(&(target_file, b.name, s.kind, s.member))
                .filter(|(_, sig)| *sig == s.args)
            {
                let metadata = match s.kind {
                    Kind::Static => {
                        serde_json::json!({"basis":"ts-imported-static-method","runtimeVerified":false})
                    }
                    Kind::Contract => {
                        serde_json::json!({"basis":"ts-callable-type-property","dispatch":"declared-signature","runtimeVerified":false})
                    }
                };
                out.entry(s.file).or_default().push(Edge {
                    source: s.caller,
                    target: id.clone(),
                    kind: "calls".into(),
                    provenance: "heuristic".into(),
                    line: Some(s.pos.0),
                    column: Some(s.pos.1),
                    metadata,
                });
            }
        }
        out
    }
}
fn call_site(
    d: Node<'_>,
    n: &str,
    s: &str,
    f: &GraphFile,
    idx: &Index<'_>,
    locals: &BTreeMap<&str, u32>,
    m: &Module,
) -> Option<Site> {
    if field(d, "type_parameters").is_some() {
        return None;
    }
    let ret = one(field(d, "body")?)?;
    if ret.kind() != "return_statement" {
        return None;
    }
    let mut call = one(ret)?;
    if call.kind() == "await_expression" {
        call = one(call)?
    }
    if call.kind() != "call_expression"
        || field(call, "type_arguments").is_some()
        || tok(call, "?.")
        || field(call, "optional_chain").is_some()
    {
        return None;
    }
    let member = field(call, "function")?;
    if member.kind() != "member_expression" || field(member, "optional_chain").is_some() {
        return None;
    }
    let recv = field(member, "object")?;
    let method = field(member, "property")?;
    if recv.kind() != "identifier" || method.kind() != "property_identifier" {
        return None;
    }
    let receiver = text(recv, s);
    let mut params = BTreeMap::new();
    for p in children(field(d, "parameters")?) {
        let (id, ty) = ordinary_param(p)?;
        let nm = text(id, s);
        if nm == "this" || params.insert(nm, ty).is_some() {
            return None;
        }
    }
    let (kind, ty) = if let Some(ty) = params.get(receiver) {
        if ty.kind() != "type_identifier" {
            return None;
        }
        (Kind::Contract, text(*ty, s))
    } else {
        (Kind::Static, receiver)
    };
    if locals.contains_key(ty) || m.binding(ty, kind == Kind::Static).is_none() {
        return None;
    }
    let args: Option<Vec<_>> = children(field(call, "arguments")?)
        .map(|a| match a.kind() {
            "number" if !text(a, s).ends_with('n') => Some(Primitive::Number),
            "string" => Some(Primitive::String),
            "true" | "false" => Some(Primitive::Boolean),
            _ => None,
        })
        .collect();
    Some(Site {
        file: f.path.clone(),
        caller: at(idx, d, "function", n)?.into(),
        ty: ty.into(),
        member: text(method, s).into(),
        kind,
        args: args?,
        pos: idx.position(method),
    })
}
