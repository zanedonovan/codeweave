//! Typed addressable Go selectors within the same source file.
//! The separately certified same-package profile extends explicit declared selectors.
mod cross;
use crate::factory_sites::{atom, children as kids, exact_one, text};
use cg_core::{Edge, GraphFile};
#[cfg(target_os = "linux")]
pub(crate) use cross::source_path as cross_source_path;
pub(super) use cross::Prepared;
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use tree_sitter::Node;
fn field<'t>(n: Node<'t>, k: &str) -> Option<Node<'t>> {
    n.child_by_field_name(k)
}
fn names(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.child_count())
        .filter(move |&i| n.field_name_for_child(i as u32) == Some("name"))
        .filter_map(move |i| n.child(i))
}
fn one(n: Node<'_>) -> Option<Node<'_>> {
    exact_one(kids(n))
}
fn plain<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let t = if n.kind() == "pointer_type" {
        one(n)?
    } else {
        n
    };
    (t.kind() == "type_identifier").then(|| text(t, s))
}
fn qname(n: Node, s: &str) -> Option<String> {
    let name = atom(n, "name", s)?;
    match n.kind() {
        "method_declaration" => Some(format!(
            "{}::{name}",
            plain(field(one(field(n, "receiver")?)?, "type")?, s)?
        )),
        "function_declaration" => Some(name.to_owned()),
        _ => None,
    }
}
#[derive(Default)]
pub(super) struct Bridge(Map<(String, String), Package>);
#[derive(Default)]
struct Package {
    declared: Map<String, usize>,
    proposed: Vec<(String, Vec<String>, Edge, bool)>,
    cross: cross::Package,
}
#[derive(Default)]
struct Local<'s> {
    params: Map<&'s str, &'s str>,
    strings: Set<&'s str>,
    bound: Set<&'s str>,
    fresh: Map<&'s str, (&'s str, usize)>,
}
impl<'s> Local<'s> {
    fn collect(n: Node, s: &'s str) -> Option<Self> {
        if field(n, "type_parameters").is_some() {
            return None;
        }
        let mut loc = Self::default();
        let mut used = Set::new();
        for list in ["parameters", "receiver"]
            .iter()
            .filter_map(|k| field(n, k))
        {
            for p in kids(list) {
                if p.kind() != "parameter_declaration" {
                    return None;
                }
                for id in names(p) {
                    let k = text(id, s);
                    if !used.insert(k) {
                        return None;
                    }
                    let t = field(p, "type")?;
                    if t.kind() == "type_identifier" && text(t, s) == "string" {
                        loc.strings.insert(k);
                    }
                    if let Some(t) = plain(t, s) {
                        loc.params.insert(k, t);
                    }
                }
            }
        }
        if field(n, "result").is_some_and(|r| {
            r.kind() == "parameter_list" && kids(r).any(|p| names(p).next().is_some())
        }) {
            return None;
        }
        let block = field(n, "body")?;
        let mut stack = vec![block];
        while let Some(v) = stack.pop() {
            stack.extend(kids(v));
            match v.kind() {
                "block" if v != block => return None,
                "if_statement"
                | "for_statement"
                | "expression_switch_statement"
                | "type_switch_statement"
                | "select_statement"
                | "func_literal"
                | "type_declaration"
                | "var_declaration"
                | "const_declaration"
                | "assignment_statement"
                | "labeled_statement"
                | "goto_statement" => return None,
                "short_var_declaration" => {
                    let id = one(field(v, "left")?)?;
                    let val = one(field(v, "right")?)?;
                    if id.kind() != "identifier"
                        || val.kind() != "composite_literal"
                        || kids(field(val, "body")?).next().is_some()
                    {
                        return None;
                    }
                    let name = text(id, s);
                    let ty = field(val, "type")?;
                    if ty.kind() != "type_identifier" || !used.insert(name) {
                        return None;
                    }
                    loc.fresh.insert(name, (text(ty, s), v.end_byte()));
                }
                _ => (),
            }
        }
        loc.bound = used;
        Some(loc)
    }
    fn of(&self, k: &str, off: usize) -> Option<&'s str> {
        self.params.get(k).copied().or_else(|| {
            self.fresh
                .get(k)
                .filter(|(_, end)| *end <= off)
                .map(|p| p.0)
        })
    }
}
fn string_params(n: Node, s: &str) -> Option<usize> {
    let mut count = 0;
    for p in kids(field(n, "parameters")?) {
        if p.kind() != "parameter_declaration" || atom(p, "type", s) != Some("string") {
            return None;
        }
        count += names(p).count().max(1)
    }
    Some(count)
}
fn plain_file(path: &str, s: &str) -> bool {
    let base = path.rsplit('/').next().unwrap_or(path);
    !base.contains('_')
        && !base.starts_with('.')
        && !s
            .lines()
            .take_while(|line| !line.trim_start().starts_with("package "))
            .any(|l| {
                let l = l.trim_start();
                l.starts_with("//go:build") || l.starts_with("// +build")
            })
}
impl Bridge {
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node, pkg: &str) {
        let package_name = pkg;
        let pkg = self
            .0
            .entry((
                f.path.rsplit_once('/').map_or("", |t| t.0).into(),
                pkg.into(),
            ))
            .or_default();
        let mut anchors: Map<_, Vec<_>> = Map::new();
        for (i, off) in crate::lexical::positioned_offsets(
            s,
            f.nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (i, n.start_line, n.start_column)),
        ) {
            let n = &f.nodes[i];
            anchors
                .entry((off, n.qualified_name.as_str()))
                .or_default()
                .push(n);
        }
        let mut structs = Map::new();
        let mut struct_nodes = Map::new();
        let mut methods = Map::new();
        let mut funcs = Map::new();
        let mut imports = Set::new();
        let mut allowed = plain_file(&f.path, s);
        for outer in kids(root) {
            if matches!(
                outer.kind(),
                "type_declaration" | "var_declaration" | "const_declaration" | "import_declaration"
            ) {
                let mut list = kids(outer).collect::<Vec<_>>();
                while let Some(n) = list.pop() {
                    match n.kind() {
                        "import_spec_list" | "var_spec_list" => list.extend(kids(n)),
                        "import_spec" => {
                            let path = atom(n, "path", s).unwrap_or("").trim_matches(['"', '`']);
                            // Default import names are defined by the imported package, not its path.
                            if atom(n, "name", s).is_none()
                                && !matches!(path, "database/sql" | "net/http")
                            {
                                allowed = false;
                            }
                            let alias =
                                atom(n, "name", s).unwrap_or(path.rsplit('/').next().unwrap_or(""));
                            if alias == "." || path == "C" {
                                allowed = false
                            }
                            imports.insert(alias);
                        }
                        "type_spec" | "type_alias" | "var_spec" | "const_spec" => {
                            for v in names(n) {
                                *pkg.declared.entry(text(v, s).into()).or_default() += 1;
                            }
                            if n.kind() != "type_spec" || field(n, "type_parameters").is_some() {
                                continue;
                            }
                            let Some(ty) = field(n, "type").filter(|v| v.kind() == "struct_type")
                            else {
                                continue;
                            };
                            let Some(name) = atom(n, "name", s) else {
                                continue;
                            };
                            let mut fields = Map::new();
                            let mut usable = true;
                            if let Some(body) =
                                kids(ty).find(|b| b.kind() == "field_declaration_list")
                            {
                                for d in kids(body) {
                                    let items: Vec<_> = names(d).collect();
                                    if items.is_empty() {
                                        usable = false;
                                        break;
                                    }
                                    for id in items {
                                        if fields
                                            .insert(
                                                text(id, s),
                                                field(d, "type").and_then(|t| plain(t, s)),
                                            )
                                            .is_some()
                                        {
                                            usable = false
                                        }
                                    }
                                }
                            }
                            if usable {
                                structs.insert(name, fields);
                                if let Some([node]) =
                                    anchors.get(&(n.start_byte(), name)).map(Vec::as_slice)
                                {
                                    if node.kind == "struct"
                                        && node.file_path == f.path
                                        && node.end_line == n.end_position().row as u32 + 1
                                        && node.scip_symbol.is_none()
                                    {
                                        struct_nodes.insert(name, node.id.as_str());
                                    }
                                }
                            }
                        }
                        _ => (),
                    }
                }
            } else if matches!(outer.kind(), "method_declaration" | "function_declaration") {
                let Some(q) = qname(outer, s) else { continue };
                *pkg.declared.entry(q.clone()).or_default() += 1;
                let kind = if outer.kind() == "method_declaration" {
                    "method"
                } else {
                    "function"
                };
                let Some([node]) = anchors
                    .get(&(outer.start_byte(), q.as_str()))
                    .map(Vec::as_slice)
                else {
                    continue;
                };
                if node.kind == kind && node.end_line == outer.end_position().row as u32 + 1 {
                    if kind == "method" {
                        if let Some(cnt) = string_params(outer, s) {
                            methods.insert(q.clone(), (node.id.as_str(), cnt));
                        }
                    }
                    funcs.insert(outer.id(), (node.id.as_str(), outer));
                }
            }
        }
        let local = allowed && !methods.is_empty();
        let cross = cfg!(target_os = "linux")
            && allowed
            && imports.is_empty()
            && cross::plain_package_file(f, s, root, package_name, struct_nodes.len(), funcs.len())
            && pkg.cross.admit(f, &structs, &struct_nodes, &methods);
        if !local && !cross {
            return;
        }
        let mut bindings = Map::new();
        for (i, off) in crate::lexical::reference_positions(
            s,
            f.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls" && r.reference_name.contains('.')),
        ) {
            let r = &f.references[i];
            let proof = (|| {
                let tok = root.descendant_for_byte_range(off, off + 1)?;
                if tok.kind() != "identifier" {
                    return None;
                }
                let sel = tok.parent()?;
                if sel.kind() != "selector_expression" || field(sel, "operand") != Some(tok) {
                    return None;
                }
                let next = sel.parent()?;
                let (field_name, outer) = if next.kind() == "selector_expression"
                    && field(next, "operand") == Some(sel)
                {
                    (Some(atom(sel, "field", s)?), next)
                } else {
                    (None, sel)
                };
                let call = outer.parent()?;
                if call.kind() != "call_expression" || field(call, "function") != Some(outer) {
                    return None;
                }
                let name = text(tok, s);
                let member = atom(outer, "field", s)?;
                let raw = field_name.map_or_else(
                    || format!("{name}.{member}"),
                    |v| format!("{name}.{v}.{member}"),
                );
                if r.reference_name != raw {
                    return None;
                }
                let mut fun = call;
                while !matches!(fun.kind(), "method_declaration" | "function_declaration") {
                    fun = fun.parent()?;
                }
                let (caller, decl) = funcs.get(&fun.id())?;
                if *caller != r.from_node_id {
                    return None;
                }
                let env = bindings
                    .entry(fun.id())
                    .or_insert_with(|| Local::collect(*decl, s))
                    .as_ref()?;
                let ty = env.of(name, off)?;
                let args = kids(field(call, "arguments")?).collect::<Vec<_>>();
                if args.iter().any(|a| {
                    !matches!(
                        a.kind(),
                        "interpreted_string_literal" | "raw_string_literal"
                    ) && !(a.kind() == "identifier" && env.strings.contains(text(*a, s)))
                }) {
                    return None;
                }
                if cross
                    && env.params.contains_key(name)
                    && env.bound.len() <= cross::MAX_BINDINGS
                    && r.scip_symbol.is_none()
                    && r.candidates.is_empty()
                    && r.source_file_path.as_deref().is_none_or(|p| p == f.path)
                    && f.references
                        .iter()
                        .filter(|v| {
                            v.from_node_id == r.from_node_id
                                && v.reference_kind == "calls"
                                && v.line == r.line
                                && v.column == r.column
                        })
                        .count()
                        == 1
                {
                    pkg.cross.site(cross::Site {
                        file: f.path.clone(),
                        source: r.from_node_id.clone(),
                        caller: qname(fun, s)?,
                        raw: r.reference_name.clone(),
                        base: ty.into(),
                        field: field_name.map(str::to_owned),
                        member: member.into(),
                        arity: args.len(),
                        blocked: env.bound.iter().map(|s| (*s).to_owned()).collect(),
                        line: r.line,
                        column: r.column,
                    });
                }
                if !local {
                    return None;
                }
                let base = structs.get(ty)?;
                let mut proof = vec![ty.to_string(), qname(fun, s)?];
                let ty = match field_name {
                    None => ty,
                    Some(field) => {
                        let ty = (*base.get(field)?)?;
                        proof.push(ty.into());
                        ty
                    }
                };
                let target = structs.get(ty)?;
                if target.contains_key(member) {
                    return None;
                }
                let q = format!("{ty}::{member}");
                let (id, arity) = methods.get(&q)?;
                if args.len() != *arity {
                    return None;
                }
                if proof
                    .iter()
                    .any(|p| imports.contains(p.as_str()) || env.bound.contains(p.as_str()))
                    || (*arity > 0 && imports.contains("string"))
                {
                    return None;
                }
                proof.push(q);
                Some((proof, *id, *arity))
            })();
            if let Some((proof, id, arity)) = proof {
                let e = Edge {
                    source: r.from_node_id.clone(),
                    target: id.into(),
                    kind: "calls".into(),
                    line: Some(r.line),
                    column: Some(r.column),
                    provenance: "heuristic".into(),
                    metadata: serde_json::json!({"basis":"go-declared-receiver","runtimeVerified":false}),
                };
                pkg.proposed.push((f.path.clone(), proof, e, arity > 0));
            }
        }
    }
    pub(super) fn prepare_cross(
        &self,
        dir: &cap_std::fs::Dir,
        files: &[GraphFile],
        covered: &Set<&str>,
    ) -> Prepared {
        cross::prepare(
            dir,
            files,
            covered,
            self.0
                .iter()
                .map(|((parent, _), pkg)| (parent.as_str(), &pkg.declared, &pkg.cross)),
        )
    }
    pub(super) fn apply(self, covered: &Set<&str>) -> Map<String, Vec<Edge>> {
        let mut out: Map<String, Vec<Edge>> = Map::new();
        for pkg in self.0.into_values() {
            for (p, keys, e, string) in pkg.proposed {
                if !covered.contains(p.as_str())
                    && keys.iter().all(|k| pkg.declared.get(k) == Some(&1))
                    && (!string || !pkg.declared.contains_key("string"))
                {
                    out.entry(p).or_default().push(e);
                }
            }
        }
        out
    }
}
