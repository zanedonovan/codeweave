//! A multi-result expression has no method set. A named local bound to its first
//! result does. Prove a bounded, same-file declaration path before publishing it.
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use tree_sitter::Node;
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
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
fn flat_type<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let t = if n.kind() == "pointer_type" {
        n.named_child(0)?
    } else {
        n
    };
    (t.kind() == "type_identifier").then(|| text(t, s))
}
fn of<'t>(n: Node<'t>, k: &str) -> Option<Node<'t>> {
    n.child_by_field_name(k)
}
fn simple<'s>(n: Node, k: &str, s: &'s str) -> Option<&'s str> {
    let t = of(n, k)?;
    (t.kind() == "identifier" || t.kind() == "type_identifier" || t.kind() == "field_identifier")
        .then(|| text(t, s))
}
fn names(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.child_count())
        .filter(move |&i| n.field_name_for_child(i as u32) == Some("name"))
        .filter_map(move |i| n.child(i))
}
fn one<T>(a: &[T]) -> Option<&T> {
    if let [v] = a {
        Some(v)
    } else {
        None
    }
}
#[derive(Default)]
pub(super) struct Bridge {
    groups: Map<(String, String), Package>,
}
#[derive(Default)]
struct Package {
    defs: Map<String, usize>,
    proposals: Vec<(String, Vec<String>, Edge)>,
}
struct ResultType<'s> {
    params: Vec<&'s str>,
    first: &'s str,
}
fn signature<'s>(n: Node, s: &'s str) -> Option<ResultType<'s>> {
    if of(n, "type_parameters").is_some() {
        return None;
    }
    let r = of(n, "result")?;
    let parts: Vec<_> = kids(r).collect();
    let [fst, err] = parts.as_slice() else {
        return None;
    };
    if r.kind() != "parameter_list"
        || [fst, err]
            .into_iter()
            .any(|v| v.kind() != "parameter_declaration" || names(*v).next().is_some())
        || simple(*err, "type", s) != Some("error")
    {
        return None;
    }
    let first = flat_type(of(*fst, "type")?, s)?;
    let mut params = vec![];
    for p in kids(of(n, "parameters")?) {
        if p.kind() != "parameter_declaration" || names(p).count() > 1 {
            return None;
        }
        params.push(simple(p, "type", s)?);
    }
    Some(ResultType { params, first })
}
#[derive(Default)]
struct Local<'s> {
    binds: Map<&'s str, usize>,
    tuples: Map<&'s str, Vec<Binding<'s>>>,
}
struct Binding<'s> {
    factory: &'s str,
    args: Vec<&'s str>,
    block: (usize, usize),
    end: usize,
}
fn tuple<'s>(n: Node<'_>, s: &'s str) -> Option<(&'s str, Binding<'s>)> {
    let lhs: Vec<_> = kids(of(n, "left")?).collect();
    let [first, err] = lhs.as_slice() else {
        return None;
    };
    if first.kind() != "identifier"
        || err.kind() != "identifier"
        || text(*first, s) == "_"
        || text(*first, s) == text(*err, s)
    {
        return None;
    }
    let vals: Vec<_> = kids(of(n, "right")?).collect();
    let call = one(&vals)?;
    if call.kind() != "call_expression" {
        return None;
    }
    let factory = simple(*call, "function", s)?;
    let mut args = vec![];
    for v in kids(of(*call, "arguments")?) {
        if v.kind() != "composite_literal" || of(v, "body").is_none_or(|b| kids(b).next().is_some())
        {
            return None;
        }
        args.push(simple(v, "type", s)?);
    }
    let block = n.parent()?;
    let block = if block.kind() == "statement_list" {
        block.parent()?
    } else {
        block
    };
    (block.kind() == "block").then(|| {
        (
            text(*first, s),
            Binding {
                factory,
                args,
                block: (block.start_byte(), block.end_byte()),
                end: n.end_byte(),
            },
        )
    })
}
fn locals<'s>(fun: Node, s: &'s str) -> Local<'s> {
    let mut out = Local::default();
    let mut stack = vec![fun];
    while let Some(n) = stack.pop() {
        if n != fun && n.kind() == "func_literal" {
            continue;
        }
        stack.extend(kids(n));
        let fields = match n.kind() {
            "short_var_declaration"
            | "range_clause"
            | "receive_statement"
            | "assignment_statement" => of(n, "left"),
            "type_switch_statement" => of(n, "alias"),
            _ => None,
        };
        let bound = fields.into_iter().flat_map(kids).chain(
            if matches!(
                n.kind(),
                "parameter_declaration"
                    | "variadic_parameter_declaration"
                    | "var_spec"
                    | "const_spec"
                    | "type_spec"
                    | "type_alias"
            ) {
                names(n).collect()
            } else {
                vec![]
            },
        );
        for v in bound.filter(|x| matches!(x.kind(), "identifier" | "type_identifier")) {
            *out.binds.entry(text(v, s)).or_default() += 1;
        }
        if n.kind() == "short_var_declaration" {
            if let Some((v, b)) = tuple(n, s) {
                out.tuples.entry(v).or_default().push(b)
            }
        }
    }
    out
}
impl Bridge {
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node, pkg: &str) {
        let g = self
            .groups
            .entry((
                f.path.rsplit_once('/').map_or("", |x| x.0).into(),
                pkg.into(),
            ))
            .or_default();
        let mut factories = Map::new();
        let mut structs = Set::new();
        let mut methods = Map::new();
        let mut fs = Map::new();
        let mut imports = Set::new();
        let mut unconstrained = true;
        if s.lines()
            .take_while(|l| !l.trim_start().starts_with("package "))
            .any(|l| l.starts_with("//go:build") || l.starts_with("// +build"))
        {
            unconstrained = false
        }
        let mut stack: Vec<_> = kids(root).collect();
        while let Some(n) = stack.pop() {
            match n.kind() {
                "type_declaration" | "var_declaration" | "const_declaration" | "var_spec_list"
                | "import_declaration" | "import_spec_list" => stack.extend(kids(n)),
                "function_declaration" | "var_spec" | "const_spec" | "type_spec" | "type_alias" => {
                    for name in names(n) {
                        *g.defs.entry(text(name, s).into()).or_default() += 1
                    }
                    if n.kind() == "type_spec"
                        && of(n, "type").is_some_and(|t| t.kind() == "struct_type")
                        && of(n, "type_parameters").is_none()
                    {
                        if let Some(key) = simple(n, "name", s) {
                            structs.insert(key);
                        }
                    }
                    if n.kind() == "function_declaration" {
                        if let Some(key) = simple(n, "name", s) {
                            if let Some(t) = signature(n, s) {
                                factories.insert(key, t);
                            }
                            fs.insert(n.id(), (n, locals(n, s)));
                        }
                    }
                }
                "method_declaration" => {
                    if let Some((k, m)) = (|| {
                        Some((
                            flat_type(of(of(n, "receiver")?.named_child(0)?, "type")?, s)?,
                            simple(n, "name", s)?,
                        ))
                    })() {
                        let key = format!("{k}::{m}");
                        *g.defs.entry(key.clone()).or_default() += 1;
                        if of(n, "parameters").is_some_and(|p| kids(p).next().is_none()) {
                            methods.insert(key, n);
                        }
                    }
                }
                "import_spec" => {
                    let alias = of(n, "name").map(|a| text(a, s));
                    if alias == Some(".") {
                        unconstrained = false
                    }
                    if let Some(v) = alias {
                        imports.insert(v);
                    } else {
                        let path = field(n, "path", s).unwrap_or("").trim_matches(['"', '`']);
                        imports.insert(path.rsplit('/').next().unwrap_or(""));
                    }
                }
                _ => {}
            }
        }
        if !unconstrained || factories.is_empty() || methods.is_empty() {
            return;
        }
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
        for (i, off) in crate::lexical::reference_positions(
            s,
            f.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls" && r.reference_name.contains('.')),
        ) {
            let r = &f.references[i];
            let Some(token) = root.descendant_for_byte_range(off, off + 1) else {
                continue;
            };
            let proof = (|| {
                let sel = token.parent()?;
                if token.kind() != "identifier"
                    || sel.kind() != "selector_expression"
                    || of(sel, "operand") != Some(token)
                {
                    return None;
                }
                let call = sel.parent()?;
                if call.kind() != "call_expression"
                    || of(call, "function") != Some(sel)
                    || kids(of(call, "arguments")?).next().is_some()
                {
                    return None;
                }
                let recv = text(token, s);
                let method = simple(sel, "field", s)?;
                if r.reference_name != format!("{recv}.{method}") {
                    return None;
                }
                let mut a = call;
                for _ in 0..128 {
                    if matches!(
                        a.kind(),
                        "function_declaration" | "func_literal" | "method_declaration"
                    ) {
                        break;
                    }
                    a = a.parent()?
                }
                let (fun, scope) = fs.get(&a.id())?;
                let own = one(anchors.get(&(fun.start_byte(), simple(*fun, "name", s)?))?)?;
                if own.id != r.from_node_id {
                    return None;
                }
                let b = one(scope.tuples.get(recv)?)?;
                if scope.binds.get(recv) != Some(&1)
                    || scope.binds.contains_key(b.factory)
                    || imports.contains(b.factory)
                    || call.start_byte() < b.end
                    || call.start_byte() < b.block.0
                    || call.end_byte() > b.block.1
                {
                    return None;
                }
                let t = factories.get(b.factory)?;
                if b.args != t.params
                    || !structs.contains(t.first)
                    || b.args.iter().any(|v| {
                        !structs.contains(v) || scope.binds.contains_key(v) || imports.contains(v)
                    })
                {
                    return None;
                }
                let q = format!("{}::{method}", t.first);
                let m = methods.get(&q)?;
                let target = one(anchors.get(&(m.start_byte(), q.as_str()))?)?;
                let mut required = vec![b.factory.into(), t.first.into(), q.clone()];
                required.extend(b.args.iter().map(|&x| x.to_owned()));
                Some((
                    required,
                    Edge {
                        source: r.from_node_id.clone(),
                        target: target.id.clone(),
                        kind: "calls".into(),
                        provenance: "heuristic".into(),
                        line: Some(r.line),
                        column: Some(r.column),
                        metadata: serde_json::json!({"basis":"go-unpacked-declared-result","slot":0,"runtimeTargetVerified":false}),
                    },
                ))
            })();
            if let Some((req, e)) = proof {
                g.proposals.push((f.path.clone(), req, e));
            }
        }
    }
    pub(super) fn apply(self, covered: &Set<&str>) -> Map<String, Vec<Edge>> {
        let mut out = Map::new();
        for g in self.groups.into_values() {
            for (p, keys, e) in g.proposals {
                if !covered.contains(p.as_str())
                    && g.defs.get("error").is_none()
                    && keys.iter().all(|k| g.defs.get(k) == Some(&1))
                {
                    out.entry(p).or_insert_with(Vec::new).push(e);
                }
            }
        }
        out
    }
}
