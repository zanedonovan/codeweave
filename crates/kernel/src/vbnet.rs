// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! VB.NET: proper external-scanner CST for LINQ/XML literals, scopes and bindings.
use crate::{buffers::EmitOut, docstring::preceding_docstring, syntax::*, textutil};
use tree_sitter::Node;
fn bare(s: &str) -> &str {
    s.split('(')
        .next()
        .unwrap_or(s)
        .trim_end_matches('?')
        .rsplit('.')
        .next()
        .unwrap_or("")
        .trim()
}
fn get_name<'a>(n: Node, ctx: &Context<'a>) -> Option<&'a str> {
    n.child_by_field_name("name").map(|x| ctx.text(x))
}
fn callee(n: Node, ctx: &Context) -> Option<String> {
    let f = n
        .child_by_field_name("function")
        .or_else(|| n.child_by_field_name("array"))?;
    match f.kind() {
        "identifier" => Some(ctx.text(f).into()),
        "member_access_expression" => {
            let m = ctx.text(f.child_by_field_name("member")?);
            if let Some(o) = f.child_by_field_name("object").filter(|o| {
                o.kind() == "identifier"
                    && !["me", "mybase", "myclass"]
                        .iter()
                        .any(|w| ctx.text(*o).eq_ignore_ascii_case(w))
            }) {
                Some(format!("{}.{m}", ctx.text(o)))
            } else {
                Some(m.into())
            }
        }
        _ => None,
    }
}
fn walk(n: Node, ctx: &mut Context, container: bool) {
    let kind = n.kind();
    let name = get_name(n, ctx);
    let mods = children(n)
        .into_iter()
        .filter(|x| x.kind() == "member_modifier")
        .map(|x| ctx.text(x))
        .collect::<Vec<_>>();
    let has = |word: &str| mods.iter().any(|x| x.eq_ignore_ascii_case(word));
    let vis = if has("private") {
        2
    } else if has("protected") || has("protected friend") {
        3
    } else if has("friend") {
        4
    } else {
        1
    };
    match kind {
        "class_declaration"
        | "module_declaration"
        | "interface_declaration"
        | "structure_declaration"
        | "enum_declaration" => {
            let Some(name) = name else { return };
            let k = match kind {
                "interface_declaration" => "interface",
                "structure_declaration" => "struct",
                "enum_declaration" => "enum",
                _ => "class",
            };
            let doc = preceding_docstring(n, ctx.source);
            let row = ctx.emit(
                k,
                name,
                n,
                Attributes {
                    visibility: if k == "interface" { 0 } else { vis },
                    docstring: doc.as_deref(),
                    ..Default::default()
                },
            );
            ctx.stack.push((row, name.into()));
            // The upstream struct walker iterates the *children of* its singular body field.
            if k == "struct" {
                if let Some(b) = n.child_by_field_name("body") {
                    for c in children(b) {
                        walk(c, ctx, true)
                    }
                }
            } else {
                for c in children(n) {
                    walk(c, ctx, true)
                }
            }
            ctx.stack.pop();
            return;
        }
        "method_declaration"
        | "external_method_declaration"
        | "interface_method_declaration"
        | "abstract_method_declaration"
        | "constructor_declaration" => {
            let constructor = kind == "constructor_declaration";
            let Some(name) = (if constructor { Some("New") } else { name }) else {
                return;
            };
            let doc = preceding_docstring(n, ctx.source);
            let ret = child_kind(n, "as_clause")
                .and_then(|a| a.child_by_field_name("declared_type"))
                .filter(|t| !matches!(t.kind(), "predefined_type" | "array_type"))
                .map(|x| bare(ctx.text(x)))
                .filter(|t| {
                    !t.is_empty()
                        && t.bytes().enumerate().all(|(i, b)| {
                            b.is_ascii_alphabetic() || b == b'_' || (i > 0 && b.is_ascii_digit())
                        })
                });
            let row = ctx.emit(
                "method",
                name,
                n,
                if constructor {
                    Attributes::default()
                } else {
                    Attributes {
                        docstring: doc.as_deref(),
                        visibility: vis,
                        static_: Some(has("shared")),
                        async_: Some(has("async")),
                        return_type: ret,
                        ..Default::default()
                    }
                },
            );
            ctx.stack.push((row, name.into()));
            for c in children(n) {
                walk(c, ctx, false)
            }
            ctx.stack.pop();
            return;
        }
        "property_declaration"
        | "interface_property_declaration"
        | "abstract_property_declaration" => {
            if let Some(name) = name {
                let ty = children(n).into_iter().find(|c| {
                    !matches!(
                        c.kind(),
                        "modifier"
                            | "modifiers"
                            | "identifier"
                            | "accessor_list"
                            | "accessors"
                            | "equals_value_clause"
                    )
                });
                let sig = ty
                    .map(|t| format!("{} {}", ctx.text(t), name))
                    .unwrap_or_else(|| name.into());
                let doc = preceding_docstring(n, ctx.source);
                ctx.emit(
                    "property",
                    name,
                    n,
                    Attributes {
                        visibility: vis,
                        signature: Some(&sig),
                        static_: Some(has("shared")),
                        docstring: doc.as_deref(),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        "field_declaration" if container => {
            let doc = preceding_docstring(n, ctx.source);
            let ty = children(n)
                .into_iter()
                .find(|x| x.kind() != "variable_declarator");
            for decl in children(n)
                .into_iter()
                .filter(|c| c.kind() == "variable_declarator")
            {
                if let Some(name) = get_name(decl, ctx) {
                    let sig = ty
                        .map(|t| format!("{} {}", ctx.text(t), name))
                        .unwrap_or_else(|| name.into());
                    ctx.emit(
                        "field",
                        name,
                        decl,
                        Attributes {
                            signature: Some(&sig),
                            docstring: doc.as_deref(),
                            static_: Some(has("shared")),
                            visibility: vis,
                            ..Default::default()
                        },
                    );
                }
            }
            return;
        }
        "enum_member_declaration"
        | "event_declaration"
        | "custom_event_declaration"
        | "delegate_declaration" => {
            if let Some(name) = name {
                ctx.emit(
                    match kind {
                        "enum_member_declaration" => "enum_member",
                        "delegate_declaration" => "type_alias",
                        _ => "field",
                    },
                    name,
                    n,
                    Attributes::default(),
                );
            }
            return;
        }
        "imports_statement" => {
            if let Some(target) = children(n).into_iter().rev().find(|c| {
                matches!(
                    c.kind(),
                    "qualified_name" | "simple_name" | "global_qualified_name" | "identifier"
                )
            }) {
                let name = ctx.text(target);
                let sig = textutil::slice_utf16(ctx.text(n).trim(), 100).0;
                ctx.emit(
                    "import",
                    name,
                    n,
                    Attributes {
                        signature: Some(&sig),
                        ..Default::default()
                    },
                );
                ctx.reference(ctx.top(), "imports", name, n);
            }
            return;
        }
        "inherits_statement" | "implements_statement" => {
            for target in children(n).into_iter().filter(|c| {
                matches!(
                    c.kind(),
                    "qualified_name" | "simple_name" | "generic_name" | "global_qualified_name"
                )
            }) {
                let name = bare(ctx.text(target));
                if !name.is_empty() {
                    ctx.reference(
                        ctx.top(),
                        if kind == "inherits_statement" {
                            "extends"
                        } else {
                            "implements"
                        },
                        name,
                        target,
                    );
                }
            }
            return;
        }
        "array_access_expression" | "invocation_expression" | "generic_invocation_expression" => {
            if let Some(name) = callee(n, ctx) {
                ctx.reference(ctx.top(), "calls", &name, n)
            }
        }
        "object_creation_expression" | "array_creation_expression" => {
            if let Some(t) = n.child_by_field_name("type").filter(|t| {
                kind == "object_creation_expression"
                    || (!matches!(t.kind(), "predefined_type" | "array_type")
                        && child_kind(n, "array_initializer").is_none())
            }) {
                let name = bare(ctx.text(t));
                if !name.is_empty() {
                    ctx.reference(ctx.top(), "instantiates", name, n);
                }
            }
        }
        _ => {}
    }
    for c in children(n) {
        walk(c, ctx, container)
    }
}
pub(crate) fn extract(path: &str, source: &str) -> Result<EmitOut, String> {
    let t = parse_tree(source, "vbnet")?;
    let mut ctx = Context::new(path, source);
    if let Some((n, name)) = child_kind(t.root_node(), "namespace_declaration")
        .and_then(|n| get_name(n, &ctx).map(|name| (n, name)))
    {
        let row = ctx.emit("namespace", name, n, Attributes::default());
        ctx.stack.push((row, name.into()));
    }
    walk(t.root_node(), &mut ctx, false);
    Ok(ctx.finish())
}
