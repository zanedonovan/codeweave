//! Bounded nominal TypeScript receiver evidence for full publication only.
//! No source text or inferred binding is serialized into replay units.
mod authority;
use crate::es_modules::{Module, Modules};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Reference};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

const MAX_FACTS: usize = 4096;
const MAX_CST: usize = 65_536;
const MAX_FILES: usize = 512;
const MAX_TOTAL_FACTS: usize = 65_536;
const MAX_POSITIVE_SITES: usize = 8192;
const MAX_CHAIN: usize = 8;
const BASIS: &str = "ts-source-declared-receiver";
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn one(n: Node<'_>) -> Option<Node<'_>> {
    let mut it = kids(n);
    let first = it.next()?;
    it.next().is_none().then_some(first)
}
fn text<'a>(n: Node<'_>, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn token(n: Node<'_>, k: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|x| x.kind() == k)
}
fn name<'a>(n: Node<'_>, s: &'a str) -> Option<&'a str> {
    let t = text(n, s);
    (matches!(
        n.kind(),
        "identifier" | "type_identifier" | "property_identifier"
    ) && crate::resolution::ident(t)
        && t.is_ascii()
        && !t.contains('\\'))
    .then_some(t)
}
fn field<'t>(n: Node<'t>, key: &str) -> Option<Node<'t>> {
    n.child_by_field_name(key)
}
fn location(n: Node<'_>, s: &str, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        s[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn niladic(n: Node<'_>, key: &str) -> bool {
    field(n, key).is_some_and(|p| {
        p.kind()
            == (if key == "arguments" {
                "arguments"
            } else {
                "formal_parameters"
            })
            && kids(p).next().is_none()
    })
}
fn named_import(n: Node<'_>, s: &str, es: &Module) -> Option<usize> {
    let source = field(n, "source")?;
    if source.kind() != "string" {
        return None;
    }
    let raw = text(source, s);
    let literal = raw
        .strip_prefix('\'')
        .and_then(|v| v.strip_suffix('\''))
        .or_else(|| raw.strip_prefix('"')?.strip_suffix('"'))?;
    if literal.contains('\\') || kids(n).count() != 2 {
        return None;
    }
    let clause = kids(n).find(|v| v.kind() == "import_clause")?;
    let ns = one(clause)?;
    if ns.kind() != "named_imports" {
        return None;
    }
    let mut count = 0;
    for spec in kids(ns) {
        if spec.kind() != "import_specifier" {
            return None;
        }
        let original = name(field(spec, "name")?, s)?;
        let local = match field(spec, "alias") {
            Some(a) => name(a, s)?,
            None => original,
        };
        let b = es.binding(local, false)?;
        if b.name != original
            || b.module != literal
            || b.type_only != (token(n, "type") || token(spec, "type"))
        {
            return None;
        }
        count += 1;
    }
    (count > 0).then_some(count)
}
fn declared_type(n: Node<'_>, s: &str) -> Option<String> {
    match field(n, "return_type") {
        None => Some(String::new()),
        Some(t) => {
            let ty = one(t)?;
            let v = text(ty, s);
            (ty.kind() == "predefined_type"
                && matches!(
                    v,
                    "void" | "number" | "boolean" | "string" | "undefined" | "never"
                ))
            .then(|| v.into())
        }
    }
}
fn direct_call(n: Node<'_>) -> Option<Node<'_>> {
    (n.kind() == "expression_statement")
        .then(|| one(n))
        .flatten()
        .filter(|x| x.kind() == "call_expression")
}
fn call_target(n: Node<'_>) -> Option<Node<'_>> {
    if n.kind() != "call_expression"
        || !niladic(n, "arguments")
        || kids(n).count() != 2
        || token(n, "?.")
    {
        return None;
    }
    let target = field(n, "function")?;
    if target.kind() == "member_expression"
        && (kids(target).count() != 2
            || token(target, "?.")
            || field(target, "optional_chain").is_some())
    {
        return None;
    }
    Some(target)
}
fn member<'t, 'a>(n: Node<'t>, s: &'a str) -> Option<(Node<'t>, &'a str)> {
    if n.kind() != "member_expression" {
        return None;
    }
    Some((field(n, "object")?, name(field(n, "property")?, s)?))
}
fn literal_return(n: Node<'_>) -> bool {
    n.kind() == "return_statement"
        && kids(n).all(|x| matches!(x.kind(), "number" | "string" | "true" | "false" | "null"))
        && kids(n).count() <= 1
}
fn helper(n: Node<'_>) -> bool {
    field(n, "body").is_some_and(|b| kids(b).all(literal_return) && kids(b).count() <= 1)
}
fn ordinary_function<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    let nname = field(n, "name")?;
    let id = name(nname, s)?;
    if n.kind() != "function_declaration"
        || s[n.start_byte()..nname.start_byte()].trim() != "function"
        || !niladic(n, "parameters")
        || field(n, "type_parameters").is_some()
        || field(n, "body").is_none()
    {
        return None;
    }
    declared_type(n, s)?;
    Some(id)
}
fn ordinary_method<'s>(n: Node<'_>, s: &'s str) -> Option<(&'s str, String)> {
    let nname = field(n, "name")?;
    let id = name(nname, s)?;
    if !matches!(n.kind(), "method_definition" | "method_signature")
        || id == "constructor"
        || !matches!(s[n.start_byte()..nname.start_byte()].trim(), "" | "public")
        || !niladic(n, "parameters")
        || field(n, "type_parameters").is_some()
        || token(n, "?")
        || token(n, "!")
    {
        return None;
    }
    Some((id, declared_type(n, s)?))
}
fn simple_body(n: Node<'_>, s: &str, helpers: &BTreeSet<String>, allow_this: bool) -> bool {
    field(n, "body").is_some_and(|body| {
        kids(body).all(|st| {
            if literal_return(st) {
                return true;
            }
            let Some(target) = direct_call(st).and_then(call_target) else {
                return false;
            };
            if target.kind() == "identifier" {
                return name(target, s).is_some_and(|id| helpers.contains(id));
            }
            allow_this && member(target, s).is_some_and(|(obj, _)| obj.kind() == "this")
        })
    })
}
#[derive(Clone)]
struct Method {
    id: String,
    ret: String,
}
#[derive(Clone)]
struct Class {
    id: String,
    start: usize,
    exported: bool,
    base: Option<String>,
    contract: Option<String>,
    methods: BTreeMap<String, Method>,
}
#[derive(Clone)]
struct Interface {
    id: String,
    exported: bool,
    methods: BTreeMap<String, String>,
}
#[derive(Default)]
struct Facts {
    stamp: Option<authority::SourceStamp>,
    usable: bool,
    classes: BTreeMap<String, Class>,
    interfaces: BTreeMap<String, Interface>,
}
#[derive(Clone)]
enum Receiver {
    Imported(String),
    This(String),
}
struct Site {
    path: String,
    ordinal: usize,
    reference: [u8; 32],
    proof: Option<(Receiver, String)>,
}

