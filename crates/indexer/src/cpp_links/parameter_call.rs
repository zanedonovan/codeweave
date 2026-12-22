//! Navigation from a plain free function returning a single explicit member call.
//! Require the receiver and arguments to be its ordinary typed parameters (or
//! bounded decimal int literals). No inference through aliases or other statements.
use super::{scan::*, GraphFile, ParameterCall};
use tree_sitter::Node;

pub(super) fn collect(g: &GraphFile, d: Node, s: &str) -> Option<ParameterCall> {
    let f = field(d, "declarator").filter(|x| x.kind() == "function_declarator")?;
    let n = field(f, "declarator").filter(|x| x.kind() == "identifier")?;
    let name = text(n, s);
    let at = point(d, s);
    let mut matched = g
        .nodes
        .iter()
        .filter(|x| x.kind == "function" && x.name == name && (x.start_line, x.start_column) == at);
    let from = matched.next()?;
    if matched.next().is_some() {
        return None;
    }
    let body = field(d, "body")?;
    let statements: Vec<_> = kids(body).collect();
    let [ret] = statements.as_slice() else {
        return None;
    };
    if ret.kind() != "return_statement" {
        return None;
    }
    let expr = ret
        .named_child(0)
        .filter(|x| x.kind() == "call_expression")?;
    let callee = field(expr, "function").filter(|n| n.kind() == "field_expression")?;
    let member = field(callee, "field").filter(|n| n.kind() == "field_identifier")?;
    let method = text(member, s);
    if !matches!(method, "operator+" | "operator[]") && !crate::resolution::ident(method) {
        return None;
    }
    let recv = field(callee, "argument").filter(|n| n.kind() == "identifier")?;
    let params = field(f, "parameters")?;
    if params.named_child_count() > 16 || field(expr, "arguments")?.named_child_count() > 16 {
        return None;
    }
    let get = |var: &str| {
        let mut found = None;
        for v in kids(params) {
            let d = field(v, "declarator")?;
            let id = if d.kind() == "identifier" {
                d
            } else {
                kids(d).find(|n| n.kind() == "identifier")?
            };
            if text(id, s) == var && found.replace((field(v, "type")?, param(v, s)?)).is_some() {
                return None;
            }
        }
        found
    };
    let (ty, spelling) = get(text(recv, s))?;
    if ty.kind() != "type_identifier" {
        return None;
    }
    let class = text(ty, s);
    let access = text(field(callee, "operator")?, s);
    let words: Vec<_> = spelling.split(' ').collect();
    let is_const = words.first() == Some(&"const");
    let bare = if is_const { &words[1..] } else { &words[..] };
    match bare {
        [t] | [t, "&"] if *t == class && access == "." => (),
        [t, "*"] if *t == class && access == "->" => (),
        _ => return None,
    }
    let mut args = Vec::new();
    for a in kids(field(expr, "arguments")?) {
        let t = match a.kind() {
            "identifier" => get(text(a, s))?.1,
            "number_literal" => {
                let lit = text(a, s);
                if (lit.len() > 1 && lit.starts_with('0'))
                    || !lit.bytes().all(|c| c.is_ascii_digit())
                    || lit.parse::<i32>().is_err()
                {
                    return None;
                }
                "int".into()
            }
            _ => return None,
        };
        args.push(t);
    }
    let (line, col) = point(recv, s);
    Some(ParameterCall {
        from: from.id.clone(),
        class: class.into(),
        method: method.into(),
        is_const,
        args,
        line,
        col,
    })
}
