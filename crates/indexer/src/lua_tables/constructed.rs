//! A closed module profile for Lua's ordinary table prototype pattern.
//! No external source or global object is substituted for a local receiver.
use super::children;
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

fn txt<'s>(n: Node, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn token(n: Node, k: &str) -> bool {
    (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == k))
}
fn one<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    let mut it = children(n).filter(|n| n.kind() != "empty_statement");
    let child = it.next()?;
    (child.kind() == k && it.next().is_none()).then_some(child)
}
fn named<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    children(n).find(|c| c.kind() == k)
}
fn ident<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    (n.kind() == "identifier"
        && crate::resolution::ident(txt(n, s))
        && !matches!(txt(n, s), "_ENV" | "setmetatable"))
    .then(|| txt(n, s))
}
fn pair<'a>(n: Node<'a>) -> Option<(Node<'a>, Node<'a>)> {
    let lhs = named(n, "variable_list")?;
    let rhs = named(n, "expression_list")?;
    if n.kind() != "assignment_statement"
        || children(lhs).count() != 1
        || children(rhs).count() != 1
    {
        return None;
    }
    Some((lhs.named_child(0)?, rhs.named_child(0)?))
}
fn local<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(&'s str, Node<'a>)> {
    if n.kind() != "variable_declaration" || !token(n, "local") {
        return None;
    }
    let (a, b) = pair(one(n, "assignment_statement")?)?;
    Some((ident(a, s)?, b))
}
fn member<'s>(n: Node, kind: &str, field: &str, s: &'s str) -> Option<(&'s str, &'s str)> {
    if n.kind() != kind || children(n).count() != 2 {
        return None;
    }
    Some((
        ident(n.child_by_field_name("table")?, s)?,
        ident(n.child_by_field_name(field)?, s)?,
    ))
}
fn dot<'s>(n: Node, s: &'s str) -> Option<(&'s str, &'s str)> {
    member(n, "dot_index_expression", "field", s)
}
fn colon<'s>(n: Node, s: &'s str) -> Option<(&'s str, &'s str)> {
    member(n, "method_index_expression", "method", s)
}
fn niladic_call(n: Node<'_>) -> Option<Node<'_>> {
    if n.kind() != "function_call" || children(n.child_by_field_name("arguments")?).count() != 0 {
        return None;
    }
    n.child_by_field_name("name")
}
fn empty_table(n: Node) -> bool {
    n.kind() == "table_constructor" && children(n).count() == 0
}
fn returned(n: Node<'_>) -> Option<Node<'_>> {
    one(one(n, "return_statement")?, "expression_list").and_then(|e| {
        let v = e.named_child(0)?;
        (children(e).count() == 1).then_some(v)
    })
}
fn factory(body: Node, table: &str, s: &str) -> bool {
    (|| {
        let call = returned(body)?;
        if call.kind() != "function_call" {
            return None;
        }
        let name = call.child_by_field_name("name")?;
        if name.kind() != "identifier" || txt(name, s) != "setmetatable" {
            return None;
        }
        let args = children(call.child_by_field_name("arguments")?).collect::<Vec<_>>();
        let [obj, owner] = args.as_slice() else {
            return None;
        };
        (empty_table(*obj) && ident(*owner, s) == Some(table)).then_some(())
    })()
    .is_some()
}
fn value_body(n: Option<Node<'_>>) -> bool {
    n.is_none_or(|b| {
        children(b).count() == 0
            || returned(b)
                .is_some_and(|v| matches!(v.kind(), "number" | "string" | "nil" | "true" | "false"))
    })
}
#[derive(Default)]
struct Table<'s> {
    index: bool,
    constructor: bool,
    methods: BTreeMap<&'s str, usize>,
}
struct Site<'s> {
    caller: (&'s str, usize),
    target: (&'s str, &'s str, usize),
    at: usize,
    name: &'s str,
}
fn local_calls<'s>(
    n: Node,
    name: &'s str,
    s: &'s str,
    tables: &BTreeMap<&'s str, Table<'s>>,
    module_names: &BTreeSet<&'s str>,
) -> Option<Vec<Site<'s>>> {
    let body = n.child_by_field_name("body")?;
    let mut locals = BTreeMap::new();
    let mut sites = Vec::new();
    let mut statements = children(body)
        .filter(|p| p.kind() != "empty_statement")
        .peekable();
    while let Some(p) = statements.next() {
        if let Some((id, expr)) = local(p, s) {
            let (ty, "new") = dot(niladic_call(expr)?, s)? else {
                return None;
            };
            let t = tables.get(ty)?;
            if !t.index
                || !t.constructor
                || module_names.contains(id)
                || locals.insert(id, ty).is_some()
            {
                return None;
            }
            continue;
        }
        let call = if p.kind() == "return_statement" {
            if statements.peek().is_some() {
                return None;
            }
            let expr = one(p, "expression_list")?;
            if children(expr).count() != 1 {
                return None;
            }
            expr.named_child(0)?
        } else {
            p
        };
        let shape = niladic_call(call)?;
        let (recv, m) = colon(shape, s)?;
        let ty = *locals.get(recv)?;
        let at = *tables.get(ty)?.methods.get(m)?;
        sites.push(Site {
            caller: (name, n.start_byte()),
            target: (ty, m, at),
            at: call.start_byte(),
            name: txt(shape, s),
        });
    }
    Some(sites)
}
// Luau's value/type namespaces differ. Only the exact primitive numeric
// annotation (not a structural type, alias, generic or receiver annotation)
// can enter this additional validated profile.
fn luau_header(n: Node, s: &str, numeric: bool) -> bool {
    let v = children(n).collect::<Vec<_>>();
    let Some(name) = n.child_by_field_name("name") else {
        return false;
    };
    let Some(params) = n.child_by_field_name("parameters") else {
        return false;
    };
    let Some(body) = n.child_by_field_name("body") else {
        return false;
    };
    match (numeric, v.as_slice()) {
        (false, [a, b, c]) => [*a, *b, *c] == [name, params, body] && !token(n, ":"),
        (true, [a, b, t, c]) => {
            [*a, *b, *c] == [name, params, body]
                && t.kind() == "builtin_type"
                && txt(*t, s) == "number"
                && token(n, ":")
        }
        _ => false,
    }
}
fn numeric_body(n: Option<Node>) -> bool {
    n.and_then(returned).is_some_and(|v| v.kind() == "number")
}
fn numeric_caller(n: Option<Node>) -> bool {
    n.and_then(|b| children(b).filter(|n| n.kind() != "empty_statement").last())
        .is_some_and(|p| p.kind() == "return_statement")
}
fn scan<'s>(root: Node, s: &'s str, luau: bool) -> Option<Vec<Site<'s>>> {
    if root.kind() != "chunk" || root.has_error() {
        return None;
    }
    let (mut tables, mut names, mut functions) = (
        BTreeMap::<&str, Table>::new(),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    let mut sites = Vec::new();
    let mut statements = children(root)
        .filter(|p| p.kind() != "empty_statement")
        .peekable();
    while let Some(p) = statements.next() {
        if let Some((name, init)) = local(p, s) {
            if !empty_table(init) || !names.insert(name) {
                return None;
            }
            tables.insert(name, Table::default());
        } else if p.kind() == "assignment_statement" {
            let (lhs, rhs) = pair(p)?;
            let (ty, "__index") = dot(lhs, s)? else {
                return None;
            };
            let t = tables.get_mut(ty)?;
            if t.index || ident(rhs, s) != Some(ty) {
                return None;
            }
            t.index = true;
        } else if p.kind() == "function_declaration" {
            let params = p.child_by_field_name("parameters")?;
            if children(params).count() != 0 {
                return None;
            }
            let name = p.child_by_field_name("name")?;
            let body = p.child_by_field_name("body");
            if token(p, "local") {
                if luau && (!luau_header(p, s, true) || !numeric_caller(body)) {
                    return None;
                }
                let name = ident(name, s)?;
                if !names.insert(name) {
                    return None;
                }
                functions.insert(name);
                sites.extend(local_calls(p, name, s, &tables, &names)?);
            } else if let Some((ty, "new")) = dot(name, s) {
                if luau && !luau_header(p, s, false) {
                    return None;
                }
                let t = tables.get_mut(ty)?;
                if !t.index || t.constructor || !factory(body?, ty, s) {
                    return None;
                }
                t.constructor = true;
            } else if let Some((ty, m)) = colon(name, s) {
                if luau && (!luau_header(p, s, true) || !numeric_body(body)) {
                    return None;
                }
                let t = tables.get_mut(ty)?;
                if m.starts_with("__")
                    || m == "new"
                    || !value_body(body)
                    || t.methods.insert(m, p.start_byte()).is_some()
                {
                    return None;
                }
            } else {
                return None;
            }
        } else if p.kind() == "return_statement" {
            // Escaping a prototype or instance (rather than the inert local
            // functions) permits unsurveyed mutation. The whole module abstains.
            let expr = one(p, "expression_list")?;
            if statements.peek().is_some()
                || !children(expr).all(|n| ident(n, s).is_some_and(|id| functions.contains(id)))
            {
                return None;
            }
        } else {
            return None;
        }
    }
    Some(sites)
}
pub(super) fn edges(file: &GraphFile, src: &str, root: Node) -> Vec<Edge> {
    // Lua's prior profile is unchanged. Luau's closed numeric prototype
    // profile is separately checked by the authentic Luau analyzer and VM.
    let luau = file.language == "luau";
    if !matches!(file.language.as_str(), "lua" | "luau") {
        return vec![];
    }
    let Some(sites) = scan(root, src, luau) else {
        return vec![];
    };
    let mut nodes = BTreeMap::<(usize, &str), Vec<&cg_core::Node>>::new();
    for (i, p) in crate::lexical::positioned_offsets(
        src,
        file.nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &file.nodes[i];
        nodes.entry((p, &n.name)).or_default().push(n);
    }
    let mut refs = BTreeMap::<(usize, &str), Vec<&Reference>>::new();
    for (i, p) in crate::lexical::reference_positions(
        src,
        file.references
            .iter()
            .enumerate()
            .filter(|(_, r)| r.reference_kind == "calls"),
    ) {
        let r = &file.references[i];
        refs.entry((p, &r.reference_name)).or_default().push(r);
    }
    sites.into_iter().filter_map(|s| {
        let (caller,at)=s.caller;
        let (ty,m,decl)=s.target;
        let [source]=nodes.get(&(at,caller))?.as_slice()else{return None;};
        let [target]=nodes.get(&(decl,m))?.as_slice()else{return None;};
        let [r]=refs.get(&(s.at,s.name))?.as_slice()else{return None;};
        if source.kind!="function" || target.kind!="method" || target.qualified_name!=format!("{ty}::{m}")
            || r.from_node_id!=source.id || r.source_file_path.as_deref().is_some_and(|p|p!=file.path) {return None;}
        if luau && [source,target].iter().any(|id|file.nodes.iter().filter(|n|n.id==id.id).count()!=1){return None;}
        Some(Edge{
            source:source.id.clone(), target:target.id.clone(),kind:"calls".into(),
            line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),
            metadata:serde_json::json!({"basis":if luau {"luau-local-numeric-prototype"}else{"lua-local-prototype"},"dispatch":"possible-virtual","runtimeVerified":false})
        })
    }).collect()
}
