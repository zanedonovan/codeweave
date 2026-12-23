// MIT, adapted from cloudspannerecosystem/spannercg src/extraction/languages/terraform.ts.
// A reference here is evidence, not proof of Terraform evaluation or even resolution.
use super::{bfs, child_kind, children, Attributes, Context};
use std::collections::VecDeque;
use tree_sitter::Node;

fn identifier<'a>(n: Node, ctx: &Context<'a>) -> Option<&'a str> {
    child_kind(n, "identifier").map(|id| ctx.text(id))
}
fn string_value<'a>(n: Node, ctx: &Context<'a>) -> &'a str {
    child_kind(n, "template_literal")
        .map(|v| ctx.text(v))
        .unwrap_or("")
}
fn first_string<'a>(n: Node, ctx: &Context<'a>) -> Option<&'a str> {
    let mut q = VecDeque::from([n]);
    while let Some(n) = q.pop_front() {
        if n.kind() == "string_lit" {
            return Some(string_value(n, ctx));
        }
        q.extend(children(n))
    }
    None
}
/// The CST expression is the complete attribute value (not a descendant of a
/// conditional, call or template). Retain only plain strings we can use
/// without evaluating escapes, templates or an expression.
fn literal<'a>(expr: Node, ctx: &Context<'a>) -> Option<&'a str> {
    let raw = ctx.text(expr).trim().strip_prefix('"')?.strip_suffix('"')?;
    (!raw.contains(['"', '\\', '\0', '\n', '\r']) && !raw.contains("${") && !raw.contains("%{"))
        .then_some(raw)
}

fn attrs<'t, 'a>(body: Node<'t>, name: &str, ctx: &Context<'a>) -> Vec<Node<'t>> {
    children(body)
        .into_iter()
        .filter(|n| n.kind() == "attribute" && identifier(*n, ctx) == Some(name))
        .collect()
}

