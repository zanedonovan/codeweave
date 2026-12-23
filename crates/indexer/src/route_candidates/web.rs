//! Framework fragment inspection has no package or symbol resolution privileges.
//! Only the separate authenticated Nest and React publishing passes emit graph edges.
use super::{metadata, Candidates, MAX_SITES};
use anyhow::{ensure, Result};
use cg_core::{GraphFile, Node};
use tree_sitter::{Node as Ast, Parser, Tree};
mod nest;
pub(super) use nest::bound as nest_bound;

pub(super) fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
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
pub(super) fn parse(lang: &str, src: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
    parser
        .parse(src, None)
        .filter(|t| !t.root_node().has_error())
}
pub(super) fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
pub(super) fn string<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let s = text(n, src);
    let s = s.get(1..s.len().checked_sub(1)?)?;
    (s.len() <= 1024 && !s.contains('\\') && !s.chars().any(char::is_control)).then_some(s)
}
pub(super) fn site(fw: &str, path: &str, lang: &str, src: &str, n: Ast<'_>, name: String) -> Node {
    let l = n.start_position().row as u32 + 1;
    let col = |pos: usize, bytecol: usize| src[pos - bytecol..pos].encode_utf16().count() as u32;
    let c = col(n.start_byte(), n.start_position().column);
    Node {
        id: cg_kernel::node_id(path, "route", &format!("{fw}:{c}:{name}"), l),
        kind: "route".into(),
        qualified_name: format!("{path}::route:{name}"),
        name,
        file_path: path.into(),
        language: lang.into(),
        start_line: l,
        start_column: c,
        end_line: n.end_position().row as u32 + 1,
        end_column: col(n.end_byte(), n.end_position().column),
        metadata: metadata(fw),
        ..Default::default()
    }
}
pub(super) fn candidate(
    out: &mut Candidates,
    route: Node,
    target: Option<Ast<'_>>,
    src: &str,
) -> Result<()> {
    ensure!(out.nodes.len() < MAX_SITES, "too many route candidates");
    if let Some(t) = target {
        let mut r = crate::react_routes::reference(t, src);
        r.from_node_id = route.id.clone();
        out.references.push(r)
    }
    out.nodes.push(route);
    Ok(())
}
fn express<'t>(n: Ast<'t>, src: &str) -> Option<(String, Ast<'t>)> {
    if n.kind() != "call_expression" {
        return None;
    }
    let callee = n.child_by_field_name("function")?;
    if callee.kind() != "member_expression"
        || !matches!(
            text(callee.child_by_field_name("object")?, src),
            "app" | "router"
        )
    {
        return None;
    }
    let verb = text(callee.child_by_field_name("property")?, src);
    if !matches!(
        verb,
        "get" | "post" | "put" | "patch" | "delete" | "options" | "head" | "all"
    ) {
        return None;
    }
    let mut args = kids(n.child_by_field_name("arguments")?);
    let path = string(args.next()?, src)?;
    if !path.starts_with('/') {
        return None;
    }
    let last = args.last()?;
    let h = match last.kind() {
        "identifier" => last,
        "member_expression" => last.child_by_field_name("property")?,
        _ => return None,
    };
    Some((format!("{} {path}", verb.to_ascii_uppercase()), h))
}
fn next_page<'t>(path: &str, src: &str, root: Ast<'t>) -> Option<(String, Ast<'t>)> {
    // Deliberately only ordinary pages with a directly default-exported function.
    let segments = path.split('/').collect::<Vec<_>>();
    let i = segments.iter().rposition(|s| *s == "pages")?;
    let (body, ext) = segments[i + 1..]
        .join("/")
        .rsplit_once('.')
        .map(|(a, b)| (a.to_owned(), b.to_owned()))?;
    if !matches!(ext.as_str(), "tsx" | "jsx" | "js" | "ts")
        || body.split('/').any(|p| {
            p.is_empty()
                || p.starts_with('_')
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
    {
        return None;
    }
    let mut declarations = kids(root)
        .filter(|n| {
            n.kind() == "export_statement"
                && (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == "default"))
        })
        .filter_map(|n| n.child_by_field_name("declaration"))
        .filter(|n| n.kind() == "function_declaration");
    let n = declarations.next()?;
    let name = n.child_by_field_name("name")?;
    if declarations.next().is_some() || !text(name, src).as_bytes().first()?.is_ascii_uppercase() {
        return None;
    }
    let body = body
        .strip_suffix("/index")
        .unwrap_or(if body == "index" { "" } else { &body });
    Some((format!("/{body}"), n))
}
pub(super) fn inspect(fw: &str, path: &str, src: &str, out: &mut Candidates) -> Result<()> {
    let Some(lang) = cg_extract::detect_language(path, src)
        .filter(|s| matches!(*s, "typescript" | "javascript" | "tsx" | "jsx"))
    else {
        return Ok(());
    };
    let Some(tree) = parse(lang, src) else {
        return Ok(());
    };
    let root = tree.root_node();
    match fw {
        "express" => {
            for n in walk(root) {
                if let Some((name, h)) = express(n, src) {
                    candidate(out, site(fw, path, lang, src, n, name), Some(h), src)?
                }
            }
        }
        "react" => {
            for n in walk(root) {
                for d in crate::react_routes::declarations(n, src, |n, expected| {
                    text(n, src) == expected
                }) {
                    candidate(
                        out,
                        site(fw, path, lang, src, d.mark, d.path),
                        Some(d.component),
                        src,
                    )?
                }
            }
            if let Some((name, n)) = next_page(path, src, root) {
                candidate(out, site("next-pages", path, lang, src, n, name), None, src)?
            }
        }
        "nestjs" => {
            for d in nest::sites(root, src, None) {
                candidate(
                    out,
                    site(fw, path, lang, src, d.mark, d.label),
                    Some(d.member),
                    src,
                )?
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn lexical_controller(src: &str) -> bool {
    parse("typescript", src).is_some_and(|t| {
        walk(t.root_node())
            .filter(|n| n.kind() == "class_declaration" || n.kind() == "export_statement")
            .any(|n| {
                kids(n).filter(|v| v.kind() == "decorator").any(|v| {
                    kids(v)
                        .next()
                        .and_then(|v| v.child_by_field_name("function"))
                        .is_some_and(|v| v.kind() == "identifier" && text(v, src) == "Controller")
                })
            })
    })
}