fn reference_digest(r: &Reference) -> Option<[u8; 32]> {
    Some(Sha256::digest(serde_json::to_vec(r).ok()?).into())
}

struct Anchors<'a> {
    f: &'a GraphFile,
    ids: BTreeMap<&'a str, usize>,
    nodes: BTreeMap<(&'a str, &'a str, (u32, u32), (u32, u32)), Option<&'a cg_core::Node>>,
    refs: BTreeMap<usize, Vec<usize>>,
    parents: BTreeMap<&'a str, Option<&'a str>>,
    root: Option<&'a str>,
}
impl<'a> Anchors<'a> {
    fn new(f: &'a GraphFile, s: &str) -> Self {
        let mut ids = BTreeMap::new();
        let mut nodes = BTreeMap::new();
        let mut parents = BTreeMap::new();
        let mut refs = BTreeMap::<usize, Vec<usize>>::new();
        for n in &f.nodes {
            *ids.entry(n.id.as_str()).or_insert(0) += 1;
            nodes
                .entry((
                    n.kind.as_str(),
                    n.qualified_name.as_str(),
                    (n.start_line, n.start_column),
                    (n.end_line, n.end_column),
                ))
                .and_modify(|v| *v = None)
                .or_insert(Some(n));
        }
        for e in f.edges.iter().filter(|e| e.kind == "contains") {
            parents
                .entry(e.target.as_str())
                .and_modify(|v| *v = None)
                .or_insert(Some(e.source.as_str()));
        }
        for (i, b) in crate::lexical::reference_positions(s, f.references.iter().enumerate()) {
            refs.entry(b).or_default().push(i);
        }
        let roots: Vec<_> = f
            .nodes
            .iter()
            .filter(|n| {
                n.kind == "file" && n.file_path == f.path && ids.get(n.id.as_str()) == Some(&1)
            })
            .collect();
        let root = if let [n] = roots.as_slice() {
            Some(n.id.as_str())
        } else {
            None
        };
        Self {
            f,
            ids,
            nodes,
            refs,
            parents,
            root,
        }
    }
    fn node(
        &self,
        n: Node<'_>,
        s: &str,
        k: &str,
        q: &str,
        nm: &str,
        parent: Option<&str>,
    ) -> Option<String> {
        let v = self
            .nodes
            .get(&(k, q, location(n, s, false), location(n, s, true)))?
            .as_ref()?;
        let parent = parent.or(self.root)?;
        if v.file_path != self.f.path
            || v.language != self.f.language
            || v.scip_symbol.is_some()
            || v.name != nm
            || self.ids.get(v.id.as_str()) != Some(&1)
            || self.parents.get(v.id.as_str()).copied().flatten() != Some(parent)
        {
            return None;
        }
        Some(v.id.clone())
    }
    fn matching(&self, n: Node<'_>, k: &str, sp: &str) -> Vec<usize> {
        self.refs
            .get(&n.start_byte())
            .into_iter()
            .flatten()
            .copied()
            .filter(|i| {
                let r = &self.f.references[*i];
                r.reference_kind == k && r.reference_name == sp
            })
            .collect()
    }
    fn exact(&self, n: Node<'_>, k: &str, sp: &str, owner: &str) -> Option<usize> {
        let m = self.matching(n, k, sp);
        if self
            .refs
            .get(&n.start_byte())?
            .iter()
            .filter(|i| self.f.references[**i].reference_kind == k)
            .count()
            != 1
        {
            return None;
        }
        let [i] = m.as_slice() else {
            return None;
        };
        let r = &self.f.references[*i];
        (r.from_node_id == owner
            && r.scip_symbol.is_none()
            && r.source_file_path
                .as_ref()
                .is_none_or(|p| p == &self.f.path))
        .then_some(*i)
    }
}
fn decl(item: Node<'_>) -> (Node<'_>, bool) {
    if item.kind() == "export_statement" {
        if let Some(n) = field(item, "declaration") {
            return (
                n,
                !token(item, "default") && !token(item, "type") && !token(item, "decorator"),
            );
        }
    }
    (item, false)
}
fn heritage(
    n: Node<'_>,
    s: &str,
    anchors: &Anchors<'_>,
    owner: &str,
) -> Option<(Option<String>, Option<String>)> {
    let mut base = None;
    let mut contract = None;
    if let Some(h) = kids(n).find(|c| c.kind() == "class_heritage") {
        for clause in kids(h) {
            let target = one(clause)?;
            let v = name(target, s)?.to_owned();
            match clause.kind() {
                "extends_clause" if base.is_none() => {
                    anchors.exact(target, "extends", &v, owner)?;
                    base = Some(v);
                }
                "implements_clause" if contract.is_none() => {
                    anchors.exact(target, "implements", &v, owner)?;
                    contract = Some(v);
                }
                _ => return None,
            }
        }
    }
    Some((base, contract))
}
fn class(
    n: Node<'_>,
    exported: bool,
    s: &str,
    a: &Anchors<'_>,
    helpers: &BTreeSet<String>,
) -> Option<(String, Class)> {
    let nn = field(n, "name")?;
    let nm = name(nn, s)?;
    if n.kind() != "class_declaration"
        || s[n.start_byte()..nn.start_byte()].trim() != "class"
        || field(n, "type_parameters").is_some()
        || token(n, "decorator")
    {
        return None;
    }
    let id = a.node(n, s, "class", nm, nm, None)?;
    let (base, contract) = heritage(n, s, a, &id)?;
    let mut methods = BTreeMap::new();
    // Any unknown class element makes the class opaque. In particular a
    // nearer unsupported same-name member is never skipped to its base.
    for m in kids(field(n, "body")?) {
        let (key, ret) = ordinary_method(m, s)?;
        if m.kind() != "method_definition" || !simple_body(m, s, helpers, true) {
            return None;
        }
        let id = a.node(m, s, "method", &format!("{nm}::{key}"), key, Some(&id))?;
        if methods.insert(key.into(), Method { id, ret }).is_some() {
            return None;
        }
    }
    Some((
        nm.into(),
        Class {
            id,
            start: n.start_byte(),
            exported,
            base,
            contract,
            methods,
        },
    ))
}
fn interface(n: Node<'_>, exported: bool, s: &str, a: &Anchors<'_>) -> Option<(String, Interface)> {
    let nn = field(n, "name")?;
    let nm = name(nn, s)?;
    if n.kind() != "interface_declaration"
        || s[n.start_byte()..nn.start_byte()].trim() != "interface"
        || field(n, "type_parameters").is_some()
        || kids(n).any(|x| {
            !matches!(
                x.kind(),
                "type_identifier" | "interface_body" | "object_type"
            )
        })
    {
        return None;
    }
    let id = a.node(n, s, "interface", nm, nm, None)?;
    let mut methods = BTreeMap::new();
    for m in kids(field(n, "body")?) {
        let (key, ret) = ordinary_method(m, s)?;
        if m.kind() != "method_signature"
            || ret.is_empty()
            || methods.insert(key.into(), ret).is_some()
        {
            return None;
        }
    }
    Some((
        nm.into(),
        Interface {
            id,
            exported,
            methods,
        },
    ))
}
fn new_binding<'t, 'a>(n: Node<'t>, s: &'a str) -> Option<(&'a str, &'a str, Node<'t>)> {
    if n.kind() != "lexical_declaration" || !token(n, "const") {
        return None;
    }
    let d = one(n)?;
    if d.kind() != "variable_declarator" || kids(d).count() != 2 {
        return None;
    }
    let local = name(field(d, "name")?, s)?;
    let new = field(d, "value")?;
    if new.kind() != "new_expression" || !niladic(new, "arguments") || kids(new).count() != 2 {
        return None;
    }
    let ty = name(field(new, "constructor")?, s)?;
    (local != ty).then_some((local, ty, new))
}
fn local_positive<'a>(
    n: Node<'_>,
    s: &'a str,
    a: &Anchors<'_>,
    es: &Module,
    blocked: &BTreeSet<usize>,
) -> Option<(usize, Receiver, String)> {
    let nm = ordinary_function(n, s)?;
    let owner = a.node(n, s, "function", nm, nm, None)?;
    let stmts = kids(field(n, "body")?).collect::<Vec<_>>();
    let [binding, st] = stmts.as_slice() else {
        return None;
    };
    let (local, ty, new) = new_binding(*binding, s)?;
    let call = direct_call(*st)?;
    let (obj, method) = member(call_target(call)?, s)?;
    if obj.kind() != "identifier" || name(obj, s)? != local || es.binding(ty, true).is_none() {
        return None;
    }
    let ctor = a.exact(new, "instantiates", ty, &owner)?;
    if blocked.contains(&ctor) {
        return None;
    }
    let index = a.exact(call, "calls", &format!("{local}.{method}"), &owner)?;
    Some((index, Receiver::Imported(ty.into()), method.into()))
}
fn walk(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(kids(n));
        Some(n)
    })
}
fn managed(
    n: Node<'_>,
    s: &str,
    a: &Anchors<'_>,
    locals: &BTreeSet<String>,
    this_: bool,
    own: Option<&BTreeMap<String, Method>>,
) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for st in walk(n).filter(|n| n.kind() == "expression_statement") {
        let Some(call) = direct_call(st) else {
            continue;
        };
        let Some((obj, m)) = field(call, "function").and_then(|n| member(n, s)) else {
            continue;
        };
        let spelling = if this_ && obj.kind() == "this" {
            if own.is_some_and(|methods| methods.contains_key(m)) {
                continue;
            }
            m.into()
        } else if obj.kind() == "identifier" && name(obj, s).is_some_and(|v| locals.contains(v)) {
            format!("{}.{}", text(obj, s), m)
        } else {
            continue;
        };
        if !a.matching(call, "calls", &spelling).is_empty() {
            out.extend(
                a.refs
                    .get(&call.start_byte())
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|i| a.f.references[*i].reference_kind == "calls"),
            );
        }
    }
    out
}
fn constructed_names(n: Node<'_>, s: &str) -> BTreeSet<String> {
    walk(n)
        .filter(|v| {
            v.kind() == "variable_declarator"
                && field(*v, "value").is_some_and(|x| x.kind() == "new_expression")
        })
        .filter_map(|v| name(field(v, "name")?, s).map(str::to_owned))
        .collect()
}

