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
/// A private, bounded snapshot hint. Only the full scanner creates certified values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectRankHints {
    pub go_token: Option<String>,
    pub npm_token: Option<String>,
}

pub const PROJECT_RANK_HINT_SQL: &str = "CREATE TABLE project_rank_hint(repo TEXT PRIMARY KEY NOT NULL REFERENCES repo(id) ON DELETE CASCADE,revision TEXT NOT NULL,go_token TEXT,npm_token TEXT) WITHOUT ROWID";

fn canonical_token(s: &str) -> bool {
    (5..=256).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}
impl ProjectRankHints {
    pub(crate) fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.go_token
                .iter()
                .chain(&self.npm_token)
                .all(|s| canonical_token(s)),
            "invalid bounded project rank token"
        );
        Ok(())
    }
}
fn component(s: &str) -> bool {
    !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}
fn name_token(raw: &str, npm: bool) -> Option<String> {
    if raw.len() > 256 {
        return None;
    }
    let mut parts = raw.split('/');
    let first = parts.next()?;
    if npm {
        if let Some(scope) = first.strip_prefix('@') {
            if !component(scope) {
                return None;
            }
            let name = parts.next()?;
            if !component(name) || parts.next().is_some() {
                return None;
            }
            return Some(norm(name)).filter(|s| canonical_token(s));
        }
        if !component(first) || parts.next().is_some() {
            return None;
        }
        return Some(norm(first)).filter(|s| canonical_token(s));
    }
    if !component(first) {
        return None;
    }
    let mut last = first;
    for part in parts {
        if !component(part) {
            return None;
        }
        last = part;
    }
    Some(norm(last)).filter(|s| canonical_token(s))
}

fn numeric_parts(s: &str, count: std::ops::RangeInclusive<usize>) -> bool {
    let v: Vec<_> = s.split('.').collect();
    count.contains(&v.len())
        && v.iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}
fn version(s: &str) -> bool {
    let Some(s) = s.strip_prefix('v') else {
        return false;
    };
    let ident = |s: &str| {
        s.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    };
    let (main, build) = s.split_once('+').map_or((s, None), |(a, b)| (a, Some(b)));
    if build.is_some_and(|b| !ident(b)) {
        return false;
    }
    let (base, pre) = main
        .split_once('-')
        .map_or((main, None), |(a, b)| (a, Some(b)));
    numeric_parts(base, 3..=3) && pre.is_none_or(ident)
}
fn module_path(s: &str) -> bool {
    s.split('/').all(component)
}
fn module_version(fields: &[&str]) -> bool {
    fields.len() == 2 && module_path(fields[0]) && version(fields[1])
}
/// A conservative canonical subset of Go module directives. Unrecognized or
/// malformed directive syntax invalidates the hint, rather than certifying a
/// name extracted from an otherwise unproven manifest.
pub fn go_token(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() > 65_536
        || bytes.iter().enumerate().any(|(i, b)| {
            !b.is_ascii_graphic() && !matches!(*b, b' ' | b'\t' | b'\n' | b'\r')
                || *b == b'\r' && bytes.get(i + 1) != Some(&b'\n')
        })
    {
        return None;
    }
    let mut module = None;
    let mut singleton = BTreeSet::new();
    let mut group: Option<&str> = None;
    let repeatable = |d: &str| {
        matches!(
            d,
            "require" | "exclude" | "replace" | "retract" | "tool" | "ignore"
        )
    };
    let args = |d: &str, fields: &[&str]| -> bool {
        if fields
            .iter()
            .any(|f| f.contains(['"', '`', '(', ')']) || !f.bytes().all(|b| b.is_ascii_graphic()))
        {
            return false;
        }
        match d {
            "go" => fields.len() == 1 && numeric_parts(fields[0], 2..=3),
            "toolchain" => {
                fields.len() == 1
                    && (fields[0] == "default"
                        || fields[0]
                            .strip_prefix("go")
                            .is_some_and(|v| numeric_parts(v, 2..=3)))
            }
            "tool" | "ignore" => fields.len() == 1 && module_path(fields[0]),
            "require" | "exclude" => module_version(fields),
            "replace" => {
                // Canonical module-to-module replacements only. Local path
                // replacements and other not-proven forms abstain.
                let Some(i) = fields.iter().position(|f| *f == "=>") else {
                    return false;
                };
                fields.iter().filter(|f| **f == "=>").count() == 1
                    && (module_version(&fields[..i]) || i == 1 && module_path(fields[0]))
                    && module_version(&fields[i + 1..])
            }
            "retract" => {
                if fields.len() == 1 && version(fields[0]) {
                    return true;
                }
                if !(1..=2).contains(&fields.len()) {
                    return false;
                }
                let joined = fields.join("");
                let Some(inner) = joined.strip_prefix('[').and_then(|v| v.strip_suffix(']')) else {
                    return false;
                };
                let Some((a, b)) = inner.split_once(',') else {
                    return false;
                };
                version(a) && version(b)
            }
            _ => false,
        }
    };
    for line in text.lines() {
        let line = line.trim_ascii();
        if line.starts_with("//") || line.is_empty() {
            continue;
        }
        let line = line
            .find("//")
            .map_or(line, |i| {
                if i > 0 && line.as_bytes()[i - 1].is_ascii_whitespace() {
                    &line[..i]
                } else {
                    line
                }
            })
            .trim_ascii();
        if line.contains("/*") || line.contains("*/") {
            return None;
        }
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if fields.is_empty() {
            continue;
        }
        if let Some(d) = group {
            if fields == [")"] {
                group = None;
                continue;
            }
            if !args(d, &fields) {
                return None;
            }
        } else if fields[0] == "module" {
            if module.is_some() || fields.len() != 2 {
                return None;
            }
            module = Some(name_token(fields[1], false)?);
        } else if fields.len() == 2 && fields[1] == "(" && repeatable(fields[0]) {
            group = Some(fields[0]);
        } else {
            if matches!(fields[0], "go" | "toolchain") && !singleton.insert(fields[0]) {
                return None;
            }
            if !args(fields[0], &fields[1..]) {
                return None;
            }
        }
    }
    if group.is_some() {
        return None;
    }
    module
}

