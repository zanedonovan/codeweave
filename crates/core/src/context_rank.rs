//! Bounded lexical evidence, not a probability that the answer is correct.
use crate::{affected::test_name, Node};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};
use std::collections::BTreeSet;

pub fn distinctive(word: &str) -> bool {
    word.bytes()
        .enumerate()
        .any(|(i, c)| c == b'_' || c.is_ascii_digit() || (i > 0 && c.is_ascii_uppercase()))
}
fn norm(s: &str) -> String {
    crate::identifier_words::normalize_word(s)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
pub fn project_tokens(repo: &str, go: Option<&str>, package: Option<&str>) -> BTreeSet<String> {
    let module = go
        .and_then(|s| {
            s.lines().find_map(|line| {
                let mut words = line.split_whitespace();
                (words.next() == Some("module"))
                    .then(|| words.next())
                    .flatten()
            })
        })
        .and_then(|s| s.rsplit('/').next());
    let json = package.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
    let npm = json
        .as_ref()
        .and_then(|v| v["name"].as_str())
        .and_then(|s| s.rsplit('/').next());
    [repo.rsplit('/').next(), module, npm]
        .into_iter()
        .flatten()
        .filter(|s| s.len() <= 256)
        .map(norm)
        .filter(|s| s.len() >= 5)
        .collect()
}
pub(crate) fn snapshot_tokens(db: &Connection, repo: &str) -> Result<BTreeSet<String>> {
    // No disk reads, no scanning all files or returning manifest bytes. Both
    // are optional: language support and retention differ between snapshots.
    let mut stmt=db.prepare_cached("SELECT source FROM file WHERE repo=?1 AND path=?2 AND source IS NOT NULL AND length(CAST(source AS BLOB)) <= 65536")?;
    let mut get = |p: &str| {
        stmt.query_row([repo, p], |r| r.get::<_, String>(0))
            .optional()
    };
    Ok(project_tokens(
        repo,
        get("go.mod")?.as_deref(),
        get("package.json")?.as_deref(),
    ))
}
fn terms(word: &str) -> BTreeSet<String> {
    let mut keys: BTreeSet<_> = crate::identifier_words::segments(word)
        .into_iter()
        .collect();
    let normalized = crate::identifier_words::normalize_word(word);
    keys.extend(
        normalized
            .split(|c: char| !c.is_alphanumeric())
            .filter(|v| !v.is_empty())
            .map(str::to_owned),
    );
    keys
}
pub struct Ranking {
    words: Vec<(String, BTreeSet<String>)>,
    path_words: Vec<BTreeSet<String>>,
    alias_group: Vec<usize>,
    test_query: bool,
}
impl Ranking {
    pub fn new(query: &str, projects: &BTreeSet<String>) -> Self {
        let mut seen = BTreeSet::new();
        let words: Vec<_> = query
            .split_whitespace()
            .take(24)
            .map(|w| w.trim_matches('"'))
            .filter(|w| !w.is_empty() && seen.insert(norm(w)))
            .map(|w| (w.to_owned(), terms(w)))
            .collect();
        let filtered: Vec<_> = words
            .iter()
            .filter(|(w, _)| !projects.contains(&norm(w)))
            .map(|(_, t)| t.clone())
            .collect();
        let path_words = if filtered.is_empty() {
            words.iter().map(|(_, t)| t.clone()).collect()
        } else {
            filtered
        };
        let q = query.to_ascii_lowercase();
        let alias_group = crate::identifier_words::alias_groups(
            &words
                .iter()
                .map(|(raw, _)| {
                    let w = crate::identifier_words::normalize_word(raw);
                    crate::identifier_words::variants(&w)
                        .into_iter()
                        .map(str::to_owned)
                        .collect()
                })
                .collect::<Vec<_>>(),
        );
        Self {
            alias_group,
            words,
            path_words,
            test_query: q.contains("test") || q.contains("spec"),
        }
    }
    pub fn path_score(&self, path: &str) -> i32 {
        let test_path = test_name(path);
        let path = crate::identifier_words::normalize_word(path);
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", &path));
        let mut score = 0;
        for word in &self.path_words {
            let matches = |text: &str| word.iter().any(|t| !t.is_empty() && text.contains(t));
            if matches(file) {
                score += 10;
            }
            if matches(dir) {
                score += 5;
            } else if matches(&path) {
                score += 3;
            }
        }
        score - if !self.test_query && test_path { 15 } else { 0 }
    }
    pub(crate) fn evidence(&self, n: &Node) -> (bool, usize) {
        if matches!(n.kind.as_str(), "file" | "import" | "config_key") {
            return (false, 0);
        }
        let parts = terms(&n.name);
        let exact = self.words.iter().any(|(w, _)| {
            distinctive(w)
                && (w.eq_ignore_ascii_case(&n.name) || w.eq_ignore_ascii_case(&n.qualified_name))
        });
        // Each word needs a distinct corroborating constituent. Two words
        // sharing just "logging" are one witness, not two.
        let mut used = BTreeSet::new();
        let mut credited = BTreeSet::new();
        for ((raw, ws), group) in self.words.iter().zip(&self.alias_group) {
            if credited.contains(group)
                || !distinctive(raw)
                    && crate::identifier_words::filler(&crate::identifier_words::normalize_word(
                        raw,
                    ))
            {
                continue;
            }
            if let Some(t) = ws
                .iter()
                .find(|t| parts.contains(*t) && !used.contains(t.as_str()))
            {
                used.insert(t.as_str());
                credited.insert(group);
            }
        }
        let hits = used.len();
        (exact, hits)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_and_corroborating_words_are_not_synonyms_for_confidence() {
        let n = Node {
            name: "CaptureIntroScreen".into(),
            kind: "function".into(),
            ..Node::default()
        };
        for (q, expect) in [
            ("capture intro flat", (false, 2)),
            ("screen SCREEN", (false, 1)),
            ("CaptureIntroScreen", (true, 1)),
            ("NothingElse", (false, 0)),
        ] {
            assert_eq!(Ranking::new(q, &BTreeSet::new()).evidence(&n), expect);
        }
        let n = Node {
            name: "Logging".into(),
            kind: "method".into(),
            ..Node::default()
        };
        assert_eq!(
            Ranking::new("LoggingService LoggingHelper", &BTreeSet::new()).evidence(&n),
            (false, 1)
        );
    }
    #[test]
    fn manifest_signals_are_optional_and_bounded() {
        let p = project_tokens(
            "abc",
            Some("module example.com/GraphAgent"),
            Some(r#"{"name":"@acme/graph-frontend"}"#),
        );
        assert_eq!(
            p,
            BTreeSet::from(["graphagent".into(), "graphfrontend".into()])
        );
        assert!(project_tokens("abc", Some("ignore"), Some("[]")).is_empty());
        assert_eq!(
            Ranking::new("GraphAgent backend", &p).path_score("GraphAgentFront/app.js"),
            0
        );
    }
}
#[cfg(test)]
mod alias_tests {
    use super::*;
    #[test]
    fn plural_spellings_do_not_count_as_independent_evidence() {
        let n = Node {
            name: "WidgetsWidget".into(),
            kind: "class".into(),
            ..Node::default()
        };
        for q in ["widgets widget", "widget widgets", "widget widget"] {
            assert_eq!(Ranking::new(q, &BTreeSet::new()).evidence(&n), (false, 1));
        }
        let n = Node {
            name: "CachCacheCaches".into(),
            kind: "class".into(),
            ..Node::default()
        };
        for q in [
            "cach cache caches",
            "caches cach cache",
            "cache caches cach",
        ] {
            assert_eq!(Ranking::new(q, &BTreeSet::new()).evidence(&n), (false, 1));
        }
    }
}