#[derive(Default)]
pub(super) struct Bridge {
    files: BTreeMap<String, Facts>,
    sites: Vec<Site>,
    total_facts: usize,
    exhausted: bool,
}
impl Bridge {
    pub(super) fn read(dir: &Dir, path: &str) -> Option<(Vec<u8>, authority::SourceStamp)> {
        authority::read(dir, path)
    }
    pub(super) fn scan(
        &mut self,
        f: &GraphFile,
        s: &str,
        es: &Module,
        stamp: Option<authority::SourceStamp>,
    ) {
        if f.language != "typescript" || !f.path.ends_with(".ts") || f.path.ends_with(".d.ts") {
            return;
        }
        if f.nodes.len() > MAX_FACTS || f.references.len() > MAX_FACTS {
            self.exhausted = true;
            return;
        }
        self.total_facts = self
            .total_facts
            .saturating_add(f.nodes.len() + f.references.len());
        if self.files.len() >= MAX_FILES || self.total_facts > MAX_TOTAL_FACTS {
            self.exhausted = true;
            self.files.clear();
        }
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for("typescript")
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(s, None))
        else {
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            return;
        }
        if root.descendant_count() > MAX_CST {
            self.exhausted = true;
            self.files.clear();
            return;
        }
        let a = Anchors::new(f, s);
        let blocked = crate::lexical::blocked(&f.language, s, &f.references);
        let top: Vec<_> = kids(root).map(decl).collect();
        let helpers = top
            .iter()
            .filter_map(|(n, _)| {
                ordinary_function(*n, s)
                    .filter(|_| helper(*n))
                    .map(str::to_owned)
            })
            .collect::<BTreeSet<_>>();
        let mut facts = Facts {
            stamp,
            usable: f.diagnostics.is_empty(),
            ..Default::default()
        };
        // A whole-module restricted profile. Unsupported or merging declarations
        // cannot disappear from a uniqueness census. No top-level executable code.
        let mut names = BTreeSet::new();
        let mut bound = BTreeSet::new();
        for (local, b) in es.declared_imports() {
            if !bound.insert(local.to_owned())
                || matches!(b.name.as_str(), "*" | "default")
                || authority::module_path(&f.path, &b.module).is_none()
            {
                facts.usable = false;
            }
        }
        let mut imported = 0;
        for (n, exported) in &top {
            if n.kind() == "import_statement" {
                if let Some(n) = named_import(*n, s, es) {
                    imported += n;
                } else {
                    facts.usable = false;
                }
                continue;
            }
            let Some(nm) = field(*n, "name").and_then(|q| name(q, s)) else {
                facts.usable = false;
                continue;
            };
            if !names.insert(nm.to_owned()) || bound.contains(nm) {
                facts.usable = false;
            }
            match n.kind() {
                "class_declaration" => {
                    if let Some((nm, c)) = class(*n, *exported, s, &a, &helpers) {
                        facts.classes.insert(nm, c);
                    } else {
                        facts.usable = false;
                    }
                }
                "interface_declaration" => {
                    if let Some((nm, i)) = interface(*n, *exported, s, &a) {
                        facts.interfaces.insert(nm, i);
                    } else {
                        facts.usable = false;
                    }
                }
                "function_declaration" => {
                    if ordinary_function(*n, s).is_none()
                        || (!helper(*n) && local_positive(*n, s, &a, es, &blocked).is_none())
                    {
                        facts.usable = false;
                    }
                }
                _ => facts.usable = false,
            }
        }
        if imported != bound.len()
            || kids(root).any(|n| {
                n.kind() == "export_statement"
                    && (token(n, "decorator") || token(n, "default") || token(n, "type"))
            })
        {
            facts.usable = false;
        }
        if walk(root).any(|n| {
            matches!(
                n.kind(),
                "identifier" | "property_identifier" | "type_identifier"
            ) && matches!(
                text(n, s),
                "Object"
                    | "Reflect"
                    | "eval"
                    | "Function"
                    | "prototype"
                    | "__proto__"
                    | "Proxy"
                    | "globalThis"
                    | "require"
            )
        }) {
            facts.usable = false;
        }
        // Triple-slash compiler directives and dynamic operations cannot be
        // hidden inside an otherwise syntactically ordinary module.
        if s.lines().any(|line| line.trim_start().starts_with("///"))
            || s.contains("@ts-ignore")
            || s.contains("@ts-nocheck")
        {
            facts.usable = false;
        }
        let mut observed = BTreeSet::new();
        let mut positives = BTreeMap::new();
        for (n, _) in &top {
            if n.kind() == "function_declaration" {
                let locals = constructed_names(*n, s);
                observed.extend(managed(*n, s, &a, &locals, false, None));
                if let Some((i, recv, m)) = local_positive(*n, s, &a, es, &blocked) {
                    positives.insert(i, (recv, m));
                }
            } else if matches!(n.kind(), "class_declaration" | "abstract_class_declaration") {
                let heritage = kids(*n).any(|c| c.kind() == "class_heritage");
                let ordinary = field(*n, "name")
                    .and_then(|x| name(x, s))
                    .and_then(|nm| facts.classes.get(nm));
                if heritage || ordinary.is_some() {
                    observed.extend(managed(
                        *n,
                        s,
                        &a,
                        &BTreeSet::new(),
                        true,
                        if heritage {
                            None
                        } else {
                            ordinary.map(|c| &c.methods)
                        },
                    ));
                }
                if !heritage {
                    continue;
                }
                if let Some(nm) = field(*n, "name").and_then(|x| name(x, s)) {
                    if let Some(c) = facts.classes.get(nm) {
                        if let Some(body) = field(*n, "body") {
                            for m in kids(body) {
                                let Some(key) = field(m, "name").and_then(|x| name(x, s)) else {
                                    continue;
                                };
                                let Some(owner) = c.methods.get(key) else {
                                    continue;
                                };
                                if let Some(body) = field(m, "body") {
                                    for st in kids(body) {
                                        if let Some(call) = direct_call(st) {
                                            if let Some((obj, member)) =
                                                call_target(call).and_then(|t| self::member(t, s))
                                            {
                                                if obj.kind() == "this" {
                                                    if let Some(i) =
                                                        a.exact(call, "calls", member, &owner.id)
                                                    {
                                                        positives.insert(
                                                            i,
                                                            (
                                                                Receiver::This(nm.into()),
                                                                member.into(),
                                                            ),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if self.sites.len().saturating_add(observed.len()) > MAX_POSITIVE_SITES {
            self.exhausted = true;
            self.files.clear();
        }
        // Exact raw-site vetoes remain additive even if the bounded positive
        // census is exhausted; only a compact digest (not source/ref bodies).
        for i in observed {
            let proof = (!self.exhausted && facts.usable)
                .then(|| positives.remove(&i))
                .flatten();
            if let Some(reference) = reference_digest(&f.references[i]) {
                self.sites.push(Site {
                    path: f.path.clone(),
                    ordinal: i,
                    reference,
                    proof,
                });
            }
        }
        if !self.exhausted {
            self.files.insert(f.path.clone(), facts);
        }
    }
}

#[derive(Default)]
pub(super) struct Prepared {
    pub(super) vetoes: BTreeMap<String, BTreeSet<usize>>,
    pub(super) links: BTreeMap<String, Vec<Edge>>,
    checks: authority::Checks,
    exhausted: bool,
    emitted: Vec<(String, String, String, Option<u32>, Option<u32>)>,
}
impl Prepared {
    pub(super) fn full_only(&self) -> bool {
        !self.vetoes.is_empty()
    }
    pub(super) fn drain(&mut self, files: &[GraphFile], local: &mut BTreeMap<String, Vec<Edge>>) {
        let by: BTreeMap<_, _> = files.iter().map(|f| (f.path.as_str(), f)).collect();
        for (path, links) in std::mem::take(&mut self.links) {
            let previous = local.entry(path.clone()).or_default();
            let structural = by
                .get(path.as_str())
                .map(|f| f.edges.as_slice())
                .unwrap_or_default();
            for e in links {
                let same = |other: &Edge| {
                    other.kind == "calls"
                        && other.source == e.source
                        && other.line == e.line
                        && other.column == e.column
                };
                if !previous.iter().any(same) && !structural.iter().any(same) {
                    self.emitted.push((
                        path.clone(),
                        e.source.clone(),
                        e.target.clone(),
                        e.line,
                        e.column,
                    ));
                    previous.push(e);
                }
            }
        }
        self.emitted.sort();
    }
    pub(super) fn cap_abstained(&self) -> bool {
        self.exhausted && self.full_only()
    }
    pub(super) fn frame(&self, h: &mut sha2::Sha256) -> anyhow::Result<()> {
        if self.full_only() {
            crate::frame(h, b"ts-nominal-full-only-v1");
            crate::frame(h, &serde_json::to_vec(&self.vetoes)?);
            crate::frame(h, &[u8::from(self.exhausted)]);
            crate::frame(h, &serde_json::to_vec(&self.emitted)?);
            self.checks.frame(h)?;
        }
        Ok(())
    }
    pub(super) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        self.checks.recheck(dir)
    }
}
struct Lookup<'a> {
    counts: &'a BTreeMap<&'a str, usize>,
    files: &'a BTreeMap<String, Facts>,
    modules: &'a Modules,
    covered: &'a BTreeSet<&'a str>,
    dir: &'a Dir,
    checks: &'a mut authority::Checks,
}
impl Lookup<'_> {
    fn visible(&mut self, path: &str, module: bool) -> bool {
        let f = self.files.get(path);
        let stamp = f.and_then(|x| x.stamp.as_ref());
        let authority = self.checks.requires(self.dir, path, module, stamp);
        authority && !self.covered.contains(path) && f.is_some_and(|f| f.usable)
    }
    fn binding(&mut self, from: &str, local: &str, value: bool) -> Option<(String, String)> {
        let b = self.modules.0.get(from)?.binding(local, value)?;
        if matches!(b.name.as_str(), "default" | "*") {
            return None;
        }
        let path = authority::module_path(from, &b.module)?;
        self.visible(&path, true).then_some((path, b.name))
    }
    fn class_binding(&mut self, from: &str, local: &str) -> Option<(String, String)> {
        if let Some(c) = self.files.get(from)?.classes.get(local) {
            return c.exported.then(|| (from.into(), local.into()));
        }
        let (path, name) = self.binding(from, local, true)?;
        let c = self.files.get(&path)?.classes.get(&name)?;
        (c.exported && self.modules.0.get(&path)?.exports_own_name(&name)).then_some((path, name))
    }
    fn iface(&mut self, from: &str, name: &str) -> Option<Interface> {
        if let Some(i) = self.files.get(from)?.interfaces.get(name) {
            return (i.exported && self.counts.get(i.id.as_str()) == Some(&1)).then(|| i.clone());
        }
        let (path, key) = self.binding(from, name, false)?;
        let i = self.files.get(&path)?.interfaces.get(&key)?;
        (i.exported && self.counts.get(i.id.as_str()) == Some(&1)).then(|| i.clone())
    }
    fn chain(&mut self, mut path: String, mut name: String) -> Option<Vec<(String, Class)>> {
        let mut out = vec![];
        let mut seen = BTreeSet::new();
        for _ in 0..MAX_CHAIN {
            if !self.visible(&path, false) || !seen.insert((path.clone(), name.clone())) {
                return None;
            }
            let c = self.files.get(&path)?.classes.get(&name)?.clone();
            if !c.exported
                || self.counts.get(c.id.as_str()) != Some(&1)
                || c.methods
                    .values()
                    .any(|m| self.counts.get(m.id.as_str()) != Some(&1))
            {
                return None;
            }
            let base = c.base.clone();
            out.push((path.clone(), c));
            let Some(base) = base else {
                break;
            };
            let (next_path, next_name) = self.class_binding(&path, &base)?;
            if next_path == path
                && self.files.get(&next_path)?.classes.get(&next_name)?.start >= out.last()?.1.start
            {
                return None;
            }
            (path, name) = (next_path, next_name);
        }
        if out.last()?.1.base.is_some() {
            return None;
        }
        for (i, (path, c)) in out.iter().enumerate() {
            for (name, method) in &c.methods {
                if let Some(base) = out[i + 1..]
                    .iter()
                    .find_map(|(_, base)| base.methods.get(name))
                {
                    if method.ret != base.ret {
                        return None;
                    }
                }
            }
            if let Some(contract) = &c.contract {
                let iface = self.iface(path, contract)?;
                for (name, ret) in &iface.methods {
                    let m = out[i..].iter().find_map(|(_, c)| c.methods.get(name))?;
                    if &m.ret != ret {
                        return None;
                    }
                }
            }
        }
        Some(out)
    }
    fn target(&mut self, site: &Site) -> Option<String> {
        if !self.visible(&site.path, false) {
            return None;
        }
        let (receiver, member) = site.proof.as_ref()?;
        let (path, name) = match receiver {
            Receiver::Imported(local) => self.binding(&site.path, local, true)?,
            Receiver::This(class) => (site.path.clone(), class.clone()),
        };
        if matches!(receiver, Receiver::Imported(_))
            && !self.modules.0.get(&path)?.exports_own_name(&name)
        {
            return None;
        }
        let chain = self.chain(path, name)?;
        // For this-navigation, a class whose actual declared base disappeared
        // is not a basis for a guessed inherited target.
        if matches!(receiver, Receiver::This(_)) && chain.first()?.1.base.is_none() {
            return None;
        }
        chain
            .iter()
            .find_map(|(_, c)| c.methods.get(member).map(|m| m.id.clone()))
    }
}
impl Bridge {
    pub(super) fn prepare(
        self,
        dir: &Dir,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        modules: &Modules,
        declared: &BTreeMap<String, Vec<Edge>>,
        other: &BTreeMap<String, Vec<Edge>>,
    ) -> anyhow::Result<Prepared> {
        if self.sites.is_empty() {
            return Ok(Prepared::default());
        }
        let mut out = Prepared {
            exhausted: self.exhausted,
            ..Default::default()
        };
        let by_file: BTreeMap<_, _> = files.iter().map(|f| (f.path.as_str(), f)).collect();
        let mut counts = BTreeMap::<&str, usize>::new();
        if !self.exhausted {
            for n in files.iter().flat_map(|f| &f.nodes) {
                *counts.entry(n.id.as_str()).or_default() += 1;
            }
        }
        let mut lookup = Lookup {
            counts: &counts,
            files: &self.files,
            modules,
            covered,
            dir,
            checks: &mut out.checks,
        };
        for s in &self.sites {
            if covered.contains(s.path.as_str()) {
                continue;
            }
            let f = by_file.get(s.path.as_str()).ok_or_else(|| {
                anyhow::anyhow!("admitted TypeScript nominal source absent before resolution")
            })?;
            let r = f.references.get(s.ordinal).ok_or_else(|| {
                anyhow::anyhow!("TypeScript nominal raw reference ordinal absent")
            })?;
            anyhow::ensure!(
                reference_digest(r) == Some(s.reference),
                "TypeScript nominal raw reference changed before resolution; retry"
            );
            let same = |e: &Edge| {
                e.kind == "calls"
                    && e.source == r.from_node_id
                    && e.line == Some(r.line)
                    && e.column == Some(r.column)
            };
            // Existing independent ordinary replay retains authority; no new
            // certificate, full-only applicability, duplicate or relabeling.
            if declared.get(&s.path).is_some_and(|es| es.iter().any(same)) {
                continue;
            }
            out.vetoes
                .entry(s.path.clone())
                .or_default()
                .insert(s.ordinal);
            // A different independently proved bridge or structural occurrence
            // at this site is a conflict, not a reason to append another edge.
            if f.edges.iter().any(same) || other.get(&s.path).is_some_and(|es| es.iter().any(same))
            {
                continue;
            }
            if self.exhausted || counts.get(r.from_node_id.as_str()) != Some(&1) {
                continue;
            }
            if let Some(target) = lookup
                .target(s)
                .filter(|t| counts.get(t.as_str()) == Some(&1))
            {
                out.links.entry(s.path.clone()).or_default().push(Edge{source:r.from_node_id.clone(),target,kind:"calls".into(),line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":BASIS,"dispatch":"possible-virtual","runtimeVerified":false})});
            }
        }
        if out.checks.exhausted() {
            out.exhausted = true;
            out.links.clear();
        }
        Ok(out)
    }
}