pub fn npm_token(text: &str) -> Option<String> {
    use serde::de::{Error, MapAccess, Visitor};
    use serde_json::value::RawValue;
    if text.len() > 65_536 {
        return None;
    }
    struct Name;
    impl<'de> Visitor<'de> for Name {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("one unambiguous package object")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut a: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut keys = BTreeSet::new();
            let mut token = None;
            while let Some(key) = a.next_key::<String>()? {
                if keys.len() >= 4096 || !keys.insert(key.clone()) {
                    return Err(A::Error::custom("duplicate or excessive package keys"));
                }
                let value = a.next_value::<Box<RawValue>>()?;
                if key == "name" {
                    let raw: String =
                        serde_json::from_str(value.get()).map_err(A::Error::custom)?;
                    if serde_json::to_string(&raw).ok().as_deref() != Some(value.get()) {
                        return Err(A::Error::custom("noncanonical package name"));
                    }
                    token = name_token(&raw, true);
                }
            }
            Ok(token)
        }
    }
    let mut d = serde_json::Deserializer::from_str(text);
    let value = serde::de::Deserializer::deserialize_map(&mut d, Name).ok()?;
    d.end().ok()?;
    value
}

fn repo_tokens(repo: &str) -> BTreeSet<String> {
    repo.rsplit('/')
        .next()
        .filter(|s| s.len() <= 256)
        .map(norm)
        .filter(|s| s.len() >= 5)
        .into_iter()
        .collect()
}
/// Verifier primitive only: production ranking consumes a certified DB row.
pub fn project_tokens(repo: &str, go: Option<&str>, package: Option<&str>) -> BTreeSet<String> {
    let mut tokens = repo_tokens(repo);
    tokens.extend(go.and_then(go_token));
    tokens.extend(package.and_then(npm_token));
    tokens
}
pub(crate) fn valid_table(db: &Connection) -> Result<bool> {
    let row: Option<(String, Option<String>)> = db
        .query_row(
            "SELECT type,sql FROM sqlite_schema WHERE name='project_rank_hint'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match row {
        None => Ok(false),
        Some((kind, sql)) => {
            anyhow::ensure!(
                kind == "table" && sql.as_deref() == Some(PROJECT_RANK_HINT_SQL),
                "incompatible project rank hint table"
            );
            Ok(true)
        }
    }
}
pub(crate) fn publish_hints(
    db: &Connection,
    repo: &str,
    revision: &str,
    hints: &ProjectRankHints,
) -> Result<()> {
    hints.validate()?;
    if !valid_table(db)? {
        db.execute_batch(PROJECT_RANK_HINT_SQL)?;
    }
    db.execute(
        "INSERT INTO project_rank_hint(repo,revision,go_token,npm_token) VALUES(?,?,?,?)",
        rusqlite::params![repo, revision, hints.go_token, hints.npm_token],
    )?;
    Ok(())
}
pub(crate) fn snapshot_tokens(db: &Connection, repo: &str) -> Result<BTreeSet<String>> {
    let mut tokens = repo_tokens(repo);
    if !valid_table(db)? {
        return Ok(tokens);
    }
    let row: Option<ProjectRankHints> = db.query_row("SELECT CASE WHEN typeof(h.go_token)='text' AND length(CAST(h.go_token AS BLOB)) BETWEEN 5 AND 256 THEN h.go_token END,CASE WHEN typeof(h.npm_token)='text' AND length(CAST(h.npm_token AS BLOB)) BETWEEN 5 AND 256 THEN h.npm_token END FROM project_rank_hint h JOIN repo r ON h.repo=r.id AND h.revision=r.revision WHERE r.id=? AND (h.go_token IS NULL OR typeof(h.go_token)='text' AND length(CAST(h.go_token AS BLOB)) BETWEEN 5 AND 256) AND (h.npm_token IS NULL OR typeof(h.npm_token)='text' AND length(CAST(h.npm_token AS BLOB)) BETWEEN 5 AND 256)",[repo],|r|Ok(ProjectRankHints{go_token:r.get(0)?, npm_token:r.get(1)?})).optional()?;
    if let Some(h) = row.filter(|h| h.validate().is_ok()) {
        tokens.extend(h.go_token);
        tokens.extend(h.npm_token);
    }
    Ok(tokens)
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
    fn strict_declarations_abstain_without_guessing_a_name() {
        assert_eq!(go_token("module example.com/SuperBizAgent\n\ngo 1.21\nrequire (\n example.com/a v1.2.3 // indirect\n)\n").as_deref(), Some("superbizagent"));
        assert_eq!(
            npm_token(
                r#"{"name":"@acme/superbizagent-web","scripts":{"name":"BenignPrivateMarker"}}"#
            )
            .as_deref(),
            Some("superbizagentweb")
        );
        for text in [
            "module x/a\n",
            "module https://example.com/AgentName",
            "module x/../AgentName",
            "module x/AgentName\nmodule x/Another",
            "require (\nmodule x/AgentName\n)",
            "module x/AgentName\n/* malformed",
            "module x/AgentName\nrequire (",
            "module\u{00a0}x/AgentName",
            "module\u{000b}x/AgentName",
            "module x/AgentName\nrequire x/y vgarbage",
            "module x/AgentName\nretract nonsense",
            "module x/AgentName\nreplace x/y => z",
            "module x/AgentName\ngo 1.21\ngo 1.22",
        ] {
            assert_eq!(go_token(text), None, "{text}");
        }
        for text in [
            r#"{"name":"AgentName","na\u006de":"AnotherName"}"#,
            r#"{"name":"https://example.com/AgentName"}"#,
            r#"{"name":"../AgentName"}"#,
            r#"{"name":"@scope/AgentName/Extra"}"#,
            r#"{"name":"Agent\u004eame"}"#,
            r#"{"name":"abc"}"#,
            r#"{"name":"AgentName"}null"#,
            r#"{"scripts":{"name":"AgentName"}"#,
        ] {
            assert_eq!(npm_token(text), None, "{text}");
        }
    }
    #[test]
    fn private_hints_are_revision_and_repository_bound() {
        let mut store = crate::Store::memory().unwrap();
        for repo in ["rank-a", "rank-b"] {
            store
                .replace(&crate::Snapshot {
                    repo: repo.into(),
                    revision: "one".into(),
                    files: vec![],
                })
                .unwrap();
        }
        publish_hints(
            &store.db,
            "rank-a",
            "one",
            &ProjectRankHints {
                go_token: Some("agentname".into()),
                npm_token: None,
            },
        )
        .unwrap();
        assert!(snapshot_tokens(&store.db, "rank-a")
            .unwrap()
            .contains("agentname"));
        assert!(!snapshot_tokens(&store.db, "rank-b")
            .unwrap()
            .contains("agentname"));
        store
            .replace(&crate::Snapshot {
                repo: "rank-a".into(),
                revision: "two".into(),
                files: vec![],
            })
            .unwrap();
        assert!(!snapshot_tokens(&store.db, "rank-a")
            .unwrap()
            .contains("agentname"));
        publish_hints(
            &store.db,
            "rank-a",
            "one",
            &ProjectRankHints {
                go_token: Some("agentname".into()),
                npm_token: None,
            },
        )
        .unwrap();
        assert!(!snapshot_tokens(&store.db, "rank-a")
            .unwrap()
            .contains("agentname"));
    }
    #[test]
    fn explore_cross_repo_candidates_use_own_revision_hints() {
        use crate::{GraphFile, Reference, Snapshot, Store};
        use serde_json::json;
        let mut store = Store::memory().unwrap();
        let decoy = "SuperBizAgentFrontend/SuperBizAgentWidget.ts";
        let real = "src/backend.ts";
        let mut references = Vec::new();
        for (repo, hint) in [("foreign-with-hint", true), ("foreign-without-hint", false)] {
            let files = [decoy, real]
                .into_iter()
                .enumerate()
                .map(|(i, path)| {
                    let id = format!("{repo}-{i}");
                    let scip = format!("rust cargo {repo} 1.0 entry{i}().");
                    references.push(Reference {
                        from_node_id: "root".into(),
                        reference_kind: "calls".into(),
                        reference_name: "HandleBackend".into(),
                        line: 1,
                        column: 1,
                        scip_symbol: Some(scip.clone()),
                        ..Default::default()
                    });
                    GraphFile {
                        path: path.into(),
                        language: "typescript".into(),
                        nodes: vec![Node {
                            id,
                            name: "HandleBackend".into(),
                            qualified_name: "HandleBackend".into(),
                            file_path: path.into(),
                            kind: "function".into(),
                            start_line: 1,
                            end_line: 1,
                            language: "typescript".into(),
                            scip_symbol: Some(scip),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }
                })
                .collect();
            store
                .replace(&Snapshot {
                    repo: repo.into(),
                    revision: "one".into(),
                    files,
                })
                .unwrap();
            if hint {
                publish_hints(
                    &store.db,
                    repo,
                    "one",
                    &ProjectRankHints {
                        go_token: Some("superbizagent".into()),
                        npm_token: None,
                    },
                )
                .unwrap();
            }
        }
        store
            .replace(&Snapshot {
                repo: "local-repo".into(),
                revision: "one".into(),
                files: vec![GraphFile {
                    path: "src/root.ts".into(),
                    language: "typescript".into(),
                    nodes: vec![Node {
                        id: "root".into(),
                        name: "HandleBackend".into(),
                        qualified_name: "HandleBackend".into(),
                        file_path: "src/root.ts".into(),
                        kind: "function".into(),
                        language: "typescript".into(),
                        start_line: 1,
                        end_line: 1,
                        ..Default::default()
                    }],
                    references,
                    ..Default::default()
                }],
            })
            .unwrap();
        let result = store
            .query(
                Some("local-repo"),
                "explore",
                &json!({"query":"SuperBizAgent handle backend","maxFiles":8}),
            )
            .unwrap();
        let nodes = result["nodes"].as_array().unwrap();
        let paths = |repo: &str| {
            nodes
                .iter()
                .filter(|n| n["repo"] == repo)
                .map(|n| n["filePath"].as_str().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(paths("foreign-with-hint"), vec![real, decoy]);
        assert_eq!(paths("foreign-without-hint"), vec![decoy, real]);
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
