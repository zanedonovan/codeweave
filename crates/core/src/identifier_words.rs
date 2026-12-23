//! Bounded lexical units for graph retrieval, never semantic edges. English filler list
//! and plural rules adapted from the MIT-licensed SpannerCG identifier-segments.ts.
use std::collections::BTreeSet;
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

pub const MAX_WORDS: usize = 16;
pub const MAX_SEGMENTS: usize = 12;
const FILLER: &str = include_str!("english_filler.txt");

fn mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

pub fn normalize_word(word: &str) -> String {
    word.nfd()
        .filter(|&c| !mark(c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn words(input: &str) -> impl Iterator<Item = &str> {
    input
        .split(|c: char| !c.is_alphanumeric() && !mark(c))
        .filter(|s| !s.is_empty())
}

pub fn segments(name: &str) -> Vec<String> {
    split(name, true)
}
pub(crate) fn sequence(name: &str) -> Vec<String> {
    split(name, false)
}
fn split(name: &str, unique: bool) -> Vec<String> {
    let mut out = Vec::new();
    for token in words(name) {
        let mut start = 0;
        let mut prev = None::<char>;
        let mut cs = token.char_indices().peekable();
        while let Some((i, c)) = cs.next() {
            if mark(c) {
                continue;
            }
            if c.is_uppercase()
                && prev.is_some_and(|p| {
                    p.is_lowercase()
                        || p.is_numeric()
                        || (p.is_uppercase()
                            && cs.peek().is_some_and(|(_, next)| next.is_lowercase()))
                })
            {
                add_segment(&mut out, &token[start..i], unique);
                start = i;
            }
            prev = Some(c);
        }
        add_segment(&mut out, &token[start..], unique);
        if out.len() == MAX_SEGMENTS {
            break;
        }
    }
    out
}
fn add_segment(out: &mut Vec<String>, piece: &str, unique: bool) {
    if out.len() >= MAX_SEGMENTS || piece.len() > 256 {
        return;
    }
    let s = normalize_word(piece);
    if (2..=32).contains(&s.encode_utf16().count())
        && s.chars().any(|c| !c.is_numeric())
        && (!unique || !out.contains(&s))
    {
        out.push(s)
    }
}

pub fn prose(input: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    words(input)
        .filter(|s| s.len() <= 192)
        .map(normalize_word)
        .filter(|s| {
            (4..=24).contains(&s.encode_utf16().count())
                && s.chars().any(|c| !c.is_numeric())
                && !filler(s)
                && seen.insert(s.clone())
        })
        .take(MAX_WORDS)
        .collect()
}
pub(crate) fn filler(s: &str) -> bool {
    static ALL: std::sync::LazyLock<BTreeSet<&str>> =
        std::sync::LazyLock::new(|| FILLER.lines().collect());
    ALL.contains(s)
}
pub fn variants(word: &str) -> Vec<&str> {
    let mut out = vec![word];
    let len = word.encode_utf16().count();
    let certain = ["xes", "shes", "sses", "zzes"]
        .iter()
        .any(|v| word.ends_with(v));
    let ambiguous = ["ches", "ses", "zes", "oes"]
        .iter()
        .any(|v| word.ends_with(v));
    if (certain || ambiguous) && len >= 6 {
        out.push(&word[..word.len() - 2]);
    }
    if !certain && len >= 5 && word.ends_with('s') && !word.ends_with("ss") {
        out.push(&word[..word.len() - 1]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexical_limits_apply_before_identifier_evidence() {
        assert_eq!(
            segments("parseHTML5Doc.base64Encode").join(" "),
            "parse html5 doc base64 encode"
        );
        assert_eq!(segments("x_42_service_service"), ["service"]);
        assert_eq!(sequence("FooBarFooBaz"), ["foo", "bar", "foo", "baz"]);
        assert_eq!(segments("αΒήτα.foo"), ["βητα", "foo"]);
        assert_eq!(
            prose("résolution re\u{301}solution что ДЕЛАТЬ обзор"),
            ["resolution", "делать", "обзор"]
        );
        assert_eq!(variants("caches"), ["caches", "cach", "cache"]);
        assert_eq!(variants("classes"), ["classes", "class"]);
        assert!(prose("check that this is a 1234 file").is_empty());
        assert_eq!(
            segments(
                &(0..40)
                    .map(|i| format!("item{i}"))
                    .collect::<Vec<_>>()
                    .join("-")
            )
            .len(),
            12
        );
        assert_eq!(
            prose(
                &(0..40)
                    .map(|i| format!("term{i}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
            .len(),
            16
        );
    }
}

/// Bounded query groups. Ambiguous forms such as caches → cach/cache cause
/// all overlapping original words to share one vote, independent of order.
pub(crate) fn alias_groups(forms: &[BTreeSet<String>]) -> Vec<usize> {
    let mut groups: Vec<_> = (0..forms.len()).collect();
    for i in 0..forms.len() {
        for j in 0..i {
            if groups[i] != groups[j] && !forms[i].is_disjoint(&forms[j]) {
                let merge = groups[i];
                let into = groups[j];
                for g in &mut groups[..=i] {
                    if *g == merge {
                        *g = into
                    }
                }
            }
        }
    }
    groups
}