fn verified_alias(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && bytes.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn block_header<'a>(n: Node, ctx: &Context<'a>) -> Option<(&'a str, Vec<&'a str>)> {
    let mut parts = children(n).into_iter();
    let head = parts.next()?;
    if head.kind() != "identifier" {
        return None;
    }
    let mut labels = Vec::new();
    for p in parts {
        match p.kind() {
            "string_lit" => labels.push(string_value(p, ctx)),
            "identifier" => labels.push(ctx.text(p)),
            _ => break,
        }
    }
    Some((ctx.text(head), labels))
}
struct Declaration {
    kind: &'static str,
    name: String,
    qname: String,
    signature: String,
}
fn declaration(block_type: &str, labels: &[&str]) -> Option<Declaration> {
    let first = labels.first().filter(|s| !s.is_empty())?;
    let (kind, name, qname, sig) = match block_type {
        "resource" | "data" => {
            let second = labels.get(1).filter(|s| !s.is_empty())?;
            let name = format!("{first}.{second}");
            (
                "class",
                name.clone(),
                if block_type == "data" {
                    format!("data.{name}")
                } else {
                    name
                },
                format!("{block_type} \"{first}\" \"{second}\""),
            )
        }
        "module" | "variable" | "output" | "provider" => {
            let (kind, prefix) = match block_type {
                "module" => ("module", "module"),
                "provider" => ("namespace", "provider"),
                "variable" => ("variable", "var"),
                _ => ("variable", "output"),
            };
            (
                kind,
                first.to_string(),
                format!("{prefix}.{first}"),
                format!("{block_type} \"{first}\""),
            )
        }
        _ => return None,
    };
    Some(Declaration {
        kind,
        name,
        qname,
        signature: sig,
    })
}
fn attr<'t, 'a>(body: Node<'t>, name: &str, ctx: &Context<'a>) -> Option<Node<'t>> {
    children(body)
        .into_iter()
        .find(|c| c.kind() == "attribute" && identifier(*c, ctx) == Some(name))
}
fn qualified_refs(head: &str, attrs: &[&str], mut emit: impl FnMut(String)) {
    let Some(a) = attrs.first().filter(|s| !s.is_empty()) else {
        return;
    };
    match head {
        "each" | "count" | "self" | "path" | "terraform" | "null" | "true" | "false" => (),
        "data" => {
            if let Some(b) = attrs.get(1) {
                emit(format!("data.{a}.{b}"))
            }
        }
        "module" => {
            emit(format!("module.{a}"));
            if let Some(b) = attrs.get(1) {
                emit(format!("module.{a}:output.{b}"));
                if *b == "outputs" {
                    if let Some(c) = attrs.get(2) {
                        emit(format!("module.{a}:remote-output.{c}"))
                    }
                }
            }
        }
        _ => emit(format!("{head}.{a}")),
    }
}
fn expression_refs(expr: Node, row: u32, suppress_scoped: bool, ctx: &mut Context) {
    bfs(expr, |term| {
        if term.kind() == "variable_expr" {
            if let Some(head) = identifier(term, ctx) {
                let mut attrs = Vec::new();
                let mut next = term.next_named_sibling();
                while let Some(n) = next {
                    match n.kind() {
                        "get_attr" => {
                            if let Some(a) = identifier(n, ctx) {
                                attrs.push(a)
                            } else {
                                break;
                            }
                        }
                        "index" | "new_index" | "legacy_index" | "splat" | "attr_splat"
                        | "full_splat" => (),
                        _ => break,
                    }
                    next = n.next_named_sibling();
                }
                qualified_refs(head, &attrs, |name| {
                    if !(suppress_scoped && name.contains(':')) {
                        ctx.reference(row, "references", &name, term)
                    }
                })
            }
        }
        true
    });
}
fn body_refs(body: Node, row: u32, skip: Option<&str>, suppress_scoped: bool, ctx: &mut Context) {
    for c in children(body) {
        if c.kind() == "attribute" && skip.is_some() && identifier(c, ctx) == skip {
            continue;
        }
        bfs(c, |n| {
            if n.kind() == "expression" {
                expression_refs(n, row, suppress_scoped, ctx);
                false
            } else {
                true
            }
        });
    }
}
fn provider_selection(expr: Node, ctx: &Context) -> Option<String> {
    let mut q = VecDeque::from([expr]);
    while let Some(n) = q.pop_front() {
        match n.kind() {
            "variable_expr" => {
                let head = identifier(n, ctx)?;
                match n.next_named_sibling() {
                    None => return Some(head.into()),
                    Some(s) if s.kind() == "get_attr" && s.next_named_sibling().is_none() => {
                        return Some(format!("{head}.{}", identifier(s, ctx)?))
                    }
                    _ => return None,
                }
            }
            "function_call" | "conditional" | "for_expr" => return None,
            _ => q.extend(children(n)),
        }
    }
    None
}
fn provider_refs(block_type: &str, body: Node, row: u32, ctx: &mut Context) {
    if block_type == "module" {
        if let Some(a) = attr(body, "providers", ctx) {
            bfs(a, |n| {
                if n.kind() != "object_elem" {
                    return true;
                }
                if let Some(sel) = n
                    .child_by_field_name("val")
                    .and_then(|v| provider_selection(v, ctx))
                {
                    ctx.reference(row, "references", &format!("provider.{sel}"), n)
                }
                false
            });
        }
    } else if let Some(a) = attr(body, "provider", ctx) {
        if let Some(sel) = child_kind(a, "expression").and_then(|v| provider_selection(v, ctx)) {
            ctx.reference(row, "references", &format!("provider.{sel}"), a)
        }
    }
}
fn module_wiring(
    name: &str,
    block: Node,
    body: Node,
    row: u32,
    ctx: &mut Context,
    canonical: bool,
) {
    let source_unique = !canonical || attrs(body, "source", ctx).len() == 1;
    for a in children(body)
        .into_iter()
        .filter(|n| n.kind() == "attribute")
    {
        let Some(key) = identifier(a, ctx) else {
            continue;
        };
        match key {
            "source" => {
                if source_unique
                    && child_kind(a, "expression")
                        .and_then(|v| {
                            if canonical {
                                literal(v, ctx)
                            } else {
                                first_string(v, ctx)
                            }
                        })
                        .is_some_and(|s| s.starts_with("./") || s.starts_with("../"))
                {
                    ctx.reference(row, "imports", &format!("module.{name}:file"), block)
                }
            }
            "version" | "count" | "for_each" | "providers" | "depends_on" => (),
            _ => ctx.reference(row, "references", &format!("module.{name}:var.{key}"), a),
        }
    }
}
fn visit_block(n: Node, ctx: &mut Context, canonical: bool) -> bool {
    let Some((ty, labels)) = block_header(n, ctx) else {
        return false;
    };
    let body = child_kind(n, "body");
    if labels.is_empty() {
        match ty {
            "locals" => {
                if let Some(body) = body {
                    for a in children(body)
                        .into_iter()
                        .filter(|a| a.kind() == "attribute")
                    {
                        let Some(name) = identifier(a, ctx) else {
                            continue;
                        };
                        let q = format!("local.{name}");
                        let row = ctx.emit(
                            "constant",
                            name,
                            a,
                            Attributes {
                                qualified: Some(&q),
                                signature: Some(&q),
                                exported: None,
                                ..Default::default()
                            },
                        );
                        if let Some(expr) = child_kind(a, "expression") {
                            expression_refs(expr, row, false, ctx)
                        }
                    }
                }
                return true;
            }
            "terraform" => return true,
            "moved" | "import" | "removed" | "assert" => {
                if let Some(body) = body {
                    body_refs(body, 0, None, true, ctx)
                }
                return true;
            }
            _ => (),
        }
    }
    let Some(mut decl) = declaration(ty, &labels) else {
        return false;
    };
    if ty == "provider" {
        let alias = if canonical {
            let declarations = body.map(|b| attrs(b, "alias", ctx)).unwrap_or_default();
            match declarations.as_slice() {
                [] => None,
                [a] => {
                    let Some(alias) = child_kind(*a, "expression")
                        .and_then(|e| literal(e, ctx))
                        .filter(|n| verified_alias(n))
                    else {
                        // An explicit but unproved alias is not a default provider.
                        return true;
                    };
                    Some(alias)
                }
                _ => return true,
            }
        } else {
            body.and_then(|b| attr(b, "alias", ctx))
                .and_then(|a| child_kind(a, "expression"))
                .and_then(|e| first_string(e, ctx))
                .filter(|n| !n.is_empty())
        };
        if let Some(alias) = alias {
            decl.name = format!("{}.{alias}", labels[0]);
            decl.qname = format!("provider.{}", decl.name);
            decl.signature = format!("provider \"{}\" alias=\"{alias}\"", labels[0]);
        }
    }
    let row = ctx.emit(
        decl.kind,
        &decl.name,
        n,
        Attributes {
            qualified: Some(&decl.qname),
            signature: Some(&decl.signature),
            exported: Some(decl.kind == "variable"),
            ..Default::default()
        },
    );
    if let Some(body) = body {
        let skip = match ty {
            "resource" | "data" => Some("provider"),
            "module" => Some("providers"),
            _ => None,
        };
        if skip.is_some() {
            provider_refs(ty, body, row, ctx)
        }
        body_refs(body, row, skip, false, ctx);
        if ty == "module" {
            module_wiring(labels[0], n, body, row, ctx, canonical);
        }
    }
    true
}
pub(super) fn visit(n: Node, ctx: &mut Context, canonical: bool) {
    if n.kind() == "block" && visit_block(n, ctx, canonical) {
        return;
    }
    if n.kind() == "attribute"
        && ctx.path.ends_with(".tfvars")
        && n.parent().is_some_and(|p| {
            p.kind() == "body" && p.parent().is_some_and(|pp| pp.kind() == "config_file")
        })
    {
        if let Some(id) = identifier(n, ctx) {
            ctx.reference(0, "references", &format!("var.{id}"), n)
        }
        return;
    }
    for c in children(n) {
        visit(c, ctx, canonical)
    }
}
