// Copyright 2026 Google LLC; native, non-executing CFML/CFScript/CFQuery extraction.
use super::*;
mod binding;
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
/// None means absent; Some(None) means present but not an unambiguous literal.
fn literal_attr<'s>(n: Ast<'_>, src: &'s str, key: &str) -> Option<Option<&'s str>> {
    let mut cursor = n.walk();
    let mut hits = n.named_children(&mut cursor).filter_map(|x| {
        let x = if x.kind() == "cf_tag_attributes" {
            x.named_child(0)?
        } else {
            x
        };
        (matches!(x.kind(), "component_attribute" | "cf_attribute")
            && text(x.named_child(0)?, src).eq_ignore_ascii_case(key))
        .then_some(x)
    });
    let x = hits.next()?;
    if hits.next().is_some() {
        return Some(None);
    }
    let Some(value) = x.named_child(1) else {
        return Some(None);
    };
    let raw = text(value, src);
    let s = match raw.as_bytes().first() {
        Some(q @ (b'"' | b'\'')) if raw.len() > 1 && raw.as_bytes().last() == Some(q) => {
            &raw[1..raw.len() - 1]
        }
        _ => raw,
    };
    Some((!s.is_empty() && !s.contains(['#', '"', '\''])).then_some(s))
}
fn attr<'s>(n: Ast<'_>, src: &'s str, key: &str) -> Option<&'s str> {
    literal_attr(n, src, key).flatten()
}
fn identifier(s: &str) -> bool {
    let mut b = s.bytes();
    b.next()
        .is_some_and(|x| x.is_ascii_alphabetic() || x == b'_')
        && b.all(|x| x.is_ascii_alphanumeric() || x == b'_')
}
fn path_name(s: &str) -> bool {
    s.len() <= 512 && s.split('.').all(identifier)
}
fn visibility(w: &mut Writer<'_>, id: &str, access: Option<&str>) {
    if let Some(v) = access
        .map(str::to_ascii_lowercase)
        .filter(|s| matches!(s.as_str(), "private" | "public" | "package" | "remote"))
    {
        w.stored(id).metadata["visibility"] = v.into()
    }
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
fn inherit(w: &mut Writer<'_>, n: Ast<'_>, src: &str, id: &str, base: usize) {
    if let Some(v) = attr(n, src, "extends").filter(|s| !s.is_empty()) {
        w.reference(
            id,
            v,
            "extends",
            base + (v.as_ptr() as usize - src.as_ptr() as usize),
        )
    }
    if let Some(v) = attr(n, src, "implements") {
        for x in v.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            w.reference(
                id,
                x,
                "implements",
                base + (x.as_ptr() as usize - src.as_ptr() as usize),
            )
        }
    }
}
fn basename<'s>(w: &Writer<'s>) -> &'s str {
    Path::new(w.path)
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or(w.path)
}
pub(super) fn build(w: &mut Writer<'_>, canonical: bool) -> Result<(), ExtractError> {
    let file = w.root(false);
    let raw = w.src;
    let stem = basename(w);
    let mut component_name = stem;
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
            canonical,
            None,
        );
    }
    let tr = tree("cfml", raw)?;
    let top = tr.root_node();
    if top.has_error() {
        w.stored(&file).metadata["cfIncomplete"] = true.into();
    }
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
            component_name = attr(n, raw, "name")
                .filter(|s| identifier(s))
                .unwrap_or(stem);
            let id = w.child(
                &file,
                "class",
                component_name,
                component_name,
                format!("{}::{component_name}", w.path),
                n.start_byte()..end,
            );
            inherit(w, n, raw, &id, 0);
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
                    if let Some(name) = attr(x, raw, "name").filter(|s| identifier(s)) {
                        let kind = if class.as_ref() == Some(&id) && x.parent() == Some(top) {
                            "method"
                        } else {
                            "function"
                        };
                        let parent = if class.as_ref() == Some(&id) {
                            component_name
                        } else {
                            w.path
                        };
                        id = w.child(
                            &id,
                            kind,
                            name,
                            name,
                            format!("{parent}::{name}"),
                            x.byte_range(),
                        );
                        if let Some(access) = literal_attr(x, raw, "access") {
                            visibility(w, &id, access);
                            if w.stored(&id).metadata["visibility"].is_null() {
                                w.stored(&id).metadata["cfAccessUnproven"] = true.into();
                            }
                        }
                        if let Some(ty) = attr(x, raw, "returntype").filter(|s| path_name(s)) {
                            w.stored(&id).metadata["returnType"] = ty.into();
                        }
                    } else {
                        // No actual callable owner for this subtree.
                        continue;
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
                        class
                            .as_ref()
                            .filter(|c| {
                                **c == id && x.parent().and_then(|tag| tag.parent()) == Some(top)
                            })
                            .map(|_| component_name),
                        l,
                        text(x, raw),
                        x.start_byte(),
                        canonical,
                        binding::tag_argument(x, raw),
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
    canonical: bool,
    tag: Option<(&str, &str)>,
) -> Result<(), ExtractError> {
    let whole_component_script = canonical
        && base == 0
        && lang == "cfscript"
        && w.lang == "cfml"
        && Path::new(w.path)
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("cfc"));
    let parsed = if whole_component_script {
        binding::import_header_for_parser(src)
    } else {
        std::borrow::Cow::Borrowed(src)
    };
    let tr = tree(lang, &parsed)?;
    let imports = if whole_component_script {
        binding::named_imports(tr.root_node(), src)
    } else {
        binding::NamedImports::Absent
    };
    let ordinary_factory_component =
        whole_component_script && binding::ordinary_component(tr.root_node()).is_some();
    let factory_allowed =
        ordinary_factory_component && binding::factory_authority(tr.root_node(), src);
    if tr.root_node().has_error() {
        let file = w.g.nodes[0].id.clone();
        w.stored(&file).metadata["cfIncomplete"] = true.into();
    }
    let mut pending = vec![(
        tr.root_node(),
        owner.to_string(),
        component.map(str::to_owned),
    )];
    while let Some((n, mut id, mut class)) = pending.pop() {
        let span = base + n.start_byte()..base + n.end_byte();
        match n.kind() {
            "import_statement" if n.parent().is_some_and(|p| p.kind() == "program") => {
                if let Some(v) = n.child_by_field_name("source") {
                    let path = text(v, src);
                    if path_name(path) {
                        w.child(&id, "import", path, path, path.into(), span.clone());
                    }
                }
            }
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
                inherit(w, n, src, &id, base);
            }
            "function_declaration" | "method_definition" => {
                if let Some(k) = n.child_by_field_name("name") {
                    let name = text(k, src);
                    let kind = if class.is_some()
                        && n.parent()
                            .is_some_and(|p| matches!(p.kind(), "program" | "component_body"))
                    {
                        "method"
                    } else {
                        "function"
                    };
                    let q = class
                        .as_ref()
                        .map(|x| format!("{x}::{name}"))
                        .unwrap_or_else(|| name.to_string());
                    id = w.child(&id, kind, name, name, q, span.clone());
                    class = None;
                    let mut cursor = n.walk();
                    let access = n
                        .named_children(&mut cursor)
                        .find(|c| c.kind() == "access_type")
                        .map(|c| text(c, src));
                    visibility(w, &id, access);
                    if let Some(params) = n.child_by_field_name("parameters") {
                        w.stored(&id).signature = Some(text(params, src).to_string())
                    }
                    if ordinary_factory_component && kind == "method" {
                        if let Some(arity) = binding::factory_target_arity(n, src) {
                            w.stored(&id).metadata["cfFactoryArity"] = arity.into();
                        }
                    }
                }
            }
            "call_expression" => {
                if let Some(target) = n.child_by_field_name("function") {
                    let name = text(target, src).trim();
                    if re!(r"^[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*$").is_match(name) {
                        let before = w.g.references.len();
                        w.reference(&id, name, "calls", base + target.start_byte());
                        if canonical && w.g.references.len() != before {
                            if let Some(evidence) = binding::type_for(n, src, tag, factory_allowed)
                            {
                                if let Some(candidate) = imports.candidate(evidence, n) {
                                    w.g.references[before].candidates.push(candidate);
                                }
                            }
                        }
                    } else if let Some(prop) = target.child_by_field_name("property") {
                        let before = w.g.references.len();
                        w.reference(&id, text(prop, src), "calls", base + prop.start_byte());
                        if canonical && w.g.references.len() != before {
                            // The raw grammar exposed the final property of a chain; it
                            // is not a same-file free call to this unqualified name.
                            w.g.references[before]
                                .candidates
                                .push("cfml-unbound-member".into());
                        }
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
