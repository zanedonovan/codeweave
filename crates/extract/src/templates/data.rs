// Copyright 2026 Google LLC; MIT, adapted from Liquid, MyBatis, Spring and Play extractors.
use super::*;
pub(super) fn build(w: &mut Writer<'_>, canonical: bool) {
    match w.lang {
        "xml" => xml(w),
        "liquid" => liquid(w, canonical),
        "yaml" | "properties" => config(w),
        _ => {}
    }
}
fn xml_boundary(mut s: &str, preamble: bool) -> bool {
    s = s.trim_start_matches('\u{feff}');
    loop {
        s = s.trim_start();
        if s.is_empty() {
            return true;
        }
        if let Some(comment) = s.strip_prefix("<!--") {
            let Some((body, tail)) = comment.split_once("-->") else {
                return false;
            };
            if body.contains("--") {
                return false;
            }
            s = tail;
            continue;
        }
        if preamble && s.starts_with("<?xml ") {
            let Some((head, tail)) = s[1..].split_once("?>") else {
                return false;
            };
            if head.contains('<') {
                return false;
            }
            s = tail;
            continue;
        }
        if preamble && s.starts_with("<!DOCTYPE mapper ") {
            let Some((head, tail)) = s[1..].split_once('>') else {
                return false;
            };
            if head.contains(['[', '<']) {
                return false;
            }
            s = tail;
            continue;
        }
        return false;
    }
}
fn quoted_attrs(raw: &str) -> bool {
    let mut rest = raw.trim().trim_end_matches('/').trim_end();
    let mut seen = std::collections::BTreeSet::new();
    while !rest.is_empty() {
        let n = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || b":._-".contains(b))
            .count();
        if n == 0 || !seen.insert(&rest[..n]) {
            return false;
        }
        rest = rest[n..].trim_start();
        let Some(value) = rest.strip_prefix('=') else {
            return false;
        };
        rest = value.trim_start();
        let Some(q) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) else {
            return false;
        };
        let Some((value, remaining)) = rest[1..].split_once(q) else {
            return false;
        };
        if value.contains('<')
            || !remaining.is_empty() && !remaining.starts_with(char::is_whitespace)
        {
            return false;
        }
        rest = remaining.trim_start();
    }
    true
}
/// Verify one balanced, unprefixed mapper root. No entity is expanded, no
/// external DTD is fetched, and arbitrary XML wrapping a mapper is not a mapper.
pub fn mybatis_mapper_namespace(src: &str) -> Option<&str> {
    if !src.contains("<mapper") || src.contains("<!ENTITY") {
        return None;
    }
    let markup = lex::scan(src, 0);
    let mut tags = markup.tags.into_iter();
    let root = tags.next()?;
    if root.name != "mapper" || root.closing || root.empty {
        return None;
    }
    if !xml_boundary(&src[..root.span.start], true) || !quoted_attrs(root.attrs) {
        return None;
    }
    let mut end = root.span.end;
    let mut attrs = root.attributes().filter(|(k, _)| *k == "namespace");
    let (_, name) = attrs.next()?;
    if attrs.next().is_some() || name.is_empty() {
        return None;
    }
    let mut stack = vec![root.name];
    for tag in tags {
        end = tag.span.end;
        if !quoted_attrs(tag.attrs)
            || tag.attributes().any(|(k, _)| {
                ["databaseId", "id", "refid"]
                    .iter()
                    .any(|a| k.eq_ignore_ascii_case(a) && k != *a)
            })
        {
            return None;
        }
        if stack.is_empty() {
            return None;
        }
        if !tag.closing
            && matches!(tag.name, "select" | "insert" | "update" | "delete" | "sql")
            && stack.len() != 1
        {
            return None;
        }
        if tag.closing {
            if stack.pop() != Some(tag.name) {
                return None;
            }
        } else if !tag.empty {
            if stack.len() >= 256 {
                return None;
            }
            stack.push(tag.name)
        }
    }
    (stack.is_empty() && xml_boundary(&src[end..], false)).then_some(name)
}
// Keep only portable literal provider names; framework property expressions and arbitrary
// text stay unknown, never treated as the default selector or copied into graph outputs.
fn literal_database_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}
fn mapper_identifier(s: &str) -> bool {
    s.split('.').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    })
}
struct XmlStatement<'a> {
    op: lex::Tag<'a>,
    name: String,
    qualified: String,
    includes: Vec<(String, usize)>,
}
impl XmlStatement<'_> {
    fn finish(self, w: &mut Writer<'_>, file: &str, end: usize, mapper: bool) {
        let Self {
            op,
            name,
            qualified: q,
            includes: inc,
        } = self;
        let id = cg_kernel::node_id(w.path, "method", &q, w.u16off(op.span.start) as u32);
        let node = w.node("method", &name, q, id, op.span.start..end);
        let mut sig = if op.name == "sql" {
            "<sql>".into()
        } else {
            op.name.to_uppercase()
        };
        if op.name != "sql" {
            for (a, k) in [
                ("parameterType", "param"),
                ("resultType", "result"),
                ("databaseId", "databaseId"),
            ] {
                if let Some(v) = op.attr(a) {
                    let v = if mapper && a == "databaseId" && !literal_database_id(v) {
                        "?"
                    } else {
                        v
                    };
                    sig.push_str(&format!(" {k}={v}"))
                }
            }
        }
        let stored = w.stored(&node);
        stored.signature = Some(sig);
        if mapper {
            if let Some((_, db)) = op.attributes().find(|(k, _)| *k == "databaseId") {
                // Only literal, bounded provider names are exposed. A malformed
                // or substituted selector is marked unknown, never treated as default.
                stored.metadata["mybatisDatabaseId"] = if literal_database_id(db) {
                    db.into()
                } else {
                    false.into()
                };
            }
        }
        // Do not retain arbitrary SQL bodies or literals as default node metadata.
        w.contains(file, &node);
        for (target, at) in inc {
            w.reference(&node, &target, "references", at)
        }
    }
}
fn xml(w: &mut Writer<'_>) {
    let file = w.root(false);
    let markup = lex::scan(w.src, 0);
    let mut tags = markup.tags.into_iter();
    let Some(root) = tags.find(|t| {
        !t.closing
            && (t.name == "sqlMap"
                || (t.name == "mapper" && t.attr("namespace").is_some_and(|s| !s.is_empty())))
    }) else {
        return;
    };
    if root.empty {
        return;
    }
    let ns = root.attr("namespace").unwrap_or("");
    let mut current: Option<XmlStatement<'_>> = None;
    for t in tags {
        if t.closing && t.name == root.name {
            break;
        }
        if let Some(stmt) = &mut current {
            if t.closing && t.name == stmt.op.name {
                current
                    .take()
                    .unwrap()
                    .finish(w, &file, t.span.end, root.name == "mapper");
            } else if !t.closing && t.name == "include" {
                if let Some(to) = t
                    .attr("refid")
                    .filter(|to| root.name != "mapper" || mapper_identifier(to))
                {
                    let target = if to.contains('.') {
                        to.replace('.', "::")
                    } else if ns.is_empty() {
                        to.to_string()
                    } else {
                        format!("{ns}::{to}")
                    };
                    stmt.includes.push((target, t.span.start));
                }
            }
            continue;
        }
        let stmt = matches!(t.name, "select" | "insert" | "update" | "delete" | "sql")
            || (root.name == "sqlMap" && matches!(t.name, "statement" | "procedure"));
        if t.closing || !stmt || (t.empty && root.name != "mapper") {
            continue;
        }
        if let Some(id) = t.attr("id").filter(|s| !s.is_empty()) {
            let (q, name) = if !ns.is_empty() {
                (format!("{ns}::{id}"), id.to_owned())
            } else if let Some((p, n)) = id.rsplit_once('.') {
                (format!("{p}::{n}"), n.into())
            } else {
                (id.to_string(), id.to_string())
            };
            let end = t.span.end;
            let empty = t.empty;
            let item = XmlStatement {
                op: t,
                name,
                qualified: q,
                includes: vec![],
            };
            if empty {
                item.finish(w, &file, end, root.name == "mapper");
            } else {
                current = Some(item);
            }
        }
    }
}
fn liquid(w: &mut Writer<'_>, canonical: bool) {
    let file = w.root(false);
    let src = w.src;
    if w.path.to_ascii_lowercase().ends_with(".json") {
        if canonical {
            super::theme_sections::write(w, &file);
            return;
        }
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(src) {
            if let Some(sections) = v["sections"].as_object() {
                for obj in sections.values() {
                    if let Some(n) = obj["type"].as_str() {
                        w.reference(&file, &format!("sections/{n}.liquid"), "references", 0)
                    }
                }
            }
        }
        return;
    }
    let mut at = 0;
    while let Some(a) = src[at..].find("{%") {
        let start = at + a;
        let Some(end) = src[start + 2..].find("%}") else {
            break;
        };
        let stop = start + 2 + end + 2;
        at = stop;
        let inside = src[start + 2..stop - 2].trim_matches('-').trim();
        let key = inside.split_whitespace().next().unwrap_or("");
        if matches!(key, "raw" | "comment" | "schema") {
            let close = match key {
                "raw" => "endraw",
                "comment" => "endcomment",
                _ => "endschema",
            };
            let mut j = at;
            let mut closed = None;
            while let Some(next) = src[j..].find("{%") {
                let i = j + next;
                let Some(rel) = src[i + 2..].find("%}") else {
                    break;
                };
                j = i + 2 + rel + 2;
                if src[i + 2..j - 2].trim_matches('-').trim() == close {
                    closed = Some((i, j));
                    break;
                }
            }
            let Some((lim, after)) = closed else { break };
            at = after;
            if key == "schema" {
                let schema =
                    serde_json::from_str::<serde_json::Value>(&src[stop..lim]).unwrap_or_default();
                let label = &schema["name"];
                let name = label
                    .as_str()
                    .or_else(|| label.get("en").and_then(|v| v.as_str()))
                    .or_else(|| label.as_object()?.values().find_map(|v| v.as_str()))
                    .filter(|v| !v.is_empty())
                    .unwrap_or("schema");
                let tag = format!("schema:{name}");
                w.child(
                    &file,
                    "constant",
                    name,
                    &tag,
                    format!("{}::{tag}", w.path),
                    start..after,
                );
            }
        } else if matches!(key, "render" | "include" | "section") {
            let operand = inside[key.len()..].trim_start();
            let Some(delim) = operand.chars().next().filter(|x| matches!(x, '\'' | '"')) else {
                continue;
            };
            let Some((name, _)) = operand[1..].split_once(delim) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let id = w.child(
                &file,
                "import",
                name,
                name,
                format!("{}::import:{name}", w.path),
                start..stop,
            );
            // Match the source witness through the literal's closing quote,
            // not the rest of the tag (which may contain unrelated values).
            let end = operand.as_ptr() as usize - src.as_ptr() as usize + name.len() + 2;
            if end - start <= 512 {
                w.stored(&id).signature = Some(src[start..end].to_owned());
            }
            let name_key = format!("{key}:{name}");
            w.child(
                &file,
                "component",
                name,
                &name_key,
                format!("{}::{name_key}", w.path),
                start..stop,
            );
            let folder = if key == "section" {
                "sections"
            } else {
                "snippets"
            };
            w.reference(
                &file,
                &format!("{folder}/{name}.liquid"),
                "references",
                start,
            )
        } else if key == "assign" {
            if let Some(c) = re!(r"^assign\s+(\w+)\s*=").captures(inside) {
                let name = &c[1];
                w.child(
                    &file,
                    "variable",
                    name,
                    name,
                    format!("{}::{name}", w.path),
                    start..stop,
                );
            }
        }
    }
}
fn config(w: &mut Writer<'_>) {
    if w.path.ends_with(".routing.yml") {
        super::drupal::extract(w);
        return;
    }
    if is_play_routes(w.path) {
        play(w);
        return;
    }
    let name = Path::new(w.path)
        .file_name()
        .and_then(|x| x.to_str())
        .unwrap_or("");
    if !re!(r"(?i)^(application|bootstrap)(-[^.]+)?\.(yml|yaml|properties)$").is_match(name) {
        return;
    }
    super::config_keys::extract(w)
}
fn play(w: &mut Writer<'_>) {
    let mut at = 0;
    for ln in w.src.split_inclusive('\n') {
        let start = at;
        at += ln.len();
        let Some(c) =
            re!(r"^\s*(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)\s+(\S+)\s+([A-Za-z_][\w.]*)")
                .captures(ln)
        else {
            continue;
        };
        let mut seg = c[3].rsplit('.');
        let Some(method) = seg.next() else { continue };
        let Some(owner) = seg.next() else { continue };
        let n = format!("{} {}", &c[1], &c[2]);
        let id = cg_kernel::node_id(w.path, "route", &n, w.pos(start).0);
        let id = w.node(
            "route",
            &n,
            format!("{}::{}:{}", w.path, &c[1], &c[2]),
            id,
            start..start + ln.trim_end_matches(['\n', '\r']).len(),
        );
        w.reference(
            &id,
            &format!("{owner}.{method}"),
            "references",
            start + c.get(3).unwrap().start(),
        );
    }
}
