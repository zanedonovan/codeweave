//! Generated RTK React hooks are tied to the exact API value and builder method.
//! A same-named endpoint from a second API in the file is not interchangeable.
use super::*;
// Render possible hook spellings forward. A query named lazyGetUser and
// the lazy hook for getUser legitimately collide; never strip "Lazy" to guess.
type Endpoints = BTreeMap<String, Vec<(String, String)>>;
fn returned_endpoints(api: Node<'_>, src: &str, f: &GraphFile) -> Option<Endpoints> {
    let args = api.child_by_field_name("arguments")?;
    let opt = kids(args).next()?;
    let field_node = object_member(opt, "endpoints", src)?;
    let fun = if field_node.kind() == "method_definition" {
        field_node
    } else {
        field_node.child_by_field_name("value")?
    };
    let params = fun
        .child_by_field_name("parameters")
        .or_else(|| fun.child_by_field_name("parameter"))?;
    let param = if params.kind() == "identifier" {
        params
    } else {
        kids(params).next()?
    };
    let builder = ident(param, src).or_else(|| ident(param.named_child(0)?, src))?;
    let object = ret_object(fun)?;
    let mut keys = BTreeSet::new();
    if kids(object).any(|x| prop(x, src).is_none_or(|key| !keys.insert(key))) {
        return None;
    }
    let mut out = Endpoints::new();
    for pair in kids(object) {
        let Some(key) = prop(pair, src) else { continue };
        let Some(call) = pair
            .child_by_field_name("value")
            .filter(|n| n.kind() == "call_expression")
        else {
            continue;
        };
        let Some(method) = call.child_by_field_name("function").filter(|n| {
            n.kind() == "member_expression" && field(*n, "object", src) == Some(builder)
        }) else {
            continue;
        };
        let Some(kind) = field(method, "property", src)
            .filter(|k| matches!(*k, "query" | "mutation" | "infiniteQuery"))
        else {
            continue;
        };
        if let Some(n) = unique_symbol(f, key, pair, src) {
            let mut chars = key.chars();
            let Some(first) = chars.next() else { continue };
            let cap = format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
            let suffix = match kind {
                "query" => "Query",
                "mutation" => "Mutation",
                _ => "InfiniteQuery",
            };
            let mut insert = |hook| {
                out.entry(hook)
                    .or_default()
                    .push((key.into(), n.id.clone()))
            };
            insert(format!("use{cap}{suffix}"));
            if kind == "query" {
                insert(format!("useLazy{cap}Query"))
            }
        }
    }
    Some(out)
}
pub(super) fn edges(f: &GraphFile, src: &str, m: &Module, root: Node<'_>) -> Vec<Edge> {
    let mut apis = BTreeMap::<&str, Vec<(usize, Endpoints)>>::new();
    let mut hooks = vec![];
    for d in consts(root) {
        let (Some(name), Some(v)) = (
            d.child_by_field_name("name"),
            d.child_by_field_name("value"),
        ) else {
            continue;
        };
        if let Some(id) = ident(name, src) {
            let Some(factory) = v.child_by_field_name("function").map(|n| txt(n, src)) else {
                continue;
            };
            if origin(m, factory, "@reduxjs/toolkit/query/react", "createApi") {
                if let Some(e) = returned_endpoints(v, src, f) {
                    apis.entry(id).or_default().push((d.end_byte(), e));
                }
            }
        } else if name.kind() == "object_pattern" {
            if let Some(inst) = ident(v, src) {
                for h in kids(name) {
                    if let Some(hook) = ident(h, src) {
                        hooks.push((inst, hook, h, d.start_byte()))
                    }
                }
            }
        }
    }
    let mut out = vec![];
    for (api, hook, h, destructure_at) in hooks {
        let Some([(declared, ends)]) = apis.get(api).map(Vec::as_slice) else {
            continue;
        };
        if *declared > destructure_at {
            continue;
        }
        let Some([(key, dst)]) = ends.get(hook).map(Vec::as_slice) else {
            continue;
        };
        let Some(binding) = unique_symbol(f, hook, h, src)
            .filter(|n| n.signature.as_deref() == Some("= RTK Query generated hook"))
        else {
            continue;
        };
        out.push(edge(
            &binding.id,
            dst,
            "rtk-query",
            &key,
            &f.path,
            binding.start_line,
        ));
    }
    out
}
