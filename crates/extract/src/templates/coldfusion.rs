// Copyright 2026 Google LLC; native, non-executing CFML/CFScript/CFQuery extraction.
use super::*;
use cg_kernel::ts::{Node as Ast, Parser, Tree};
fn tree(lang: &str, s: &str) -> Result<Tree, ExtractError> {
    let grammar =
        cg_kernel::grammar_for(lang).ok_or_else(|| ExtractError::Unsupported(lang.into()))?;
    let mut p = Parser::new();
    p.set_language(&grammar)
        .map_err(|e| ExtractError::Syntax(e.to_string()))?;
    p.parse(s, None)
        .ok_or_else(|| ExtractError::Syntax(format!("cannot parse {lang}")))
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn attr<'s>(n: Ast<'_>, src: &'s str, key: &str) -> Option<&'s str> {
    let mut cursor = n.walk();
    for x in n.named_children(&mut cursor) {
        let x = if x.kind() == "cf_tag_attributes" {
            x.named_child(0)?
        } else {
            x
        };
        if !matches!(x.kind(), "component_attribute" | "cf_attribute") {
            continue;
        }
        let Some(k) = x.named_child(0) else { continue };
        if !text(k, src).eq_ignore_ascii_case(key) {
            continue;
        }
        if let Some(value) = x.named_child(1) {
            return Some(text(value, src).trim_matches(['"', '\'']));
        }
    }
    None
}
fn bare(mut s: &str) -> bool {
    loop {
        s = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if s.starts_with("//") {
            s = s.split_once('\n').map_or("", |x| x.1)
        } else if s.starts_with("/*") {
            s = s.split_once("*/").map_or("", |x| x.1)
        } else {
            return !s.starts_with('<');
        }
    }
}
fn inherit(w: &mut Writer<'_>, n: Ast<'_>, src: &str, id: &str, at: usize) {
    if let Some(v) = attr(n, src, "extends").filter(|s| !s.is_empty()) {
        w.reference(id, v, "extends", at)
    }
    if let Some(v) = attr(n, src, "implements") {
        for x in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            w.reference(id, x, "implements", at)
        }
    }
}
fn basename<'s>(w: &Writer<'s>) -> &'s str {
    Path::new(w.path)
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or(w.path)
}
pub(super) fn build(w: &mut Writer<'_>) -> Result<(), ExtractError> {
    let file = w.root(false);
    let raw = w.src;
    let stem = basename(w);
    if w.lang == "cfquery" || bare(raw) {
        return script(
            w,
            &file,
            None,
            if w.lang == "cfquery" {
                "cfquery"
            } else {
                "cfscript"
            },
            raw,
            0,
        );
    }
    let tr = tree("cfml", raw)?;
    let top = tr.root_node();
    let mut cursor = top.walk();
    let mut class: Option<String> = None;
    for n in top.named_children(&mut cursor) {
        if n.kind() == "cf_component_open_tag" {
            // Grammar models opener/closer as siblings, not an enclosing node.
            let mut end = n.end_byte();
            let mut sib = n.next_named_sibling();
            while let Some(t) = sib {
                end = t.end_byte();
                if t.kind() == "cf_component_close_tag" {
                    break;
                }
                sib = t.next_named_sibling();
            }
            let id = w.child(
                &file,
                "class",
                stem,
                stem,
                format!("{}::{stem}", w.path),
                n.start_byte()..end,
            );
            inherit(w, n, raw, &id, n.start_byte());
            class = Some(id);
            continue;
        } else if n.kind() == "cf_component_close_tag" {
            class = None;
            continue;
        }
        let owner = class.as_deref().unwrap_or(&file);
        let mut todo = vec![(n, owner.to_string())];
        while let Some((x, mut id)) = todo.pop() {
            match x.kind() {
                "cf_function_tag" => {
                    if let Some(name) = attr(x, raw, "name") {
                        let kind = if class.is_some() {
                            "method"
                        } else {
                            "function"
                        };
                        let parent = if class.is_some() { stem } else { w.path };
                        id = w.child(
                            &id,
                            kind,
                            name,
                            name,
                            format!("{parent}::{name}"),
                            x.byte_range(),
                        );
                    }
                }
                "cf_script_content" | "cf_query_content" => {
                    let l = if x.kind() == "cf_query_content" {
                        "cfquery"
                    } else {
                        "cfscript"
                    };
                    script(
                        w,
                        &id,
                        class.as_ref().map(|_| stem),
                        l,
                        text(x, raw),
                        x.start_byte(),
                    )?;
                    continue;
                }
                _ => {}
            }
            let mut cursor = x.walk();
            let children = x.named_children(&mut cursor).collect::<Vec<_>>();
            todo.extend(children.into_iter().rev().map(|child| (child, id.clone())));
        }
    }
    Ok(())
}
fn script(
    w: &mut Writer<'_>,
    owner: &str,
    component: Option<&str>,
    lang: &str,
    src: &str,
    base: usize,
) -> Result<(), ExtractError> {
    let tr = tree(lang, src)?;
    let mut pending = vec![(
        tr.root_node(),
        owner.to_string(),
        component.map(str::to_owned),
    )];
    while let Some((n, mut id, mut class)) = pending.pop() {
        let span = base + n.start_byte()..base + n.end_byte();
        match n.kind() {
            "component" => {
                let name = basename(w);
                let kind = if text(n, src)
                    .trim_start()
                    .to_ascii_lowercase()
                    .starts_with("interface")
                {
                    "interface"
                } else {
                    "class"
                };
                id = w.child(
                    &id,
                    kind,
                    name,
                    name,
                    format!("{}::{name}", w.path),
                    span.clone(),
                );
                class = Some(name.into());
                inherit(w, n, src, &id, span.start);
            }
            "function_declaration" | "method_definition" => {
                if let Some(k) = n.child_by_field_name("name") {
                    let name = text(k, src);
                    let kind = if class.is_some() {
                        "method"
                    } else {
                        "function"
                    };
                    let q = class
                        .as_ref()
                        .map(|x| format!("{x}::{name}"))
                        .unwrap_or_else(|| name.to_string());
                    id = w.child(&id, kind, name, name, q, span.clone());
                    if let Some(params) = n.child_by_field_name("parameters") {
                        w.stored(&id).signature = Some(text(params, src).to_string())
                    }
                }
            }
            "call_expression" => {
                if let Some(target) = n.child_by_field_name("function") {
                    let name = text(target, src).trim();
                    if re!(r"^[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*$").is_match(name) {
                        w.reference(&id, name, "calls", base + target.start_byte());
                    } else if let Some(prop) = target.child_by_field_name("property") {
                        w.reference(&id, text(prop, src), "calls", base + prop.start_byte())
                    }
                }
            }
            _ => {}
        }
        let mut cursor = n.walk();
        let children = n.named_children(&mut cursor).collect::<Vec<_>>();
        pending.extend(
            children
                .into_iter()
                .rev()
                .map(|child| (child, id.clone(), class.clone())),
        );
    }
    Ok(())
}
