//! Python has no compiler-enforced nominal dispatch. Keep only a potential declaration
//! edge for a directly constructed local with ordinary methods and no observable patch.
use crate::member_evidence::{by, kids, text, Anchors};
use cg_core::{Edge, GraphFile};
use std::collections::BTreeMap;
use tree_sitter::Node;
fn one(n: Node<'_>) -> Option<Node<'_>> {
    let mut items = kids(n);
    let first = items.next()?;
    items.next().is_none().then_some(first)
}
pub(super) fn edges(f: &GraphFile, root: Node, s: &str, constructors: &[Edge]) -> Vec<Edge> {
    if constructors.is_empty() {
        return vec![];
    }
    // A top-level decorator/assignment/import can replace a class, and writes via an
    // alias can mutate the method slot even without mentioning the class spelling.
    if kids(root).any(|n| !matches!(n.kind(), "class_definition" | "function_definition"))
        || super::constructor::walk(root).any(|n| {
            matches!(
                n.kind(),
                "assignment" | "augmented_assignment" | "delete_statement"
            ) && n
                .child_by_field_name("left")
                .or_else(|| kids(n).next())
                .is_some_and(|p| super::constructor::walk(p).any(|x| x.kind() == "attribute"))
        })
    {
        return vec![];
    }
    let index = Anchors::new(f, s);
    let made: BTreeMap<_, _> = constructors
        .iter()
        .map(|e| ((&*e.source, e.line, e.column), &*e.target))
        .collect();
    let mut methods = BTreeMap::new();
    for c in kids(root).filter(|n| n.kind() == "class_definition") {
        let Some(cn) =
            by(c, "name", "identifier").and_then(|n| index.symbol(c, "class", text(n, s)))
        else {
            continue;
        };
        let Some(b) = c.child_by_field_name("body") else {
            continue;
        };
        if kids(b).any(|m| {
            m.kind() != "function_definition"
                || by(m, "name", "identifier").is_none_or(|n| text(n, s).starts_with("__"))
        }) {
            continue;
        }
        for m in kids(b) {
            let Some(mn) = by(m, "name", "identifier") else {
                continue;
            };
            let name = text(mn, s);
            let candidate = m
                .child_by_field_name("parameters")
                .and_then(one)
                .filter(|x| x.kind() == "identifier")
                .and_then(|_| index.symbol(m, "method", name));
            methods
                .entry((&*cn.id, name))
                .and_modify(|v| *v = None)
                .or_insert(candidate);
        }
    }
    kids(root)
        .filter(|n| n.kind() == "function_definition")
        .filter_map(|fun| {
            let caller = index.symbol(fun, "function", text(by(fun, "name", "identifier")?, s))?;
            if kids(fun.child_by_field_name("parameters")?)
                .next()
                .is_some()
            {
                return None;
            }
            let body: Vec<_> = kids(fun.child_by_field_name("body")?).collect();
            let [stmt, ret] = body.as_slice() else {
                return None;
            };
            let assign = one(*stmt)?;
            if stmt.kind() != "expression_statement"
                || assign.kind() != "assignment"
                || ret.kind() != "return_statement"
            {
                return None;
            }
            let local = text(by(assign, "left", "identifier")?, s);
            let make = by(assign, "right", "call")?;
            let p = make.start_position();
            let b = make.start_byte();
            let col = s[b - p.column..b].encode_utf16().count() as u32;
            let class = *made.get(&(&*caller.id, Some(p.row as u32 + 1), Some(col)))?;
            let call = one(*ret)?;
            if call.kind() != "call"
                || kids(call.child_by_field_name("arguments")?)
                    .next()
                    .is_some()
            {
                return None;
            }
            let sel = by(call, "function", "attribute")?;
            if text(by(sel, "object", "identifier")?, s) != local {
                return None;
            }
            let member = text(by(sel, "attribute", "identifier")?, s);
            index.call(
                call.start_byte(),
                &format!("{local}.{member}"),
                caller,
                methods.get(&(class, member)).copied().flatten()?,
                "python-constructed-local-member",
                true,
            )
        })
        .collect()
}
