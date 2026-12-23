//! Navigation within one simple translation unit, not linkage or ODR validation.
//! Never select a candidate from another source file on a matching class name.
use super::scan::{field, kids, text};
use crate::member_evidence::Anchors;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
fn shape(n: Node, kinds: &[&str]) -> bool {
    kids(n).map(|k| k.kind()).eq(kinds.iter().copied())
}
struct Member<'g> {
    node: &'g cg_core::Node,
    is_static: bool,
}
struct Type<'g> {
    members: BTreeMap<String, Member<'g>>,
}
fn niladic<'s>(n: Node, s: &'s str, id: &str) -> Option<&'s str> {
    let d = field(n, "declarator")?;
    if d.kind() != "function_declarator"
        || !shape(d, &[id, "parameter_list"])
        || kids(field(d, "parameters")?).next().is_some()
    {
        return None;
    }
    Some(text(field(d, "declarator")?, s))
}
fn class<'g>(n: Node, s: &str, a: &Anchors<'g>) -> Option<Type<'g>> {
    if !shape(n, &["type_identifier", "field_declaration_list"]) {
        return None;
    }
    let mut public = n.kind() == "struct_specifier";
    let mut members = BTreeMap::new();
    let mut names = BTreeSet::new();
    for x in kids(field(n, "body")?) {
        if x.kind() == "access_specifier" {
            public = text(x, s) == "public";
            continue;
        }
        if x.kind() != "function_definition" {
            return None;
        }
        let stat = shape(
            x,
            &[
                "storage_class_specifier",
                "primitive_type",
                "function_declarator",
                "compound_statement",
            ],
        ) && text(x.named_child(0)?, s) == "static";
        if (!stat
            && !shape(
                x,
                &[
                    "primitive_type",
                    "function_declarator",
                    "compound_statement",
                ],
            ))
            || text(field(x, "type")?, s) != "void"
        {
            return None;
        }
        let k = niladic(x, s, "field_identifier")?;
        if !names.insert(k) {
            return None;
        }
        if public {
            members.insert(
                k.to_owned(),
                Member {
                    node: a.symbol(x, "method", k)?,
                    is_static: stat,
                },
            );
        }
    }
    Some(Type { members })
}
fn call(d: Node, s: &str, a: &Anchors, types: &BTreeMap<&str, Option<Type>>) -> Option<Edge> {
    if !shape(
        d,
        &[
            "primitive_type",
            "function_declarator",
            "compound_statement",
        ],
    ) || text(field(d, "type")?, s) != "void"
    {
        return None;
    }
    let caller = a.symbol(d, "function", niladic(d, s, "identifier")?)?;
    let body = field(d, "body")?;
    let stmts: Vec<_> = kids(body).collect();
    let (assignment, stmt) = match stmts.as_slice() {
        [a, b] if a.kind() == "declaration" => (Some(*a), *b),
        [b] => (None, *b),
        _ => return None,
    };
    if stmt.kind() != "expression_statement" || !shape(stmt, &["call_expression"]) {
        return None;
    }
    let n = stmt.named_child(0)?;
    if kids(field(n, "arguments")?).next().is_some() {
        return None;
    }
    let f = field(n, "function")?;
    let (ty, method, refname, stat) = if let Some(var) = assignment {
        if !shape(var, &["type_identifier", "identifier"])
            || f.kind() != "field_expression"
            || text(field(f, "operator")?, s) != "."
        {
            return None;
        }
        let recv = field(f, "argument")?;
        let member = field(f, "field")?;
        if recv.kind() != "identifier"
            || member.kind() != "field_identifier"
            || text(recv, s) != text(field(var, "declarator")?, s)
        {
            return None;
        }
        (
            text(field(var, "type")?, s),
            text(member, s),
            format!("{}.{}", text(recv, s), text(member, s)),
            false,
        )
    } else {
        if f.kind() != "qualified_identifier" || !shape(f, &["namespace_identifier", "identifier"])
        {
            return None;
        }
        let t = text(field(f, "scope")?, s);
        let m = text(field(f, "name")?, s);
        (t, m, format!("{t}::{m}"), true)
    };
    let def = types.get(ty)?.as_ref()?.members.get(method)?;
    if def.is_static != stat {
        return None;
    }
    let mut e = a.call(
        n.start_byte(),
        &refname,
        caller,
        def.node,
        "cpp-translation-unit-member",
        false,
    )?;
    e.metadata["scope"] = "translation-unit".into();
    Some(e)
}
pub(super) fn collect(g: &GraphFile, s: &str, root: Node) -> Vec<Edge> {
    // Includes/macros/line splices/alternate preprocessor tokens can change this unit.
    if s.contains(['#', '\\'])
        || s.contains("%:")
        || s.contains("??")
        || kids(root).any(|n| {
            !matches!(
                n.kind(),
                "class_specifier" | "struct_specifier" | "function_definition"
            )
        })
    {
        return vec![];
    }
    let a = Anchors::new(g, s);
    let mut types = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut out = vec![];
    // Duplicate/conflicting local type declarations abstain even if the second occurs later.
    for n in kids(root).filter(|n| n.kind() != "function_definition") {
        if field(n, "name").is_none_or(|v| !names.insert(text(v, s))) {
            return vec![];
        }
    }
    // A non-type declaration can hide an unqualified C++ type of the same name.
    // Unknown top-level declarators use the same fail-closed treatment.
    if kids(root)
        .filter(|n| n.kind() == "function_definition")
        .any(|n| {
            field(n, "declarator")
                .and_then(|d| field(d, "declarator"))
                .is_none_or(|id| id.kind() != "identifier" || names.contains(text(id, s)))
        })
    {
        return vec![];
    }
    for n in kids(root) {
        if n.kind() == "function_definition" {
            out.extend(call(n, s, &a, &types));
        } else if let Some(k) = field(n, "name") {
            types.insert(text(k, s), class(n, s, &a));
        }
    }
    out
}
