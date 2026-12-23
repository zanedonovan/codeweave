//! Candidate classification for the explicitly invoked local stdin hook. Keywords are
//! not evidence. Tables adapted from MIT SpannerCG src/directory.ts at 0be8aa41;
//! data are compiled locally, never supplied by a repository or a prompt.
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub const MAX_INPUT: usize = 64 * 1024;
const MAX_TOKENS: usize = 16;
struct Patterns {
    exact: Regex,
    stems: Regex,
    substring: Regex,
    identifier: Regex,
    call: Regex,
    member: Regex,
    doc: Regex,
}
fn pattern(table: &str, left: &str, right: &str) -> Regex {
    Regex::new(&format!(
        "(?i){left}(?:{}){right}",
        table.lines().collect::<Vec<_>>().join("|")
    ))
    .expect("checked-in pattern")
}
static RX: LazyLock<Patterns> = LazyLock::new(|| {
    let left = r"(?:^|[^\p{L}\p{N}_])";
    let right = r"(?:$|[^\p{L}\p{N}_])";
    Patterns{
        exact:pattern(include_str!("prompt_intent/words.txt"),left,right),
        stems:pattern(include_str!("prompt_intent/stems.txt"),left,""),
        substring:pattern(include_str!("prompt_intent/substrings.txt"),"",""),
        identifier:Regex::new(r"[A-Za-z_$][a-zA-Z0-9_$]*").unwrap(),
        call:Regex::new(r"([A-Za-z_$][a-zA-Z0-9_$]*)\(").unwrap(),
        member:Regex::new(r"([A-Za-z_$][a-zA-Z0-9_$]*)\.([A-Za-z_$][a-zA-Z0-9_$]*)").unwrap(),
        doc:Regex::new(r"(?i)[a-z0-9_$-]+\.(?:md|markdown|txt|rst|json|ya?ml|toml|lock|csv|tsv|log|ini|cfg|conf|env|xml|html?|png|jpe?g|gif|svg|pdf)\b").unwrap(),
    }
});
pub fn has_keyword(prompt: &str) -> bool {
    prompt.len() <= MAX_INPUT
        && (RX.exact.is_match(prompt) || RX.stems.is_match(prompt) || RX.substring.is_match(prompt))
}
pub(super) fn without_filenames(prompt: &str) -> std::borrow::Cow<'_, str> {
    RX.doc.replace_all(prompt, " ")
}
pub fn code_tokens(prompt: &str) -> Vec<String> {
    if prompt.len() > MAX_INPUT {
        return vec![];
    }
    let cleaned = without_filenames(prompt);
    let p = cleaned.as_ref();
    let shaped = RX.identifier.find_iter(p).map(|m| m.as_str()).filter(|w| {
        w.as_bytes()
            .windows(2)
            .any(|s| s[0].is_ascii_lowercase() && s[1].is_ascii_uppercase())
            || w.as_bytes().windows(3).any(|s| {
                s[0].is_ascii_alphanumeric() && s[1] == b'_' && s[2].is_ascii_alphanumeric()
            })
    });
    let calls = RX.call.captures_iter(p).map(|c| c.get(1).unwrap().as_str());
    let members = RX
        .member
        .captures_iter(p)
        .flat_map(|c| [c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str()]);
    let mut seen = BTreeSet::new();
    shaped
        .chain(calls)
        .chain(members)
        .filter(|w| w.len() <= 128 && seen.insert(*w))
        .take(MAX_TOKENS)
        .map(str::to_owned)
        .collect()
}
pub fn is_structural(prompt: &str) -> bool {
    has_keyword(prompt) || !code_tokens(prompt).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intent_scopes_keywords_and_identifier_shapes_before_any_lookup() {
        for p in [
            "как работает система",
            "如何实现",
            "who calls parseToken",
            "où est le module ?",
        ] {
            assert!(has_keyword(p), "{p}")
        }
        for p in [
            "calligraphy",
            "Tracey Connecticut",
            "water the flower",
            "исправь опечатку",
            "修复这个拼写错误",
        ] {
            assert!(!is_structural(p), "{p}")
        }
        assert_eq!(
            code_tokens("myVar myVar; send(); obj.login README.md fooBar.json"),
            ["myVar", "send", "obj", "login"]
        );
        let many = (0..36)
            .map(|i| format!("getValue{i}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(code_tokens(&many).len(), MAX_TOKENS);
        let big = format!("note() {}", "x".repeat(MAX_INPUT));
        assert!(code_tokens(&big).is_empty());
        assert!(!has_keyword(&big));
    }
}
