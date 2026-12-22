// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! Native Solidity declarations, inheritance and executable call sites.
use crate::{buffers::EmitOut, docstring::preceding_docstring, syntax::*, textutil};
use tree_sitter::Node;
fn signature(n: Node, ctx: &Context) -> String {
    let parts = children(n);
    let params = parts
        .iter()
        .filter(|x| x.kind() == "parameter")
        .map(|x| ctx.text(*x))
        .collect::<Vec<_>>()
        .join(", ");
    let mut sig = format!("({params})");
    for kind in ["visibility", "state_mutability", "return_type_definition"] {
        if let Some(arg) = parts.iter().rev().find(|c| c.kind() == kind) {
            sig.push(' ');
            sig.push_str(ctx.text(*arg))
        }
    }
    sig
}
fn visibility(n: Node, ctx: &Context) -> u8 {
    match child_kind(n, "visibility").map(|v| ctx.text(v).trim()) {
        Some("public" | "external") => 1,
        Some("private") => 2,
        Some("internal") => 4,
        _ => 0,
    }
}
fn callee<'a>(n: Node, ctx: &Context<'a>) -> Option<String> {
    let f = match n.kind() {
        "call_expression" => n.child_by_field_name("function"),
        "emit_statement" => n.child_by_field_name("name"),
        "revert_statement" => n.child_by_field_name("error"),
        "modifier_invocation" => n.named_child(0),
        _ => None,
    }?;
    if f.kind() == "member_expression" {
        let p = f.child_by_field_name("property")?;
        if let Some(obj) = f.child_by_field_name("object").filter(|o| {
            o.kind() == "identifier" && !matches!(ctx.text(*o), "this" | "super" | "self")
        }) {
            return Some(format!("{}.{}", ctx.text(obj), ctx.text(p)));
        }
        return Some(ctx.text(p).into());
    }
    (f.kind() == "identifier").then(|| ctx.text(f).to_owned())
}
fn walk(n: Node, ctx: &mut Context, in_container: bool) {
    let ty = n.kind();
    let name = n.child_by_field_name("name").map(|x| ctx.text(x));
    if matches!(
        ty,
        "contract_declaration"
            | "interface_declaration"
            | "library_declaration"
            | "struct_declaration"
            | "enum_declaration"
    ) {
        let Some(name) = name else { return };
        let kind = match ty {
            "interface_declaration" => "interface",
            "struct_declaration" => "struct",
            "enum_declaration" => "enum",
            _ => "class",
        };
        let row = ctx.emit(kind, name, n, Attributes::default());
        for base in children(n)
            .into_iter()
            .filter(|x| x.kind() == "inheritance_specifier")
            .filter_map(|x| x.child_by_field_name("ancestor"))
        {
            let mut last = None;
            bfs(base, |x| {
                if x.kind() == "identifier" {
                    last = Some(ctx.text(x));
                }
                true
            });
            if let Some(target) = last {
                ctx.reference(row, "extends", target, n)
            }
        }
        ctx.stack.push((row, name.into()));
        for c in children(n.child_by_field_name("body").unwrap_or(n)) {
            walk(c, ctx, true)
        }
        ctx.stack.pop();
        return;
    }
    match ty {
        "function_definition"
        | "modifier_definition"
        | "constructor_definition"
        | "fallback_receive_definition" => {
            let name = match ty {
                "constructor_definition" => Some("constructor"),
                "fallback_receive_definition" => {
                    Some(if n.child(0).is_some_and(|x| x.kind() == "receive") {
                        "receive"
                    } else {
                        "fallback"
                    })
                }
                _ => name,
            };
            if let Some(name) = name {
                let doc = preceding_docstring(n, ctx.source);
                let sig = signature(n, ctx);
                let row = ctx.emit(
                    if in_container { "method" } else { "function" },
                    name,
                    n,
                    Attributes {
                        docstring: doc.as_deref(),
                        signature: Some(&sig),
                        visibility: visibility(n, ctx),
                        ..Default::default()
                    },
                );
                ctx.stack.push((row, name.into()));
                for c in children(n) {
                    walk(c, ctx, false)
                }
                ctx.stack.pop();
            }
            return;
        }
        "import_directive" => {
            if let Some(src) = n.child_by_field_name("source") {
                let module = ctx.text(src).trim_matches(['\'', '"']).trim();
                if !module.is_empty() {
                    let sig = textutil::slice_utf16(ctx.text(n).trim(), 100).0;
                    ctx.emit(
                        "import",
                        module,
                        n,
                        Attributes {
                            signature: Some(&sig),
                            ..Default::default()
                        },
                    );
                    ctx.reference(ctx.top(), "imports", module, n);
                }
            }
            return;
        }
        "enum_value" => {
            ctx.emit("enum_member", ctx.text(n), n, Attributes::default());
            return;
        }
        "event_definition" | "error_declaration" => {
            if let Some(name) = name {
                let sig = textutil::slice_utf16(ctx.text(n).trim(), 200).0;
                ctx.emit(
                    "field",
                    name,
                    n,
                    Attributes {
                        signature: Some(&sig),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        "struct_member" | "state_variable_declaration" => {
            if let Some(name) = name {
                let doc = preceding_docstring(n, ctx.source);
                ctx.emit(
                    "field",
                    name,
                    n,
                    Attributes {
                        visibility: visibility(n, ctx),
                        static_: Some(false),
                        docstring: doc.as_deref(),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        "constant_variable_declaration" => {
            if let Some(id) = n.child_by_field_name("name") {
                let doc = preceding_docstring(n, ctx.source);
                ctx.emit(
                    "constant",
                    ctx.text(id),
                    id,
                    Attributes {
                        docstring: doc.as_deref(),
                        exported: Some(false),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        "user_defined_type_definition" => {
            if let Some(name) = name {
                let doc = preceding_docstring(n, ctx.source);
                ctx.emit(
                    "type_alias",
                    name,
                    n,
                    Attributes {
                        docstring: doc.as_deref(),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        _ => {}
    }
    if let Some(target) = callee(n, ctx) {
        ctx.reference(ctx.top(), "calls", &target, n)
    }
    for c in children(n) {
        walk(c, ctx, in_container)
    }
}
pub(crate) fn extract(path: &str, source: &str) -> Result<EmitOut, String> {
    let t = parse_tree(source, "solidity")?;
    let mut ctx = Context::new(path, source);
    walk(t.root_node(), &mut ctx, false);
    Ok(ctx.finish())
}
