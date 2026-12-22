//! An explicit bounded syntax view is not a router registration. Only the
//! independent source binding pass emits real graph relationships.
use super::{metadata, Candidates, MAX_SITES};
use anyhow::{ensure, Result};
use cg_core::{Edge, GraphFile, Node, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser, Tree};
mod net_http;
pub(in crate::route_candidates) use net_http::bound;

fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn walk(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    let mut stack = vec![n];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(
            (0..n.named_child_count())
                .rev()
                .filter_map(|i| n.named_child(i))
                .filter(|n| !n.is_extra()),
        );
        Some(n)
    })
}
fn text<'s>(n: Ast<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn field<'s>(n: Ast<'_>, key: &str, s: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(key)?, s))
}
fn parse(p: &mut Parser, s: &str) -> Option<Tree> {
    p.parse(s, None).filter(|t| !t.root_node().has_error())
}
fn parser() -> Option<Parser> {
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for("go")?).ok()?;
    Some(p)
}
fn literal<'s>(n: Ast<'_>, s: &'s str) -> Option<&'s str> {
    if !matches!(
        n.kind(),
        "interpreted_string_literal" | "raw_string_literal"
    ) {
        return None;
    }
    let v = text(n, s).get(1..n.end_byte().checked_sub(n.start_byte() + 1)?)?;
    (v.len() <= 1024 && !v.contains('\\') && !v.chars().any(char::is_control)).then_some(v)
}
fn verb(s: &str) -> Option<&'static str> {
    match s {
        "GET" | "Get" => Some("GET"),
        "PUT" | "Put" => Some("PUT"),
        "POST" | "Post" => Some("POST"),
        "PATCH" | "Patch" => Some("PATCH"),
        "DELETE" | "Delete" => Some("DELETE"),
        "OPTIONS" | "Options" => Some("OPTIONS"),
        "HEAD" | "Head" => Some("HEAD"),
        _ => None,
    }
}
struct Site<'t, 's> {
    recv: Ast<'t>,
    method: &'s str,
    label: String,
    handler: Ast<'t>,
}
fn call<'t, 's>(n: Ast<'t>, s: &'s str) -> Option<Site<'t, 's>> {
    if n.kind() != "call_expression" {
        return None;
    }
    let f = n
        .child_by_field_name("function")
        .filter(|x| x.kind() == "selector_expression")?;
    let recv = f
        .child_by_field_name("operand")
        .filter(|x| x.kind() == "identifier")?;
    let method = field(f, "field", s)?;
    let mut args = kids(n.child_by_field_name("arguments")?);
    let raw = literal(args.next()?, s)?;
    let handler = args.next().filter(|n| n.kind() == "identifier")?;
    if args.next().is_some() {
        return None;
    }
    let (v, p) = if matches!(method, "Handle" | "HandleFunc") {
        if let Some((m, p)) = raw.split_once(' ') {
            (verb(m).filter(|v| *v == m)?, p)
        } else {
            ("ANY", raw)
        }
    } else {
        (verb(method)?, raw)
    };
    if !p.starts_with('/') || p.chars().any(char::is_whitespace) {
        return None;
    }
    Some(Site {
        recv,
        method,
        label: format!("{v} {p}"),
        handler,
    })
}
fn pos(n: Ast<'_>, s: &str, prefix_lines: u32, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1 - prefix_lines,
        s[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn node(fw: &str, path: &str, s: &str, skip: u32, n: Ast<'_>, q: String, name: String) -> Node {
    let (l, c) = pos(n, s, skip, false);
    let (el, ec) = pos(n, s, skip, true);
    Node {
        id: cg_kernel::node_id(path, "route", &format!("{fw}:{c}:{name}"), l),
        kind: "route".into(),
        name,
        qualified_name: q,
        file_path: path.into(),
        language: "go".into(),
        start_line: l,
        start_column: c,
        end_line: el,
        end_column: ec,
        metadata: metadata(fw),
        ..Default::default()
    }
}
fn gf<'s>(n: Ast<'_>, s: &'s str) -> Option<(String, &'s str)> {
    if n.kind() != "type_spec" {
        return None;
    }
    let name = field(n, "name", s)?;
    let row = n
        .child_by_field_name("type")
        .filter(|n| n.kind() == "struct_type")
        .and_then(|b| kids(b).find(|n| n.kind() == "field_declaration_list"))?;
    let meta = kids(row).find(|f| f.kind() == "field_declaration")?;
    if meta.child_by_field_name("name").is_some() {
        return None;
    }
    let typ = meta.child_by_field_name("type")?;
    if typ.kind() != "qualified_type"
        || field(typ, "package", s) != Some("g")
        || field(typ, "name", s) != Some("Meta")
    {
        return None;
    }
    let (m, p) = crate::goframe::tag(field(meta, "tag", s)?)?;
    Some((format!("{m} {p}"), name))
}
pub(super) fn inspect(fw: &str, path: &str, src: &str, out: &mut Candidates) -> Result<()> {
    let Some(mut p) = parser() else { return Ok(()) };
    for prefix in [
        "",
        "package cgfragment\n",
        "package cgfragment\nfunc cgfragmentfn(){\n",
    ] {
        let wrap = format!(
            "{prefix}{src}{}",
            if prefix.contains("func ") {
                "\n}"
            } else {
                "\n"
            }
        );
        let Some(t) = parse(&mut p, &wrap) else {
            continue;
        };
        let r = t.root_node();
        let skip = prefix.bytes().filter(|v| *v == b'\n').count() as u32;
        let pkg = kids(r)
            .find(|n| n.kind() == "package_clause" && n.start_byte() >= prefix.len())
            .and_then(|n| kids(n).next())
            .map(|n| text(n, &wrap));
        for n in walk(r)
            .filter(|n| n.start_byte() >= prefix.len() && n.end_byte() <= prefix.len() + src.len())
        {
            if fw == "go" {
                if let Some(v) = call(n, &wrap) {
                    ensure!(out.nodes.len() < MAX_SITES, "too many Go route candidates");
                    let nd = node(
                        fw,
                        path,
                        &wrap,
                        skip,
                        n,
                        format!("{path}::route:{}", v.label),
                        v.label,
                    );
                    let (l, c) = pos(v.handler, &wrap, skip, false);
                    out.references.push(Reference {
                        from_node_id: nd.id.clone(),
                        reference_name: text(v.handler, &wrap).into(),
                        reference_kind: "references".into(),
                        line: l,
                        column: c,
                        ..Default::default()
                    });
                    out.nodes.push(nd);
                }
            } else if let Some((label, name)) = gf(n, &wrap) {
                ensure!(
                    out.nodes.len() < MAX_SITES,
                    "too many GoFrame route candidates"
                );
                let q = match pkg {
                    Some(p) => format!("{p}.{name}"),
                    None => name.into(),
                };
                out.nodes.push(node(
                    fw,
                    path,
                    &wrap,
                    skip,
                    n,
                    format!("{path}::goframe-route:{q}"),
                    label,
                ));
            }
        }
        return Ok(());
    }
    Ok(())
}
/// Recognize a declared `require` (including one marked indirect), never the
/// installed module graph. Only ordinary unquoted module/require/go/toolchain
/// directives are supported; any replacement or unknown directive abstains.
pub fn declares_goframe(s: &str) -> bool {
    if s.len() > 1024 * 1024 {
        return false;
    }
    fn path_ok(p: &str) -> bool {
        p.split('/').all(|c| {
            !matches!(c, "" | "." | "..")
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-~".contains(&b))
        })
    }
    fn number(p: &str) -> bool {
        !p.is_empty() && (p == "0" || !p.starts_with('0')) && p.bytes().all(|c| c.is_ascii_digit())
    }
    let mut group = false;
    let mut module_seen = false;
    let mut found = false;
    for l in s
        .lines()
        .map(|l| l.split("//").next().unwrap_or("").trim())
        .filter(|v| !v.is_empty())
    {
        let mut words = l.split_whitespace();
        // Keep the bounded parser independent of arbitrary numbers of words per line.
        let fields = (words.next(), words.next(), words.next(), words.next());
        let (path, version) = match (group, fields) {
            (false, (Some("module"), Some(name), None, None)) if !module_seen && path_ok(name) => {
                module_seen = true;
                continue;
            }
            (false, (Some("go"), Some(v), None, None)) if v.split('.').all(number) => continue,
            (false, (Some("toolchain"), Some(v), None, None))
                if v.strip_prefix("go")
                    .is_some_and(|x| x.split('.').all(number)) =>
            {
                continue
            }
            (false, (Some("require"), Some("("), None, None)) => {
                group = true;
                continue;
            }
            (true, (Some(")"), None, None, None)) => {
                group = false;
                continue;
            }
            (false, (Some("require"), Some(p), Some(v), None))
            | (true, (Some(p), Some(v), None, None)) => (p, v),
            _ => return false,
        };
        if !path_ok(path) || !version.starts_with('v') {
            return false;
        }
        let major = match path {
            "github.com/gogf/gf/v2" => "v2.",
            "github.com/gogf/gf" => "v1.",
            _ => continue,
        };
        if found
            || !version
                .strip_prefix(major)
                .and_then(|v| v.split_once('.'))
                .is_some_and(|(m, p)| number(m) && number(p))
        {
            return false;
        }
        found = true;
    }
    !group && module_seen && found
}
