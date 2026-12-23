//! Straight-line same-module value and borrow receivers. No Cargo layout guess is
//! needed to identify an inherent method declared in this literal module.
use crate::member_evidence::{by, kids, text, Anchors};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
fn sole(n: Node<'_>) -> Option<Node<'_>> {
    let mut ks = kids(n);
    let x = ks.next()?;
    ks.next().is_none().then_some(x)
}
fn clean_fn(n: Node) -> bool {
    kids(n).all(|c| {
        matches!(
            c.kind(),
            "visibility_modifier" | "identifier" | "parameters" | "primitive_type" | "block"
        )
    })
}
fn id<'s>(n: Node, k: &str, t: &str, s: &'s str) -> Option<&'s str> {
    let x = text(by(n, k, t)?, s);
    crate::resolution::ident(x).then_some(x)
}
// A supported struct expression names each known i32 field exactly once. Bare
// shorthand, an update base or unchecked conversions cannot prove construction.
fn constructed(n: Node, s: &str, fields: &BTreeSet<&str>) -> bool {
    let Some(body) = n.child_by_field_name("body") else {
        return false;
    };
    let mut seen = BTreeSet::new();
    for f in kids(body) {
        let Some(k) = id(f, "field", "field_identifier", s) else {
            return false;
        };
        if f.kind() != "field_initializer"
            || !seen.insert(k)
            || !fields.contains(k)
            || kids(f).count() != 2
            || by(f, "value", "integer_literal").is_none_or(|v| text(v, s).parse::<i32>().is_err())
        {
            return false;
        }
    }
    &seen == fields
}
pub(super) fn edges(f: &GraphFile, s: &str, root: Node) -> Vec<Edge> {
    if !s.contains("impl ")
        || !s.contains('.')
        || kids(root).any(|n| !matches!(n.kind(), "function_item" | "impl_item" | "struct_item"))
    {
        return vec![];
    }
    let index = Anchors::new(f, s);
    let mut types = BTreeMap::new();
    let mut methods = BTreeMap::new();
    for n in kids(root) {
        if n.kind() == "struct_item" {
            let Some(owner) = id(n, "name", "type_identifier", s) else {
                continue;
            };
            let fields = (|| {
                if n.child_by_field_name("type_parameters").is_some() {
                    return None;
                }
                index.symbol(n, "struct", owner)?;
                let bd = by(n, "body", "field_declaration_list")?;
                let mut fs = BTreeSet::new();
                for q in kids(bd) {
                    if q.kind() != "field_declaration"
                        || !fs.insert(id(q, "name", "field_identifier", s)?)
                        || by(q, "type", "primitive_type").is_none_or(|t| text(t, s) != "i32")
                    {
                        return None;
                    };
                }
                Some(fs)
            })();
            types
                .entry(owner)
                .and_modify(|v| *v = None)
                .or_insert(fields);
        } else if n.kind() == "impl_item" {
            let Some(owner) = id(n, "type", "type_identifier", s) else {
                return vec![];
            };
            if n.child_by_field_name("trait").is_some()
                || n.child_by_field_name("type_parameters").is_some()
                || kids(n).any(|x| !matches!(x.kind(), "type_identifier" | "declaration_list"))
            {
                return vec![];
            }
            let Some(b) = n.child_by_field_name("body") else {
                return vec![];
            };
            for m in kids(b) {
                if m.kind() != "function_item" {
                    return vec![];
                }
                let Some(k) = id(m, "name", "identifier", s) else {
                    continue;
                };
                let candidate = (|| {
                    if !clean_fn(m) {
                        return None;
                    }
                    let p = sole(m.child_by_field_name("parameters")?)?;
                    if p.kind() != "self_parameter"
                        || text(p, s).split_whitespace().collect::<String>() != "&self"
                    {
                        return None;
                    }
                    index.symbol(m, "method", k)
                })();
                methods
                    .entry((owner, k))
                    .and_modify(|v| *v = None)
                    .or_insert(candidate);
            }
        }
    }
    kids(root)
        .filter(|n| n.kind() == "function_item" && clean_fn(*n))
        .filter_map(|fun| {
            let caller = index.symbol(fun, "function", id(fun, "name", "identifier", s)?)?;
            let params = fun.child_by_field_name("parameters")?;
            let body: Vec<_> = kids(fun.child_by_field_name("body")?).collect();
            let (var, owner, call) = match body.as_slice() {
                [decl, c]
                    if decl.kind() == "let_declaration"
                        && kids(params).next().is_none()
                        && kids(*decl).count() == 2 =>
                {
                    let x = by(*decl, "value", "struct_expression")?;
                    let own = id(x, "name", "type_identifier", s)?;
                    if !constructed(x, s, types.get(own)?.as_ref()?) {
                        return None;
                    }
                    (id(*decl, "pattern", "identifier", s)?, own, *c)
                }
                [c] => {
                    let p = sole(params)?;
                    let t = by(p, "type", "reference_type")?;
                    let name = id(t, "type", "type_identifier", s)?;
                    if kids(t).count() != 1 || !types.get(name).is_some_and(Option::is_some) {
                        return None;
                    }
                    (id(p, "pattern", "identifier", s)?, name, *c)
                }
                _ => return None,
            };
            if call.kind() != "call_expression"
                || kids(call.child_by_field_name("arguments")?)
                    .next()
                    .is_some()
            {
                return None;
            }
            let fld = by(call, "function", "field_expression")?;
            if id(fld, "value", "identifier", s)? != var {
                return None;
            }
            let m = id(fld, "field", "field_identifier", s)?;
            index.call(
                call.start_byte(),
                &format!("{var}.{m}"),
                caller,
                methods.get(&(owner, m)).copied().flatten()?,
                "rust-local-inherent-receiver",
                false,
            )
        })
        .collect()
}
