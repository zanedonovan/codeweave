//! Bounded syntax certificates, not TypeScript or Zustand execution.
use super::super::{callable, kids, point, txt};
use cg_core::{GraphFile, Node as Symbol};
use std::collections::BTreeSet;
use tree_sitter::Node;
pub(super) fn walk(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(kids(n));
        Some(n)
    })
}
pub(super) fn id<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let t = txt(n, s);
    (matches!(
        n.kind(),
        "identifier"
            | "property_identifier"
            | "shorthand_property_identifier_pattern"
            | "shorthand_property_identifier"
    ) && crate::resolution::ident(t))
    .then_some(t)
}
pub(super) fn token(n: Node, k: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|x| x.kind() == k)
}
pub(super) fn field<'s>(n: Node, k: &str, s: &'s str) -> Option<&'s str> {
    id(n.child_by_field_name(k)?, s)
}
pub(super) fn ordinary_call(n: Node) -> Option<usize> {
    if n.kind() != "call_expression"
        || n.child_by_field_name("type_arguments").is_some()
        || token(n, "optional_chain")
        || token(n, "?.")
    {
        return None;
    }
    let a: Vec<_> = kids(n.child_by_field_name("arguments")?).collect();
    (a.len() <= 16
        && !a
            .iter()
            .any(|x| matches!(x.kind(), "spread_element" | "optional_chain")))
    .then_some(a.len())
}
pub(super) fn member<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(Node<'t>, &'s str)> {
    if n.kind() != "member_expression" || token(n, "optional_chain") || token(n, "?.") {
        return None;
    }
    let k = n.child_by_field_name("property")?;
    (k.kind() == "property_identifier").then_some((n.child_by_field_name("object")?, id(k, s)?))
}
pub(super) fn local_get<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    if ordinary_call(n) != Some(0) {
        return None;
    }
    let f = n.child_by_field_name("function")?;
    (f.kind() == "identifier").then_some(id(f, s)?)
}
pub(super) fn store_get<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    if ordinary_call(n) != Some(0) {
        return None;
    }
    let (o, "getState") = member(n.child_by_field_name("function")?, s)? else {
        return None;
    };
    (o.kind() == "identifier").then_some(id(o, s)?)
}
pub(super) fn params<'s>(n: Node, s: &'s str) -> Option<Vec<&'s str>> {
    let p = n
        .child_by_field_name("parameters")
        .or_else(|| n.child_by_field_name("parameter"))?;
    let pars: Vec<_> = if p.kind() == "formal_parameters" {
        kids(p).collect()
    } else {
        vec![p]
    };
    if pars.len() > 16 {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut out = vec![];
    for v in pars {
        let p = if v.kind() == "required_parameter" {
            if v.child_by_field_name("value").is_some() {
                return None;
            }
            v.child_by_field_name("pattern")?
        } else {
            v
        };
        let n = (p.kind() == "identifier").then(|| id(p, s)).flatten()?;
        if !names.insert(n) {
            return None;
        }
        out.push(n);
    }
    Some(out)
}
pub(super) fn function<'t>(n: Node<'t>) -> Option<Node<'t>> {
    if n.kind() == "method_definition" {
        if token(n, "get") || token(n, "set") || token(n, "*") {
            return None;
        }
        Some(n)
    } else {
        let v = n.child_by_field_name("value")?;
        matches!(v.kind(), "arrow_function" | "function_expression").then_some(v)
    }
}
pub(super) fn unwrap_parens(mut n: Node<'_>) -> Option<Node<'_>> {
    while n.kind() == "parenthesized_expression" {
        let mut k = kids(n);
        n = k.next()?;
        if k.next().is_some() {
            return None;
        }
    }
    Some(n)
}
fn plain_value(n: Node) -> bool {
    matches!(
        n.kind(),
        "number" | "string" | "true" | "false" | "null" | "identifier" | "undefined"
    )
}
/// A simple inline literal or one top-level return, optionally preceded by
/// immutable literal values. Do not execute initializer statements.
pub(super) fn object<'t>(f: Node<'t>) -> Option<Node<'t>> {
    let b = f.child_by_field_name("body")?;
    let body = if b.kind() == "statement_block" {
        let mut it = kids(b).peekable();
        let mut found = None;
        while let Some(n) = it.next() {
            if n.kind() == "return_statement" {
                if it.peek().is_some() {
                    return None;
                }
                let mut c = kids(n);
                found = c.next();
                if c.next().is_some() {
                    return None;
                }
                break;
            }
            if n.kind() != "lexical_declaration"
                || !token(n, "const")
                || !kids(n).all(|d| {
                    d.kind() == "variable_declarator"
                        && d.child_by_field_name("name")
                            .is_some_and(|x| x.kind() == "identifier")
                        && d.child_by_field_name("value").is_some_and(plain_value)
                })
            {
                return None;
            }
        }
        found?
    } else {
        b
    };
    let o = unwrap_parens(body)?;
    (o.kind() == "object").then_some(o)
}
pub(super) fn primitive_value(n: Node) -> bool {
    plain_value(n)
}
pub(super) fn anchor<'a>(f: &'a GraphFile, n: Node, name: &str, s: &str) -> Option<&'a Symbol> {
    let (l, c) = point(n, s, false);
    let (el, ec) = point(n, s, true);
    let mut rows = f.nodes.iter().filter(|r| {
        r.kind == "function"
            && r.name == name
            && r.file_path == f.path
            && r.language == f.language
            && (r.start_line, r.start_column) == (l, c)
            && (r.end_line, r.end_column) == (el, ec)
    });
    let x = rows.next()?;
    (rows.next().is_none() && f.nodes.iter().filter(|r| r.id == x.id).count() == 1).then_some(x)
}
pub(super) fn const_decl(n: Node) -> bool {
    n.parent()
        .is_some_and(|p| p.kind() == "lexical_declaration" && token(p, "const"))
}
pub(super) fn ancestor_callable(n: Node<'_>) -> Option<Node<'_>> {
    let mut p = n.parent();
    while let Some(x) = p {
        if callable(x) {
            return Some(x);
        }
        p = x.parent();
    }
    None
}
pub(super) fn in_import(n: Node) -> bool {
    let mut p = Some(n);
    while let Some(x) = p {
        if x.kind() == "import_statement" {
            return true;
        }
        if matches!(x.kind(), "statement_block" | "program") {
            return false;
        }
        p = x.parent();
    }
    false
}
/// Count actual declaration patterns, not uses. A nested competing binding is
/// intentionally a veto in this first closed profile.
pub(super) fn shadows(n: Node, name: &str, s: &str, except: Option<Node>) -> bool {
    walk(n).any(|x| {
        if Some(x) == except {
            return false;
        }
        let pattern = match x.kind() {
            "variable_declarator"
            | "function_declaration"
            | "function_expression"
            | "class_declaration" => x.child_by_field_name("name"),
            "required_parameter" | "optional_parameter" => x.child_by_field_name("pattern"),
            "catch_clause" => x.child_by_field_name("parameter"),
            "for_in_statement" => x.child_by_field_name("left"),
            _ => None,
        };
        if let Some(p) = pattern {
            if except
                .is_some_and(|a| p.start_byte() <= a.start_byte() && p.end_byte() >= a.end_byte())
            {
                return false;
            }
            if walk(p).any(|i| {
                matches!(
                    i.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                ) && txt(i, s) == name
            }) {
                return true;
            }
        }
        matches!(
            x.kind(),
            "identifier" | "shorthand_property_identifier_pattern"
        ) && txt(x, s) == name
            && x.parent().is_some_and(|p| {
                matches!(p.kind(), "formal_parameters" | "rest_pattern")
                    || p.kind() == "arrow_function" && p.child_by_field_name("parameter") == Some(x)
            })
    })
}
/// Only an ordinary direct, immutable local binding is evidence that all
/// getter name uses in this action refer to a different lexical owner.
pub(super) fn direct_local_shadow(f: Node, name: &str, s: &str) -> bool {
    let Some(body) = f
        .child_by_field_name("body")
        .filter(|b| b.kind() == "statement_block")
    else {
        return false;
    };
    let mut bindings = kids(body)
        .filter(|d| d.kind() == "lexical_declaration" && token(*d, "const"))
        .flat_map(kids)
        .filter(|d| d.kind() == "variable_declarator" && field(*d, "name", s) == Some(name));
    bindings.next().is_some() && bindings.next().is_none()
}
/// Match exact natural raw reference. Unknown/duplicate references cannot
/// manufacture a source site from graph names.
pub(super) fn raw(
    f: &GraphFile,
    n: Node,
    name: &str,
    s: &str,
    caller: Option<&str>,
) -> Option<usize> {
    let (l, c) = point(n, s, false);
    let mut rows = f.references.iter().enumerate().filter(|(_, r)| {
        r.reference_kind == "calls"
            && r.reference_name == name
            && r.source_file_path.as_ref().is_none_or(|p| p == &f.path)
            && (r.line, r.column) == (l, c)
            && caller.is_none_or(|id| r.from_node_id == id)
    });
    let (i, _) = rows.next()?;
    rows.next().is_none().then_some(i)
}
pub(super) fn opaque(root: Node, s: &str) -> bool {
    s.contains("\\u")
        || walk(root).any(|n| {
            n.kind() == "with_statement"
                || (n.kind() == "identifier" && matches!(txt(n, s), "eval" | "Function"))
        })
}
