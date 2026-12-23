//! Bare, ordinary local Python constructors. This intentionally abstains on
//! more complex binding than it can prove, including *any* other use of the
//! chosen class spelling, reflective namespace mutation and wildcard imports.
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
pub(super) fn walk(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    let mut stack = vec![n];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(kids(n));
        Some(n)
    })
}
fn text<'s>(n: Ast<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
type Symbols<'a> = BTreeMap<(&'a str, &'a str, u32), Option<&'a str>>;
fn symbol<'f>(symbols: &Symbols<'f>, n: Ast<'_>, s: &str, kind: &str) -> Option<&'f str> {
    let name = text(n.child_by_field_name("name")?, s);
    symbols
        .get(&(kind, name, n.start_position().row as u32 + 1))
        .copied()
        .flatten()
}
// A known-incompatible arity is not evidence of instantiation. Limit the
// supported interface to the ordinary implicit or explicit niladic initializer.
fn niladic_class(n: Ast<'_>, s: &str) -> bool {
    let Some(body) = n.child_by_field_name("body") else {
        return false;
    };
    let mut init = false;
    for stmt in kids(body) {
        match stmt.kind() {
            "pass_statement" => (),
            "expression_statement" if kids(stmt).next().is_some_and(|x| x.kind() == "string") => (),
            "function_definition" => {
                let Some(name) = stmt.child_by_field_name("name") else {
                    return false;
                };
                match text(name, s) {
                    "__new__" | "__class__" | "__metaclass__" => return false,
                    "__init__" => {
                        if init || stmt.child(0).is_some_and(|n| n.kind() == "async") {
                            return false;
                        }
                        init = true;
                        let Some(ps) = stmt.child_by_field_name("parameters") else {
                            return false;
                        };
                        let mut params = kids(ps);
                        if !params.next().is_some_and(|n| n.kind() == "identifier")
                            || params.next().is_some()
                        {
                            return false;
                        }
                        if walk(stmt).any(|x| {
                            x.kind() == "yield"
                                || x.kind() == "return_statement"
                                    && kids(x).next().is_some_and(|v| v.kind() != "none")
                        }) {
                            return false;
                        }
                    }
                    _ => (),
                }
            }
            _ => return false,
        }
    }
    true
}
pub(super) fn edges(f: &GraphFile, s: &str) -> Vec<Edge> {
    if !s.contains("class ") || !s.contains('(') {
        return vec![];
    }
    let mut p = Parser::new();
    let Some(t) = cg_kernel::grammar_for("python")
        .and_then(|l| p.set_language(&l).ok())
        .and_then(|_| p.parse(s, None))
        .filter(|t| !t.root_node().has_error())
    else {
        return vec![];
    };
    let r = t.root_node();
    let mut symbols = Symbols::new();
    for n in &f.nodes {
        if matches!(n.kind.as_str(), "function" | "class") {
            symbols
                .entry((&n.kind, &n.name, n.start_line))
                .and_modify(|v| *v = None)
                .or_insert(Some(&n.id));
        }
    }
    let mut classes = BTreeMap::new();
    let mut blocked = BTreeSet::new();
    for n in kids(r).filter(|n| {
        n.kind() == "class_definition"
            && n.child_by_field_name("superclasses").is_none()
            && n.child_by_field_name("type_parameters").is_none()
    }) {
        let Some(name) = n.child_by_field_name("name") else {
            continue;
        };
        let nm = text(name, s);
        if !niladic_class(n, s) {
            continue;
        }
        if let Some(id) = symbol(&symbols, n, s, "class") {
            if classes.insert(nm, (name, id)).is_some() {
                blocked.insert(nm);
            }
        }
    }
    if classes.is_empty() {
        return vec![];
    }
    let mut calls = Vec::new();
    for n in walk(r) {
        if n.kind() == "wildcard_import"
            || n.kind() == "identifier"
                && matches!(
                    text(n, s),
                    "exec"
                        | "eval"
                        | "globals"
                        | "locals"
                        | "vars"
                        | "__dict__"
                        | "setattr"
                        | "delattr"
                )
        {
            return vec![];
        }
        if n.kind() != "identifier" {
            continue;
        }
        let nm = text(n, s);
        let Some(&(name, target)) = classes.get(nm) else {
            continue;
        };
        if n == name {
            continue;
        }
        let Some(c) = n
            .parent()
            .filter(|c| c.kind() == "call" && c.child_by_field_name("function") == Some(n))
        else {
            blocked.insert(nm);
            continue;
        };
        if !c
            .child_by_field_name("arguments")
            .is_some_and(|args| args.kind() == "argument_list" && kids(args).next().is_none())
        {
            continue;
        }
        // Canonical simple call inside one direct top-level function body. A
        // default argument, nested scope or class body has a different owner.
        let mut inner = c;
        let mut ancestor = c.parent();
        while let Some(a) = ancestor {
            if a.kind() == "function_definition" {
                if a.parent() == Some(r)
                    && a.child_by_field_name("body") == Some(inner)
                    && name.start_byte() < a.start_byte()
                {
                    if let Some(caller) = symbol(&symbols, a, s, "function") {
                        calls.push((nm, caller, target, n));
                    }
                }
                break;
            }
            if matches!(
                a.kind(),
                "class_definition"
                    | "lambda"
                    | "list_comprehension"
                    | "set_comprehension"
                    | "dictionary_comprehension"
                    | "generator_expression"
            ) {
                break;
            }
            inner = a;
            ancestor = a.parent();
        }
    }
    let mut edges: Vec<_> = calls.into_iter()
        .filter(|(k, _, _, _)| !blocked.contains(k))
        .map(|(_, caller, target, n)| {
            let b = n.start_byte();
            let col = s[b - n.start_position().column..b].encode_utf16().count() as u32;
            Edge {
                source: caller.into(),
                target: target.into(),
                kind: "instantiates".into(),
                line: Some(n.start_position().row as u32 + 1),
                column: Some(col),
                provenance: "heuristic".into(),
                metadata: serde_json::json!({"basis":"ordinary-local-python-class","runtimeVerified":false}),
            }
        }).collect();
    let members = super::constructor_members::edges(f, r, s, &edges);
    edges.extend(members);
    edges
}
