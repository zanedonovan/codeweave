// MIT, adapted from cloudspannerecosystem/spannercg src/extraction/languages/nix.ts.
use super::{child_kind, children, textutil, Attributes, Context};
use tree_sitter::Node;

fn function_of(n: Node) -> Option<Node> {
    n.child_by_field_name("function")
        .or_else(|| n.named_child(0))
}
fn argument_of(n: Node) -> Option<Node> {
    n.child_by_field_name("argument")
        .or_else(|| n.named_child(1))
}
fn unwrap_variable(n: Node) -> Node {
    if n.kind() == "variable_expression" {
        n.named_child(0).unwrap_or(n)
    } else {
        n
    }
}
fn innermost_apply(mut n: Node) -> Node {
    while let Some(f) = function_of(n).filter(|f| f.kind() == "apply_expression") {
        n = f
    }
    n
}

fn static_path(s: &str) -> bool {
    (s.starts_with("./") || s.starts_with("../"))
        && !s
            .chars()
            .any(|c| c.is_whitespace() || "{}()[];\"'<>$".contains(c))
}
fn static_argument<'a>(mut n: Node, ctx: &Context<'a>) -> Option<&'a str> {
    while n.kind() == "parenthesized_expression" {
        n = n.named_child(0)?
    }
    let s = ctx.text(n).trim();
    let path = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
        .unwrap_or(s);
    static_path(path).then_some(path)
}
fn exported(n: Node) -> bool {
    let mut child = n;
    let mut in_result = false;
    while let Some(p) = child.parent() {
        match p.kind() {
            "let_expression"
                if p.child_by_field_name("body")
                    .or_else(|| p.child_by_field_name("expression"))
                    != Some(child) =>
            {
                return false
            }
            "binding" if child != n => return false,
            "formal_parameters" | "formals" => return false,
            "attrset" | "rec_attrset" | "attrset_expression" | "rec_attrset_expression" => {
                in_result = true
            }
            _ => {}
        }
        child = p;
    }
    in_result
}
fn signature<'t>(mut n: Node<'t>, ctx: &Context) -> (String, Option<Node<'t>>) {
    let mut params = Vec::new();
    let body = loop {
        let Some(body) = n
            .named_child_count()
            .checked_sub(1)
            .and_then(|i| n.named_child(i))
        else {
            break None;
        };
        let prefix = ctx.source[n.start_byte()..body.start_byte()].trim();
        let param = prefix.strip_suffix(':').unwrap_or(prefix).trim();
        if !param.is_empty() {
            params.push(param);
        }
        if body.kind() != "function_expression" {
            break Some(body);
        }
        n = body;
    };
    let sig = match &params[..] {
        [] => "()".into(),
        [p] if !p.starts_with('(') && !p.contains(['{', '@']) => format!("({p})"),
        xs => xs.join(" : "),
    };
    (sig, body)
}
fn import(ctx: &mut Context, path: &str, anchor: Node) {
    let (sig, _) = textutil::slice_utf16(ctx.text(anchor).trim(), 100);
    ctx.emit(
        "import",
        path,
        anchor,
        Attributes {
            signature: Some(&sig),
            ..Default::default()
        },
    );
    ctx.reference(ctx.top(), "imports", path, anchor);
}
fn apply(n: Node, ctx: &mut Context) {
    let is_import = function_of(n)
        .map(unwrap_variable)
        .is_some_and(|f| matches!(ctx.text(f).trim(), "import" | "builtins.import"));
    let callee_of_parent = n
        .parent()
        .filter(|p| p.kind() == "apply_expression")
        .and_then(function_of)
        == Some(n);
    if is_import {
        if let Some(path) = argument_of(n).and_then(|a| static_argument(a, ctx)) {
            import(ctx, path, n);
        }
    } else if !callee_of_parent {
        let first = innermost_apply(n);
        if let Some(f) = function_of(first)
            .map(unwrap_variable)
            .filter(|f| matches!(f.kind(), "identifier" | "select_expression"))
        {
            let name = ctx.text(f).trim();
            if !matches!(name, "" | "import" | "builtins.import") {
                ctx.reference(ctx.top(), "calls", name, n);
            }
            if matches!(
                name.rsplit('.').next(),
                Some("callPackage" | "callPackages")
            ) {
                if let Some(path) = argument_of(first).and_then(|a| static_argument(a, ctx)) {
                    import(ctx, path, n);
                }
            }
        }
    }
    for c in children(n) {
        visit(c, ctx)
    }
}
pub(super) fn visit(n: Node, ctx: &mut Context) {
    match n.kind() {
        "binding" => {
            if let (Some(key), Some(value)) = (
                n.child_by_field_name("attrpath")
                    .or_else(|| n.named_child(0)),
                n.child_by_field_name("expression")
                    .or_else(|| n.child_by_field_name("value"))
                    .or_else(|| n.named_child(1)),
            ) {
                let name = ctx.text(key).trim();
                if !name.is_empty() {
                    let exported = Some(exported(n));
                    if value.kind() == "function_expression" {
                        let (sig, body) = signature(value, ctx);
                        let row = ctx.emit(
                            "function",
                            name,
                            n,
                            Attributes {
                                signature: Some(&sig),
                                exported,
                                ..Default::default()
                            },
                        );
                        if let Some(body) = body {
                            ctx.stack.push((row, name.into()));
                            visit(body, ctx);
                            ctx.stack.pop();
                        }
                    } else {
                        let sig = textutil::init_signature(ctx.text(value));
                        ctx.emit(
                            "variable",
                            name,
                            n,
                            Attributes {
                                signature: Some(&sig),
                                exported,
                                ..Default::default()
                            },
                        );
                        if matches!(name.rsplit('.').next(), Some("imports" | "modules"))
                            && value.kind() == "list_expression"
                        {
                            for p in children(value)
                                .into_iter()
                                .filter(|p| p.kind() == "path_expression")
                            {
                                let path = ctx.text(p).trim();
                                if static_path(path) {
                                    import(ctx, path, p)
                                }
                            }
                        }
                        visit(value, ctx);
                    }
                    return;
                }
            }
        }
        "function_expression" => {
            if let Some(body) = n
                .named_child_count()
                .checked_sub(1)
                .and_then(|i| n.named_child(i))
            {
                visit(body, ctx)
            }
            return;
        }
        "inherit" | "inherit_from" => {
            if let Some(attrs) = child_kind(n, "inherited_attrs") {
                for a in children(attrs) {
                    let name = ctx.text(a).trim();
                    if !name.is_empty() {
                        ctx.emit(
                            "variable",
                            name,
                            a,
                            Attributes {
                                exported: Some(exported(a)),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            for c in children(n)
                .into_iter()
                .filter(|c| c.kind() != "inherited_attrs")
            {
                visit(c, ctx)
            }
            return;
        }
        "apply_expression" => {
            apply(n, ctx);
            return;
        }
        _ => {}
    }
    for c in children(n) {
        visit(c, ctx)
    }
}
