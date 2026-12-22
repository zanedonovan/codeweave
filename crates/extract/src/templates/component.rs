// Copyright 2026 Google LLC; Rust port of SFC, Astro and Razor extractors (MIT).
use super::*;
use lex::{close_brace, quoted_or_comment, scan};

/// Native JS/TS module bodies in a mixed-language component. Returned byte
/// ranges index the original source. External scripts and inert data are not modules.
pub fn embedded_modules(source: &str, language: &str) -> Vec<(&'static str, Range<usize>)> {
    module_ranges(source, language, false)
}
/// Only modules whose import bindings are visible by default in template markup.
/// Vue Options API registration needs distinct evidence and is not inferred here.
pub fn embedded_component_bindings(
    source: &str,
    language: &str,
) -> Vec<(&'static str, Range<usize>)> {
    module_ranges(source, language, true)
}
fn module_ranges(
    source: &str,
    language: &str,
    binding_only: bool,
) -> Vec<(&'static str, Range<usize>)> {
    if !matches!(language, "vue" | "svelte" | "astro") {
        return vec![];
    }
    let front = (language == "astro").then(|| frontmatter(source)).flatten();
    let mut out = vec![];
    let skip = if let Some((r, end)) = front {
        out.push(("typescript", r));
        end
    } else {
        0
    };
    if binding_only && language == "astro" {
        return out;
    }
    let tags = scan(source, skip).tags;
    for pair in tags.windows(2) {
        let t = &pair[0];
        let close = &pair[1];
        if binding_only
            && ((language == "vue" && t.attr("setup").is_none())
                || (language == "svelte"
                    && (t.attr("module").is_some() || t.attr("context") == Some("module"))))
        {
            continue;
        }
        if let Some(l) = script_language(t, language) {
            if close.closing && close.name.eq_ignore_ascii_case(t.name) {
                out.push((l, t.span.end..close.span.start))
            }
        }
    }
    out
}
fn script_language(t: &lex::Tag<'_>, language: &str) -> Option<&'static str> {
    if t.closing
        || t.empty
        || !t.name.eq_ignore_ascii_case("script")
        || language == "razor"
        || t.attr("src").is_some()
    {
        return None;
    }
    if t.attr("type").is_some_and(|s| {
        !matches!(
            s,
            "" | "module" | "text/javascript" | "application/javascript" | "text/typescript"
        )
    }) {
        return None;
    }
    match t.attr("lang") {
        Some("ts" | "typescript") => Some("typescript"),
        None | Some("js" | "javascript") => Some(if language == "astro" {
            "typescript"
        } else {
            "javascript"
        }),
        _ => None,
    }
}
pub(super) fn build(w: &mut Writer<'_>, canonical: bool) -> Result<(), ExtractError> {
    let id = w.root(true);
    let s = w.src;
    let mut skip = 0;
    if w.lang == "astro" {
        if let Some((body, end)) = frontmatter(s) {
            w.embed(&id, "typescript", body, canonical)?;
            skip = end
        }
    }
    let markup = scan(s, skip);
    let mut excluded = markup.opaque;
    for (i, t) in markup.tags.iter().enumerate() {
        if t.closing {
            continue;
        }
        if t.name.eq_ignore_ascii_case("script") || t.name.eq_ignore_ascii_case("style") {
            if t.empty {
                continue;
            }
            // Raw-text scanner emits precisely one matching close; missing end is not a script.
            let close = markup
                .tags
                .get(i + 1)
                .filter(|c| c.closing && c.name.eq_ignore_ascii_case(t.name));
            if let Some(c) = close {
                excluded.push(t.span.start..c.span.end);
                if let Some(script) = script_language(t, w.lang) {
                    w.embed(&id, script, t.span.end..c.span.start, canonical)?;
                }
            } else {
                excluded.push(t.span.start..s.len())
            }
            continue;
        }
        let name = if w.lang == "vue" && t.name.contains('-') {
            t.name
                .split('-')
                .filter(|x| !x.is_empty())
                .map(|x| {
                    let mut it = x.chars();
                    format!("{}{}", it.next().unwrap().to_ascii_uppercase(), it.as_str())
                })
                .collect::<String>()
        } else {
            t.name.to_string()
        };
        let tag_is_component = name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            && !builtin(w.lang, &name)
            && (w.lang != "razor"
                || Path::new(w.path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("razor")));
        if tag_is_component {
            w.reference(&id, &name, "references", t.span.start + 1);
            if w.lang == "razor" {
                for (key, value) in t.attributes() {
                    if key
                        .strip_prefix('T')
                        .is_some_and(|rest| rest.bytes().all(|b| b.is_ascii_alphabetic()))
                        && re!(r"^[A-Za-z_][A-Za-z0-9_.]*$").is_match(value)
                    {
                        type_names(w, &id, value, t.span.start);
                    }
                }
            }
        }
    }
    excluded.sort_by_key(|r| r.start);
    let mut at = skip;
    let mut active = vec![];
    for r in excluded {
        if at < r.start {
            active.push(at..r.start)
        }
        at = at.max(r.end)
    }
    if at < s.len() {
        active.push(at..s.len())
    }
    for r in active {
        match w.lang {
            "svelte" | "astro" => calls(w, &id, r),
            "razor" => razor(w, &id, r, canonical)?,
            _ => {}
        }
    }
    Ok(())
}
fn frontmatter(s: &str) -> Option<(Range<usize>, usize)> {
    let mut start = None;
    let mut pos = 0;
    for ln in s.split_inclusive('\n') {
        let next = pos + ln.len();
        if let Some(open) = start {
            if ln.trim() == "---" {
                return Some((open..pos, next));
            }
        } else if ln.trim() == "---" {
            start = Some(next)
        } else if !ln.trim().is_empty() {
            return None;
        }
        pos = next;
    }
    None
}
fn builtin(lang: &str, n: &str) -> bool {
    match lang {
        "vue" => matches!(
            n,
            "Transition"
                | "TransitionGroup"
                | "KeepAlive"
                | "Suspense"
                | "Teleport"
                | "Component"
                | "Slot"
        ),
        "astro" => matches!(n, "Fragment" | "Code" | "Debug"),
        "razor" => matches!(
            n,
            "Router"
                | "Found"
                | "NotFound"
                | "RouteView"
                | "AuthorizeRouteView"
                | "LayoutView"
                | "CascadingValue"
                | "CascadingAuthenticationState"
                | "AuthorizeView"
                | "Authorized"
                | "NotAuthorized"
                | "Authorizing"
                | "EditForm"
                | "DataAnnotationsValidator"
                | "ValidationSummary"
                | "ValidationMessage"
                | "InputText"
                | "InputNumber"
                | "InputCheckbox"
                | "InputSelect"
                | "InputDate"
                | "InputTextArea"
                | "InputRadio"
                | "InputRadioGroup"
                | "InputFile"
                | "PageTitle"
                | "HeadContent"
                | "HeadOutlet"
                | "Virtualize"
                | "DynamicComponent"
                | "ErrorBoundary"
                | "SectionContent"
                | "SectionOutlet"
                | "FocusOnNavigate"
                | "NavLink"
                | "Microsoft"
        ),
        _ => false,
    }
}
fn scan_calls(w: &mut Writer<'_>, from: &str, r: Range<usize>) {
    let s = &w.src[r.clone()];
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if let Some(next) = quoted_or_comment(b, i) {
            i = next;
            continue;
        }
        if !b[i].is_ascii_alphabetic() && !b"_$".contains(&b[i]) {
            i += 1;
            continue;
        }
        let a = i;
        i += 1;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b"_$.".contains(&b[i])) {
            i += 1
        }
        let name = &s[a..i];
        let mut k = i;
        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1
        }
        if b.get(k) == Some(&b'(')
            && !matches!(
                name,
                "if" | "else" | "await" | "each" | "function" | "switch" | "new" | "return"
            )
            && !(w.lang == "svelte"
                && matches!(
                    name,
                    "$state"
                        | "$state.raw"
                        | "$state.snapshot"
                        | "$derived"
                        | "$derived.by"
                        | "$effect"
                        | "$effect.pre"
                        | "$effect.tracking"
                        | "$effect.root"
                        | "$props"
                        | "$bindable"
                        | "$inspect"
                        | "$host"
                ))
        {
            w.reference(from, name, "calls", r.start + a)
        }
    }
}
fn calls(w: &mut Writer<'_>, from: &str, r: Range<usize>) {
    let s = &w.src[r.clone()];
    let b = s.as_bytes();
    let mut at = 0;
    while let Some(off) = s[at..].find('{') {
        let open = at + off;
        let Some(close) = close_brace(b, open) else {
            break;
        };
        let prefix = b.get(open + 1).copied();
        if !(prefix == Some(b'/')
            || (w.lang == "svelte" && prefix.is_some_and(|x| b"#:@".contains(&x))))
        {
            scan_calls(w, from, r.start + open + 1..r.start + close)
        }
        at = close + 1;
    }
}
fn type_names(w: &mut Writer<'_>, id: &str, ty: &str, at: usize) {
    for item in re!(r"[A-Za-z_][\w.]*").find_iter(ty) {
        let n = item.as_str().rsplit('.').next().unwrap();
        if n.as_bytes()[0].is_ascii_uppercase() {
            w.reference(id, n, "references", at)
        }
    }
}
fn razor(
    w: &mut Writer<'_>,
    id: &str,
    r: Range<usize>,
    canonical: bool,
) -> Result<(), ExtractError> {
    let src = &w.src[r.clone()];
    for c in re!(r"(?m)^[ \t]*@(model|inherits|inject)\s+([A-Za-z_][\w.]*(?:\s*<[^>\n]+>)?)")
        .captures_iter(src)
    {
        type_names(w, id, &c[2], r.start + c.get(2).unwrap().start());
    }
    for c in re!(r"@typeof\(\s*([A-Za-z_][\w.]*)\s*\)").captures_iter(src) {
        type_names(w, id, &c[1], r.start + c.get(1).unwrap().start())
    }
    let mut at = 0;
    let rx = re!(r"@(?:(?:code|functions)\b\s*)?\{");
    while let Some(m) = rx.find_at(src, at) {
        let open = m.end() - 1;
        let Some(end) = close_brace(src.as_bytes(), open) else {
            break;
        };
        let wrapped = format!("class __RazorCode__ {{\n{}\n}}", &src[open + 1..end]);
        let raw = crate::extract_mode(w.path, &wrapped, "csharp", canonical)?;
        let (line, col) = w.pos(r.start + open + 1);
        for mut rr in raw.references {
            if rr.line < 2 {
                continue;
            }
            if rr.line == 2 {
                rr.column += col
            };
            rr.line = rr.line - 2 + line;
            w.g.references.push(Reference {
                from_node_id: id.into(),
                ..rr
            })
        }
        at = end + 1;
    }
    Ok(())
}
