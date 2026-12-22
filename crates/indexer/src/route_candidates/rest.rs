//! Grammar-derived route fragments are not evidence of deployment.
use super::{metadata, Candidates, MAX_SITES};
use anyhow::{ensure, Result};
use cg_core::{Node, Reference};
use tree_sitter::{Node as Ast, Parser};
mod dsl;
pub(crate) mod spring;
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
fn only(n: Ast<'_>) -> Option<Ast<'_>> {
    let mut ks = kids(n);
    let a = ks.next()?;
    ks.next().is_none().then_some(a)
}
fn child<'t>(n: Ast<'t>, k: &str) -> Option<Ast<'t>> {
    kids(n).find(|s| s.kind() == k)
}
fn text<'s>(n: Ast<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn lit<'s>(n: Ast<'_>, s: &'s str) -> Option<&'s str> {
    if !matches!(n.kind(), "string" | "string_literal" | "encapsed_string") {
        return None;
    }
    let raw = text(n, s);
    let v = raw
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'')?.strip_suffix('\''))?;
    (v.len() <= 1024
        && !v.is_empty()
        && !v
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | '$' | '"' | '\''))
        && !v.contains("#{"))
    .then_some(v)
}
fn http(v: &str) -> Option<&'static str> {
    match v.to_ascii_lowercase().as_str() {
        "get" => Some("GET"),
        "post" => Some("POST"),
        "put" => Some("PUT"),
        "patch" => Some("PATCH"),
        "delete" => Some("DELETE"),
        "head" => Some("HEAD"),
        "options" => Some("OPTIONS"),
        _ => None,
    }
}
struct Hit<'a> {
    mark: Ast<'a>,
    target: Ast<'a>,
    label: String,
    handler: String,
}
impl<'a> Hit<'a> {
    fn new(mark: Ast<'a>, target: Ast<'a>, label: String, handler: impl Into<String>) -> Self {
        Self {
            mark,
            target,
            label,
            handler: handler.into(),
        }
    }
}
fn point(src: &str, off: usize, p: tree_sitter::Point, skip: u32) -> (u32, u32) {
    (
        p.row as u32 + 1 - skip,
        src[off - p.column..off].encode_utf16().count() as u32,
    )
}
fn node(fw: &str, path: &str, lang: &str, src: &str, skip: u32, h: &Hit) -> Node {
    let (l, c) = point(src, h.mark.start_byte(), h.mark.start_position(), skip);
    let (el, ec) = point(src, h.mark.end_byte(), h.mark.end_position(), skip);
    Node {
        id: cg_kernel::node_id(path, "route", &format!("{fw}:{c}:{}", h.label), l),
        kind: "route".into(),
        name: h.label.clone(),
        qualified_name: format!("{path}::route:{}", h.label),
        file_path: path.into(),
        language: lang.into(),
        start_line: l,
        start_column: c,
        end_line: el,
        end_column: ec,
        metadata: metadata(fw),
        ..Default::default()
    }
}
pub(super) fn inspect(fw: &str, path: &str, src: &str, out: &mut Candidates) -> Result<()> {
    let Some(lang) = cg_extract::detect_language(path, src).filter(|l| {
        matches!(
            (fw, *l),
            ("spring", "java" | "kotlin")
                | ("rust", "rust")
                | ("laravel", "php")
                | ("rails", "ruby")
                | ("aspnet", "csharp")
        )
    }) else {
        return Ok(());
    };
    let mut p = Parser::new();
    let Some(g) = cg_kernel::grammar_for(lang) else {
        return Ok(());
    };
    p.set_language(&g)?;
    let wraps: &[(&str, &str)] = match lang {
        "java" => &[("", ""), ("class RestFragment {\n", "\n}")],
        "csharp" => &[("class RestFragment {\n", "\n}"), ("", "")],
        "rust" => &[("fn rest_fragment(){\n", "\n}"), ("", "")],
        "php" if !src.trim_start().starts_with("<?") => &[("<?php\n", "")],
        _ => &[("", "")],
    };
    for &(pre, post) in wraps {
        let s = format!("{pre}{src}{post}");
        let Some(tree) = p.parse(&s, None).filter(|t| !t.root_node().has_error()) else {
            continue;
        };
        let skip = pre.bytes().filter(|v| *v == b'\n').count() as u32;
        for n in walk(tree.root_node()) {
            let hs = if fw == "spring" {
                spring::candidates(n, &s, lang)
            } else {
                dsl::sites(fw, n, &s)
            };
            for h in hs {
                if [h.mark, h.target]
                    .iter()
                    .any(|n| n.start_byte() < pre.len() || n.end_byte() > pre.len() + src.len())
                {
                    continue;
                }
                ensure!(
                    out.nodes.len() < MAX_SITES,
                    "too many REST syntax candidates"
                );
                let v = node(fw, path, lang, &s, skip, &h);
                let (l, c) = point(&s, h.target.start_byte(), h.target.start_position(), skip);
                out.references.push(Reference {
                    from_node_id: v.id.clone(),
                    reference_kind: "references".into(),
                    reference_name: h.handler,
                    line: l,
                    column: c,
                    ..Default::default()
                });
                out.nodes.push(v);
            }
        }
        if !out.nodes.is_empty() {
            break;
        }
    }
    Ok(())
}
