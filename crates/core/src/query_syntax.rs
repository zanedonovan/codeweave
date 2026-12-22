//! Shared query grammar for native graph search. Compatibility reference: MIT-licensed
//! `src/search/query-parser.ts` at SpannerCG 0be8aa4; no server or JS runtime required.
use serde::Serialize;

const KINDS: &[&str] = &[
    "file",
    "module",
    "class",
    "struct",
    "interface",
    "trait",
    "protocol",
    "function",
    "method",
    "property",
    "field",
    "variable",
    "constant",
    "enum",
    "enum_member",
    "type_alias",
    "namespace",
    "parameter",
    "import",
    "export",
    "route",
    "component",
];
const LANGS: &[&str] = &[
    "typescript",
    "javascript",
    "tsx",
    "jsx",
    "arkts",
    "python",
    "go",
    "rust",
    "java",
    "c",
    "cpp",
    "csharp",
    "razor",
    "php",
    "ruby",
    "swift",
    "kotlin",
    "dart",
    "svelte",
    "vue",
    "astro",
    "liquid",
    "pascal",
    "scala",
    "lua",
    "luau",
    "objc",
    "r",
    "solidity",
    "nix",
    "yaml",
    "twig",
    "xml",
    "properties",
    "cfml",
    "cfscript",
    "cfquery",
    "cobol",
    "vbnet",
    "erlang",
    "terraform",
    "unknown",
];

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParsedQuery {
    pub text: String,
    pub kinds: Vec<String>,
    pub languages: Vec<String>,
    pub path_filters: Vec<String>,
    pub name_filters: Vec<String>,
}

fn whitespace(c: char) -> bool {
    // ECMAScript whitespace includes BOM, but not the Unicode C1 "next line".
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

/// Whitespace splits tokens only outside quotes. Retain the original bytes so
/// unknown field values and unterminated quotes remain searchable literal text.
fn tokens(s: &str) -> impl Iterator<Item = &str> {
    let mut quoted = false;
    s.split(move |c| {
        if c == '"' {
            quoted = !quoted;
        }
        !quoted && whitespace(c)
    })
    .filter(|s| !s.is_empty())
}

pub fn parse_query(s: &str) -> ParsedQuery {
    parse_with_kinds(s, &[])
}

/// Native-only declarations remain expressible without changing the original grammar probe.
pub(crate) fn parse_native_query(s: &str) -> ParsedQuery {
    parse_with_kinds(s, &["native_registration_site"])
}

fn parse_with_kinds(s: &str, native_kinds: &[&str]) -> ParsedQuery {
    let mut out = ParsedQuery::default();
    for token in tokens(s) {
        if let Some((key, raw)) = token.split_once(':') {
            let val = raw
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(raw);
            if !val.is_empty() {
                let key = key.to_ascii_lowercase();
                match key.as_str() {
                    "kind" if KINDS.contains(&val) || native_kinds.contains(&val) => {
                        out.kinds.push(val.into());
                        continue;
                    }
                    "lang" | "language" if LANGS.contains(&val.to_ascii_lowercase().as_str()) => {
                        out.languages.push(val.to_ascii_lowercase());
                        continue;
                    }
                    "path" => {
                        out.path_filters.push(val.into());
                        continue;
                    }
                    "name" => {
                        out.name_filters.push(val.into());
                        continue;
                    }
                    _ => {}
                }
            }
        }
        if !out.text.is_empty() {
            out.text.push(' ');
        }
        out.text.push_str(token);
    }
    out.text
        .truncate(out.text.trim_end_matches(whitespace).len());
    out
}

/// Case-sensitive Levenshtein on UTF-16 code units (transposing costs two).
/// Only compute the band touching the budget, saturating all larger answers.
pub fn bounded_edit_distance(a: &str, b: &str, budget: usize) -> usize {
    if a == b {
        return 0;
    }
    let fail = budget.saturating_add(1);
    let (a_len, b_len) = (a.encode_utf16().count(), b.encode_utf16().count());
    if a_len.abs_diff(b_len) > budget {
        return fail;
    }
    if a_len == 0 || b_len == 0 {
        return a_len.max(b_len);
    }
    let (long, short) = if a_len >= b_len { (a, b) } else { (b, a) };
    let b: Vec<_> = short.encode_utf16().collect();
    let mut prev: Vec<_> = (0..=b.len()).map(|x| x.min(fail)).collect();
    let mut curr = vec![fail; b.len() + 1];
    for (ix, c) in long.encode_utf16().enumerate() {
        let i = ix + 1;
        let lo = i.saturating_sub(budget).max(1);
        let hi = i.saturating_add(budget).min(b.len());
        curr[lo - 1] = if lo == 1 { i.min(fail) } else { fail };
        let mut min = curr[lo - 1];
        for j in lo..=hi {
            curr[j] = (prev[j - 1] + usize::from(c != b[j - 1]))
                .min(curr[j - 1].min(prev[j]) + 1)
                .min(fail);
            min = min.min(curr[j]);
        }
        if min > budget {
            return fail;
        }
        if hi < b.len() {
            curr[hi + 1] = fail;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

fn ident(s: &str) -> bool {
    let mut ch = s.bytes();
    ch.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && ch.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'@'))
}

fn normalize_token(s: &str) -> String {
    let core = s.rsplit_once('/').and_then(|(first, arity)| {
        ((1..=3).contains(&arity.len()) && arity.bytes().all(|c| c.is_ascii_digit()))
            .then_some(first)
    });
    let head = core.unwrap_or(s);
    if let Some((module, name)) = head.split_once(':') {
        if ["kind", "lang", "language", "path", "name"]
            .iter()
            .any(|key| module.eq_ignore_ascii_case(key))
        {
            return s.into();
        }
        if ident(module) && !module.as_bytes()[0].is_ascii_uppercase() && ident(name) {
            return format!("{module}.{name}");
        }
    } else if ident(head) {
        return head.into();
    }
    s.into()
}

/// Normalize only whole unquoted identifier tokens. Preserves whitespace and field
/// values verbatim (in particular, paths ending in digits). Does not infer arity.
pub fn normalize_query_spelling(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    for tok in tokens(s) {
        let trimmed = rest.trim_start_matches(whitespace);
        out.push_str(&rest[..rest.len() - trimmed.len()]);
        out.push_str(&normalize_token(tok));
        rest = &trimmed[tok.len()..];
    }
    out.push_str(rest);
    out
}
