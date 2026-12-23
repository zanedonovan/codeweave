//! Metadata-only hints inside a pinned, explicitly selected archive. No node
//! JSON, signature, retained source, prompt history, or filesystem reads.
use crate::{
    config_guard, display_source_allowed, identifier_words as lex, lexical_retrieval as vocabulary,
    prompt_intent as intent, ReadView,
};
use anyhow::{ensure, Result};
use rusqlite::{params, OptionalExtension, Statement};
use serde::Serialize;
use std::collections::BTreeSet;

const MAX_HITS: usize = 5;
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptHint {
    pub name: String,
    pub file_path: String,
    pub line: u64,
    pub kind: String,
    pub matched_words: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct PromptMatches {
    pub revision: String,
    pub matches: Vec<PromptHint>,
}
struct Collector {
    rows: Vec<PromptHint>,
    seen: BTreeSet<String>,
}
impl Collector {
    fn gather(
        &mut self,
        st: &mut Statement<'_>,
        repo: &str,
        key: &str,
        words: &[String],
        acronym: Option<&str>,
    ) -> Result<()> {
        let mut rows = st.query(params![repo, key])?;
        while self.rows.len() < MAX_HITS {
            let Some(r) = rows.next()? else { break };
            let id: String = r.get(0)?;
            let name: String = r.get(1)?;
            let path: String = r.get(2)?;
            let lang: String = r.get(5)?;
            if !display_source_allowed(&path, &lang)
                || path.chars().chain(name.chars()).any(char::is_control)
                || acronym.is_some_and(|s| !lex::segments(&name).iter().any(|t| t == s))
                || !self.seen.insert(id)
            {
                continue;
            }
            self.rows.push(PromptHint {
                name,
                file_path: path,
                line: r.get(3)?,
                kind: r.get(4)?,
                matched_words: words.to_vec(),
            });
        }
        Ok(())
    }
}
const COLS: &str = "SELECT n.id,n.name,n.path,n.start_line,n.kind,f.language";
const SAFE:&str="AND n.kind IN ('class','interface','struct','enum','trait','function','method','property','field','constant','variable','type_alias','protocol') AND n.start_line>0 AND length(CAST(n.id AS BLOB)) BETWEEN 1 AND 2048 AND length(CAST(n.name AS BLOB)) BETWEEN 1 AND 256 AND length(CAST(n.path AS BLOB)) BETWEEN 1 AND 512 AND length(f.language)<=64 LIMIT 6";
impl ReadView<'_> {
    /// Look up normalized prose words on genuine declarations, without creating or repairing the FTS.
    pub fn segment_matches(&self, repo: &str, words: &[String]) -> Result<Vec<PromptHint>> {
        ensure!(
            words.len() <= lex::MAX_WORDS
                && words.iter().all(|w| !w.is_empty()
                    && w.len() <= 192
                    && w.chars().all(|c| c.is_alphanumeric()
                        || unicode_normalization::char::is_combining_mark(c))),
            "invalid segment candidates"
        );
        config_guard::allow_navigation(&self.transaction)?;
        let mut out = Collector {
            seen: BTreeSet::new(),
            rows: Vec::new(),
        };
        self.append_prompt_segments(repo, &words.join(" "), &mut out)?;
        Ok(out.rows)
    }
    fn append_prompt_segments(&self, repo: &str, query: &str, out: &mut Collector) -> Result<()> {
        let db = &self.transaction;
        let base = "FROM node n JOIN file f ON f.repo=n.repo AND f.path=n.path";
        if out.rows.len() < MAX_HITS && !query.is_empty() {
            let (ranked, _) = vocabulary::ranked(db, repo, query)?;
            let mut st =
                db.prepare_cached(&format!("{COLS} {base} WHERE n.repo=? AND n.id=? {SAFE}"))?;
            for (_, id, words) in ranked {
                out.gather(&mut st, repo, &id, &words, None)?;
                if out.rows.len() == MAX_HITS {
                    break;
                }
            }
        }
        Ok(())
    }
    /// Only declared metadata; a missing/ambiguous repo is a no-op, never an implicit fallback.
    pub fn prompt_matches(
        &self,
        selected: Option<&str>,
        prompt: &str,
    ) -> Result<Option<PromptMatches>> {
        ensure!(prompt.len() <= intent::MAX_INPUT, "prompt too large");
        config_guard::allow_navigation(&self.transaction)?;
        let db = &self.transaction;
        let selection=db.query_row("SELECT id,revision FROM repo WHERE id=coalesce(?1,(SELECT min(id) FROM (SELECT id FROM repo LIMIT 2) HAVING count(*)=1)) AND length(CAST(revision AS BLOB))<=256 AND length(CAST(id AS BLOB))<=512",[selected],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).optional()?;
        let Some((repo, revision)) = selection else {
            return Ok(None);
        };
        let clean = intent::without_filenames(prompt);
        let tokens = intent::code_tokens(&clean);
        let shapes = tokens
            .iter()
            .map(|t| lex::normalize_word(t))
            .collect::<BTreeSet<_>>();
        let mut targets = tokens;
        let prose = lex::prose(&clean);
        if intent::has_keyword(&clean) {
            for word in &prose {
                if !intent::has_keyword(word)
                    && !shapes.contains(word)
                    && !targets.contains(word)
                    && targets.len() < 16
                {
                    targets.push(word.clone())
                }
            }
        }
        let mut out = Collector {
            seen: BTreeSet::new(),
            rows: Vec::new(),
        };
        let base = "FROM node n JOIN file f ON f.repo=n.repo AND f.path=n.path";
        let mut exact =
            db.prepare_cached(&format!("{COLS} {base} WHERE n.repo=? AND n.name=? {SAFE}"))?;
        for token in &targets {
            out.gather(&mut exact, &repo, token, &[], None)?;
            if out.rows.len() == MAX_HITS {
                break;
            }
        }
        // Preserve the established single explicit acronym query. Text such as README.md
        // is not an acronym query. Only an actual segment is eligible, never a path.
        let single = clean.trim();
        if (2..=12).contains(&single.len()) && single.bytes().all(|c| c.is_ascii_uppercase()) {
            let norm = single.to_ascii_lowercase();
            let mut st=db.prepare_cached(&format!("{COLS} FROM names JOIN node n ON n.sid=names.rowid JOIN file f ON f.repo=n.repo AND f.path=n.path WHERE n.repo=? AND names MATCH ? {SAFE}"))?;
            out.gather(
                &mut st,
                &repo,
                &format!("segments : \"{norm}\""),
                &[],
                Some(&norm),
            )?;
        }
        // A shape-only brand must survive exact lookup; never re-admit its own
        // split segments as separate prose evidence. Reject data filename terms above.
        let query = prose
            .into_iter()
            .filter(|w| !shapes.contains(w) && !intent::has_keyword(w))
            .collect::<Vec<_>>()
            .join(" ");
        self.append_prompt_segments(&repo, &query, &mut out)?;
        Ok(Some(PromptMatches {
            revision,
            matches: out.rows,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GraphFile, Node, Snapshot, Store};

    fn publish(s: &mut Store, repo: &str, names: &[&str]) {
        let path = "src/sample.rs";
        let nodes = names
            .iter()
            .enumerate()
            .map(|(i, name)| Node {
                id: i.to_string(),
                name: name.to_string(),
                qualified_name: name.to_string(),
                kind: "function".into(),
                language: "rust".into(),
                file_path: path.into(),
                start_line: i as u32 + 1,
                end_line: i as u32 + 1,
                ..Node::default()
            })
            .collect();
        s.replace(&Snapshot {
            repo: repo.into(),
            revision: "fixture-revision".into(),
            files: vec![GraphFile {
                path: path.into(),
                language: "rust".into(),
                nodes,
                ..GraphFile::default()
            }],
        })
        .unwrap();
    }
    #[test]
    fn exact_identifier_never_pulls_project_or_source_from_prose() {
        let mut s = Store::memory().unwrap();
        publish(
            &mut s,
            "main",
            &[
                "doWork",
                "UnusedService",
                "GitHubAdapter",
                "github",
                "OrderStateMachine",
            ],
        );
        publish(&mut s, "sibling", &["GitHub"]);
        let v = s.read_view().unwrap();
        let hints = |repo: Option<&str>, q: &str| {
            v.prompt_matches(repo, q)
                .unwrap()
                .map(|h| h.matches.into_iter().map(|n| n.name).collect::<Vec<_>>())
        };
        assert_eq!(hints(None, "doWork"), None);
        assert_eq!(hints(Some("missing"), "doWork"), None);
        for p in [
            "I love GitHub",
            "where is GitHub?",
            "fix doWork.md",
            "machine",
            "这段流程",
            "DOES NOT EXIST",
        ] {
            assert!(hints(Some("main"), p).unwrap().is_empty(), "{p}")
        }
        assert_eq!(
            hints(Some("main"), "как работает doWork()").unwrap(),
            ["doWork"]
        );
        assert_eq!(
            hints(Some("main"), "state machine").unwrap(),
            ["OrderStateMachine"]
        );
        assert_eq!(hints(Some("sibling"), "GitHub").unwrap(), ["GitHub"]);
        assert!(v
            .prompt_matches(Some("main"), &"x".repeat(intent::MAX_INPUT + 1))
            .is_err());
    }
    #[test]
    fn repository_vocab_votes_use_real_declared_spans_and_distinct_words() {
        let mut s = Store::memory().unwrap();
        publish(
            &mut s,
            "repo",
            &[
                "CheckoutService",
                "CheckoutHandler",
                "MachineController",
                "BillingServicesService",
            ],
        );
        let v = s.read_view().unwrap();
        let lookup = |a: &[&str]| {
            v.segment_matches("repo", &a.iter().map(|x| x.to_string()).collect::<Vec<_>>())
        };
        let rows = lookup(&["checkout", "services"]).unwrap();
        assert_eq!(
            (&rows[0].name, rows[0].line, rows[0].file_path.as_str()),
            (&"CheckoutService".to_string(), 1, "src/sample.rs")
        );
        assert_eq!(rows[0].matched_words, ["checkout", "services"]);
        assert!(!rows
            .iter()
            .any(|r| r.name == "BillingServicesService" && r.matched_words.len() > 1));
        assert!(lookup(&["machine"]).unwrap().is_empty());
        assert!(lookup(&[]).unwrap().is_empty());
        assert!(lookup(&["bad.word"]).is_err());
        assert!(lookup(&["a"; 17]).is_err());
    }
}
