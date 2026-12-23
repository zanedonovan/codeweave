//! An explicit package variable assignment is not an interface invocation.
//! Certify a bounded, ordinary source-declared method set in the same package.
use crate::factory_sites::{atom, children as kids, exact_one, text, Sites};
use crate::resolution::GoModules;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use tree_sitter::Node;
fn fld<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn one(n: Node<'_>) -> Option<Node<'_>> {
    exact_one(kids(n))
}
fn names(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.child_count())
        .filter(move |&i| n.field_name_for_child(i as u32) == Some("name"))
        .filter_map(move |i| n.child(i))
}
fn point(n: Node, s: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        s[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn ids(n: Node<'_>, s: &str) -> Vec<String> {
    let mut stack = vec![n];
    let mut out = vec![];
    while let Some(x) = stack.pop() {
        if let Some(id) = ident(x, s) {
            out.push(id.into());
        } else {
            stack.extend(kids(x));
        }
    }
    out
}
fn parent(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |x| x.0)
}
fn ident<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    (n.kind() == "identifier" && crate::resolution::ident(text(n, s))).then(|| text(n, s))
}
type Sig = (Vec<String>, Vec<String>);
fn ty(n: Node, s: &str) -> Option<String> {
    if n.kind() == "slice_type" {
        return Some(format!("[]{}", ty(fld(n, "element")?, s)?));
    }
    if n.kind() != "type_identifier" {
        return None;
    }
    let v = text(n, s);
    match v {
        "byte" | "uint8" => Some("uint8".into()),
        "rune" | "int32" => Some("int32".into()),
        "any" | "error" | "string" | "bool" | "int" | "int8" | "int16" | "int64" | "uint"
        | "uint16" | "uint32" | "uint64" | "uintptr" | "float32" | "float64" | "complex64"
        | "complex128" => Some(v.into()),
        _ => None,
    }
}
fn params(n: Node, s: &str) -> Option<Vec<String>> {
    if n.kind() != "parameter_list" {
        return Some(vec![ty(n, s)?]);
    }
    let mut out = vec![];
    for p in kids(n) {
        if p.kind() != "parameter_declaration" {
            return None;
        }
        let t = ty(fld(p, "type")?, s)?;
        out.extend(std::iter::repeat_n(t, names(p).count().max(1)));
    }
    Some(out)
}
fn sig(n: Node, s: &str) -> Option<Sig> {
    if fld(n, "type_parameters").is_some() {
        return None;
    }
    Some((
        params(fld(n, "parameters")?, s)?,
        fld(n, "result").map_or(Some(vec![]), |r| params(r, s))?,
    ))
}
fn iface(n: Node, s: &str) -> Option<Map<String, Sig>> {
    if n.kind() != "interface_type" {
        return None;
    }
    let mut out = Map::new();
    for m in kids(n) {
        if m.kind() != "method_elem" {
            return None;
        }
        let k = atom(m, "name", s)?;
        if out.insert(k.into(), sig(m, s)?).is_some() {
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}
fn empty_struct(n: Node) -> bool {
    n.kind() == "struct_type"
        && one(n).is_some_and(|b| b.kind() == "field_declaration_list" && kids(b).next().is_none())
}
struct Decl {
    id: String,
    path: String,
    line: u32,
    col: u32,
}
struct Variable {
    decl: Decl,
    interface: String,
}
struct Assignment {
    var: String,
    concrete: String,
    path: String,
    line: u32,
    col: u32,
}
#[derive(Default)]
struct Group {
    opaque: bool,
    paths: Set<String>,
    declared: Map<String, usize>,
    interfaces: Map<String, Map<String, Sig>>,
    concrete: Map<String, Decl>,
    vars: Map<String, Variable>,
    methods: Map<(String, String), Vec<Option<(bool, Sig)>>>,
    writes: Map<String, usize>,
    escaped: Set<String>,
    assignments: Vec<Assignment>,
}
fn source_init(n: Node, s: &str, path: &str) -> Option<Assignment> {
    if atom(n, "name", s)? != "init"
        || kids(fld(n, "parameters")?).next().is_some()
        || fld(n, "result").is_some()
    {
        return None;
    }
    let body = fld(n, "body")?;
    let stmt = one(body)?;
    let stmt = if stmt.kind() == "statement_list" {
        one(stmt)?
    } else {
        stmt
    };
    if stmt.kind() != "assignment_statement"
        || !(0..stmt.child_count()).any(|i| stmt.child(i).is_some_and(|n| n.kind() == "="))
    {
        return None;
    }
    let l = one(fld(stmt, "left")?)?;
    let r = one(fld(stmt, "right")?)?;
    let var = ident(l, s)?;
    if r.kind() != "composite_literal" || kids(fld(r, "body")?).next().is_some() {
        return None;
    }
    let t = fld(r, "type")?;
    if t.kind() != "type_identifier" {
        return None;
    }
    let (line, col) = point(l, s);
    Some(Assignment {
        var: var.into(),
        concrete: text(t, s).into(),
        path: path.into(),
        line,
        col,
    })
}
fn graph_decl(sites: &Sites<'_>, n: Node, s: &str, path: &str) -> Option<Decl> {
    let id = sites.id(n, s)?;
    let (line, col) = point(n, s);
    Some(Decl {
        id: id.into(),
        path: path.into(),
        line,
        col,
    })
}
fn portable_file(path: &str, s: &str) -> bool {
    let base = path.rsplit('/').next().unwrap_or(path);
    !base.contains('_')
        && !base.starts_with('.')
        && !s
            .lines()
            .take_while(|l| !l.trim_start().starts_with("package "))
            .any(|l| l.trim_start().starts_with("//go:") || l.trim_start().starts_with("// +build"))
}
#[derive(Default)]
pub(super) struct Bridge(Map<(String, String), Group>);
impl Bridge {
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node, pkg: &str) {
        let g = self
            .0
            .entry((parent(&f.path).into(), pkg.into()))
            .or_default();
        g.paths.insert(f.path.clone());
        if !portable_file(&f.path, s) || root.has_error() {
            g.opaque = true;
            return;
        }
        let sites = Sites::new(f, s);
        for n in kids(root) {
            match n.kind() {
                "package_clause" => (),
                "import_declaration" => {
                    g.opaque = true;
                }
                "type_declaration" => {
                    for t in kids(n) {
                        if !matches!(t.kind(), "type_spec" | "type_alias") {
                            g.opaque = true;
                            continue;
                        }
                        let Some(name) = atom(t, "name", s) else {
                            g.opaque = true;
                            continue;
                        };
                        *g.declared.entry(name.into()).or_default() += 1;
                        if t.kind() != "type_spec" || fld(t, "type_parameters").is_some() {
                            continue;
                        }
                        let Some(kind) = fld(t, "type") else {
                            continue;
                        };
                        if let Some(i) = iface(kind, s) {
                            g.interfaces.insert(name.into(), i);
                        }
                        if empty_struct(kind) {
                            if let Some(d) = graph_decl(&sites, t, s, &f.path) {
                                g.concrete.insert(name.into(), d);
                            }
                        }
                    }
                }
                "var_declaration" | "const_declaration" => {
                    for v in kids(n).filter(|n| matches!(n.kind(), "var_spec" | "const_spec")) {
                        let ids: Vec<_> = names(v).collect();
                        for id in &ids {
                            *g.declared.entry(text(*id, s).into()).or_default() += 1;
                        }
                        if v.kind() != "var_spec" || ids.len() != 1 || fld(v, "value").is_some() {
                            continue;
                        }
                        let Some(t) = fld(v, "type").filter(|n| n.kind() == "type_identifier")
                        else {
                            continue;
                        };
                        if let Some(d) = graph_decl(&sites, v, s, &f.path) {
                            g.vars.insert(
                                text(ids[0], s).into(),
                                Variable {
                                    decl: d,
                                    interface: text(t, s).into(),
                                },
                            );
                        }
                    }
                    // Grouped or unsupported top-level declarations cannot
                    // hide a duplicate package name in this profile.
                    if kids(n).any(|p| !matches!(p.kind(), "var_spec" | "const_spec")) {
                        g.opaque = true;
                    }
                }
                "function_declaration" => {
                    if atom(n, "name", s) == Some("init") {
                        if let Some(a) = source_init(n, s, &f.path) {
                            g.assignments.push(a);
                        }
                    } else if let Some(name) = atom(n, "name", s) {
                        *g.declared.entry(name.into()).or_default() += 1;
                    } else {
                        g.opaque = true;
                    }
                }
                "method_declaration" => {
                    let (Some(name), Some(recv)) = (
                        atom(n, "name", s),
                        fld(n, "receiver")
                            .and_then(one)
                            .and_then(|r| fld(r, "type")),
                    ) else {
                        g.opaque = true;
                        continue;
                    };
                    let pointer = recv.kind() == "pointer_type";
                    let base = if pointer { one(recv) } else { Some(recv) };
                    let Some(base) = base.filter(|v| v.kind() == "type_identifier") else {
                        g.opaque = true;
                        continue;
                    };
                    let v = sig(n, s).map(|sig| (pointer, sig));
                    g.methods
                        .entry((text(base, s).into(), name.into()))
                        .or_default()
                        .push(v);
                }
                _ => {
                    g.opaque = true;
                }
            }
        }
        let mut pending = vec![root];
        while let Some(n) = pending.pop() {
            pending.extend(kids(n));
            if matches!(
                n.kind(),
                "assignment_statement" | "short_var_declaration" | "range_clause"
            ) {
                if let Some(l) = fld(n, "left") {
                    for id in ids(l, s) {
                        *g.writes.entry(id).or_default() += 1;
                    }
                }
            } else if matches!(
                n.kind(),
                "unary_expression" | "inc_statement" | "dec_statement"
            ) {
                if (0..n.child_count()).any(|i| {
                    n.child(i)
                        .is_some_and(|c| matches!(c.kind(), "&" | "++" | "--"))
                }) {
                    g.escaped.extend(ids(n, s));
                }
            }
        }
    }
    pub(super) fn apply(self, modules: &GoModules, covered: &Set<&str>) -> Map<String, Vec<Edge>> {
        let mut out = Map::<String, Vec<Edge>>::new();
        let mut dirs = Map::<String, usize>::new();
        for k in self.0.keys() {
            *dirs.entry(k.0.clone()).or_default() += 1;
        }
        for ((dir, _), g) in self.0 {
            if g.opaque
                || dirs.get(&dir) != Some(&1)
                || g.paths.iter().any(|p| covered.contains(p.as_str()))
                || !modules.0.keys().any(|p| {
                    p.is_empty()
                        || p == &dir
                        || dir.strip_prefix(p).is_some_and(|s| s.starts_with('/'))
                })
            {
                continue;
            }
            // Stored signature tokens are predeclared types. Any same-package
            // declaration shadowing their spellings makes this finite comparison opaque.
            if g.declared.keys().any(|n| {
                matches!(
                    n.as_str(),
                    "any"
                        | "error"
                        | "string"
                        | "bool"
                        | "byte"
                        | "rune"
                        | "int"
                        | "int8"
                        | "int16"
                        | "int32"
                        | "int64"
                        | "uint"
                        | "uint8"
                        | "uint16"
                        | "uint32"
                        | "uint64"
                        | "uintptr"
                        | "float32"
                        | "float64"
                        | "complex64"
                        | "complex128"
                )
            }) {
                continue;
            }
            for a in &g.assignments {
                if g.writes.get(&a.var) != Some(&1) || g.escaped.contains(&a.var) {
                    continue;
                }
                let Some(v) = g.vars.get(&a.var) else {
                    continue;
                };
                if [&a.var, &v.interface, &a.concrete]
                    .iter()
                    .any(|n| g.declared.get(*n) != Some(&1))
                {
                    continue;
                }
                let (Some(i), Some(c)) =
                    (g.interfaces.get(&v.interface), g.concrete.get(&a.concrete))
                else {
                    continue;
                };
                if !i.iter().all(|(m,sig)|matches!(g.methods.get(&(a.concrete.clone(),m.clone())).map(Vec::as_slice),Some([Some((false,v))])if v==sig)){continue;}
                out.entry(v.decl.path.clone()).or_default().push(Edge{source:v.decl.id.clone(),target:c.id.clone(),kind:"references".into(),line:Some(v.decl.line),column:Some(v.decl.col),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"go-package-interface-initializer","assignmentPath":a.path,"assignmentLine":a.line,"assignmentColumn":a.col,"runtimeVerified":false,"buildVerified":false})});
            }
        }
        out
    }
}
