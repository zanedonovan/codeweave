// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! Objective-C syntax: shared interface/implementation identities and full selectors.
use crate::{buffers::EmitOut, docstring::preceding_docstring, syntax::*, textutil};
use std::collections::HashMap;
use tree_sitter::Node;
const QUALIFIERS: &[&str] = &[
    "nonnull",
    "nullable",
    "null_unspecified",
    "null_resettable",
    "_Nonnull",
    "_Nullable",
    "_Null_unspecified",
    "__nonnull",
    "__nullable",
    "const",
    "volatile",
    "strong",
    "weak",
    "copy",
    "assign",
    "retain",
    "oneway",
    "__strong",
    "__weak",
    "__unsafe_unretained",
    "__autoreleasing",
    "__kindof",
];
fn selector(n: Node, ctx: &Context, msg: bool) -> Option<String> {
    let mut keys = vec![];
    let mut colon = false;
    for i in 0..n.child_count() {
        let Some(c) = n.child(i) else { continue };
        if (msg && n.field_name_for_child(i as u32) == Some("method"))
            || (!msg && c.kind() == "identifier")
        {
            keys.push(ctx.text(c));
        }
        colon |= if msg {
            c.kind() == ":"
        } else {
            c.kind() == "method_parameter"
        };
    }
    let first = keys.first()?;
    Some(if colon {
        format!("{}:", keys.join(":"))
    } else {
        first.to_string()
    })
}
fn c_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_alphabetic() || b == b'_' || (i > 0 && b.is_ascii_digit()))
}
fn get_return<'a>(n: Node, ctx: &Context<'a>) -> Option<&'a str> {
    let t = child_kind(n, "method_type")?;
    fn find<'t>(n: Node<'t>, ctx: &Context) -> Option<Node<'t>> {
        if n.kind() == "type_identifier" && !QUALIFIERS.contains(&ctx.text(n)) {
            return Some(n);
        }
        children(n).into_iter().find_map(|c| find(c, ctx))
    }
    find(t, ctx)
        .map(|id| ctx.text(id))
        .filter(|s| c_ident(s) && !["void", "id", "instancetype"].contains(s))
}
fn declarator(n: Node) -> Option<Node> {
    let mut c = n;
    loop {
        if matches!(c.kind(), "identifier" | "type_identifier") {
            return Some(c);
        }
        c = c.child_by_field_name("declarator").or_else(|| {
            children(c)
                .into_iter()
                .find(|t| matches!(t.kind(), "identifier" | "pointer_declarator"))
        })?;
    }
}
fn message(n: Node, ctx: &mut Context) {
    let Some(method) = selector(n, ctx, true) else {
        return;
    };
    let target = match n.child_by_field_name("receiver") {
        Some(r) if r.kind() != "message_expression" => {
            let name = ctx.text(r);
            if name.is_empty() || matches!(name, "self" | "super") {
                method
            } else {
                if name.starts_with(|c: char| c.is_ascii_uppercase()) && c_ident(name) {
                    ctx.reference(ctx.top(), "references", name, r)
                }
                format!("{name}.{method}")
            }
        }
        Some(r) if c_ident(&method) => {
            match r
                .child_by_field_name("receiver")
                .filter(|c| {
                    c.kind() == "identifier"
                        && ctx.text(*c).starts_with(|ch: char| ch.is_ascii_uppercase())
                })
                .zip(selector(r, ctx, true))
            {
                Some((c, s)) => format!("{}.{s}().{method}", ctx.text(c)),
                None => method,
            }
        }
        _ => method,
    };
    ctx.reference(ctx.top(), "calls", &target, n)
}
fn visit(n: Node, ctx: &mut Context, classes: &mut HashMap<String, u32>, body: bool) {
    let kind = n.kind();
    match kind {
        "class_interface" | "class_implementation" | "protocol_declaration" => {
            let Some(name) = child_kind(n, "identifier").map(|id| ctx.text(id)) else {
                return;
            };
            let lex = if kind == "protocol_declaration" {
                "protocol"
            } else {
                "class"
            };
            let existing = (kind == "class_implementation")
                .then(|| classes.get(name).copied())
                .flatten();
            let doc = preceding_docstring(n, ctx.source);
            let row = existing.unwrap_or_else(|| {
                ctx.emit(
                    lex,
                    name,
                    n,
                    Attributes {
                        docstring: if kind == "class_implementation" {
                            None
                        } else {
                            doc.as_deref()
                        },
                        ..Default::default()
                    },
                )
            });
            if lex == "class" {
                classes.entry(name.into()).or_insert(row);
            }
            if kind == "class_interface" {
                if let Some(base) = n.child_by_field_name("superclass") {
                    ctx.reference(row, "extends", ctx.text(base), base)
                }
                for args in children(n)
                    .into_iter()
                    .filter(|x| x.kind() == "parameterized_arguments")
                {
                    for ty in children(args) {
                        if let Some(id) = children(ty)
                            .into_iter()
                            .find(|x| matches!(x.kind(), "type_identifier" | "identifier"))
                        {
                            ctx.reference(row, "implements", ctx.text(id), id)
                        }
                    }
                }
            }
            ctx.stack.push((row, name.into()));
            for c in children(n) {
                if kind != "class_implementation" || c.kind() == "implementation_definition" {
                    visit(c, ctx, classes, false)
                }
            }
            ctx.stack.pop();
            return;
        }
        "method_definition" | "function_definition" => {
            let method = kind == "method_definition";
            let name = if method {
                selector(n, ctx, false)
            } else {
                declarator(n).map(|id| ctx.text(id).to_owned())
            };
            if let Some(name) = name {
                let docs = preceding_docstring(n, ctx.source);
                let row = ctx.emit(
                    if method { "method" } else { "function" },
                    &name,
                    n,
                    Attributes {
                        static_: Some(ctx.text(n).trim_start().starts_with('+')),
                        docstring: docs.as_deref(),
                        return_type: if method { get_return(n, ctx) } else { None },
                        ..Default::default()
                    },
                );
                ctx.stack.push((row, name));
                if let Some(b) = n
                    .child_by_field_name("body")
                    .or_else(|| child_kind(n, "compound_statement"))
                {
                    visit(b, ctx, classes, true)
                }
                ctx.stack.pop();
            }
            return;
        }
        "method_declaration" => return,
        "type_definition" | "struct_specifier" | "enum_specifier" => {
            let inner = if kind == "type_definition" {
                children(n).into_iter().find(|x| {
                    matches!(x.kind(), "struct_specifier" | "enum_specifier")
                        && x.child_by_field_name("body").is_some()
                })
            } else {
                Some(n)
            };
            let k = match inner.map(|i| i.kind()) {
                Some("struct_specifier") => "struct",
                Some("enum_specifier") => "enum",
                _ => "type_alias",
            };
            let name = n
                .child_by_field_name("name")
                .or_else(|| n.child_by_field_name("declarator").and_then(declarator));
            if let Some(id) = name {
                let name = ctx.text(id);
                let doc = preceding_docstring(n, ctx.source);
                let row = ctx.emit(
                    k,
                    name,
                    n,
                    Attributes {
                        docstring: doc.as_deref(),
                        ..Default::default()
                    },
                );
                ctx.stack.push((row, name.into()));
                if let Some(b) = inner.and_then(|i| i.child_by_field_name("body")) {
                    for c in children(b) {
                        visit(c, ctx, classes, false)
                    }
                }
                ctx.stack.pop();
            }
            return;
        }
        "enumerator" => {
            if let Some(id) = n.child_by_field_name("name") {
                ctx.emit("enum_member", ctx.text(id), n, Attributes::default());
            }
            return;
        }
        "property_declaration" => {
            if let Some(id) = child_kind(n, "struct_declaration")
                .and_then(|d| child_kind(d, "struct_declarator"))
                .and_then(declarator)
            {
                let name = ctx.text(id);
                let t = n.named_child(0);
                let sig = t
                    .map(|t| format!("{} {name}", ctx.text(t)))
                    .unwrap_or_else(|| name.into());
                let docs = preceding_docstring(n, ctx.source);
                ctx.emit(
                    "property",
                    name,
                    n,
                    Attributes {
                        static_: Some(false),
                        signature: Some(&sig),
                        docstring: docs.as_deref(),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        "preproc_include" => {
            let src = child_kind(n, "system_lib_string")
                .map(|s| ctx.text(s).trim_matches(['<', '>']))
                .or_else(|| {
                    child_kind(n, "string_literal")
                        .and_then(|s| child_kind(s, "string_content"))
                        .map(|s| ctx.text(s))
                });
            if let Some(name) = src {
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
        "call_expression" if body => {
            if let Some(f) = n.child_by_field_name("function") {
                let name = match f.kind() {
                    "identifier" => Some(ctx.text(f).to_owned()),
                    "field_expression" => f.child_by_field_name("field").map(|m| {
                        if let Some(a) = f
                            .child_by_field_name("argument")
                            .filter(|a| a.kind() == "identifier")
                        {
                            format!("{}.{}", ctx.text(a), ctx.text(m))
                        } else {
                            ctx.text(m).to_owned()
                        }
                    }),
                    _ => None,
                };
                if let Some(t) = name {
                    ctx.reference(ctx.top(), "calls", &t, n)
                }
            }
        }
        "message_expression" if body => message(n, ctx),
        _ => {}
    }
    for c in children(n) {
        visit(c, ctx, classes, body)
    }
}
pub(crate) fn extract(path: &str, source: &str) -> Result<EmitOut, String> {
    let tree = parse_tree(source, "objc")?;
    let mut ctx = Context::new(path, source);
    visit(tree.root_node(), &mut ctx, &mut HashMap::new(), false);
    Ok(ctx.finish())
}
