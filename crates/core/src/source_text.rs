//! Zoekt-inspired candidate/recheck split, independently implemented with SQLite FTS5.
//! No Zoekt binary, Sourcegraph API, or Google runtime is required.
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use unicode_casefold::UnicodeCaseFold;

const CANDIDATE_FILES: usize = 256;
const VERIFY_BYTES: usize = 16 * 1024 * 1024;
const CONTEXT_CHARS: usize = 64;
fn fold(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.case_fold().collect()
    }
}

pub(crate) fn index(db: &Connection, repo: &str, path: &str, source: &str) -> Result<()> {
    let sid: i64 = db
        .prepare_cached("INSERT INTO text_map(repo,path,bytes) VALUES(?,?,?) RETURNING sid")?
        .query_row(params![repo, path, source.len()], |r| r.get(0))?;
    db.prepare_cached("INSERT INTO text_fts(rowid,folded) VALUES(?,?)")?
        .execute(params![sid, fold(source)])?;
    Ok(())
}
/// v2 already had explicit source retention; only those rows are backfilled.
pub(crate) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch(include_str!("source_text_schema.sql"))?;
    let mut stmt = db
        .prepare("SELECT repo,path,source FROM file WHERE source IS NOT NULL ORDER BY repo,path")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        index(
            db,
            row.get_ref(0)?.as_str()?,
            row.get_ref(1)?.as_str()?,
            row.get_ref(2)?.as_str()?,
        )?;
    }
    Ok(())
}

#[derive(Debug)]
struct Search<'a> {
    literal: &'a str,
    path: &'a str,
    limit: usize,
}
impl<'a> Search<'a> {
    fn parse(a: &'a Value) -> Result<Self> {
        let literal = a["query"]
            .as_str()
            .context("query must be a literal string")?;
        ensure!(
            (3..=256).contains(&literal.chars().count()) && literal.len() <= 256,
            "query must have at least 3 Unicode characters and at most 256 UTF-8 bytes"
        );
        ensure!(
            !literal.contains(['\n', '\r', '\0']),
            "query must be a single line without NUL"
        );
        let raw = a
            .get("path")
            .map(|v| v.as_str().context("path must be a string"))
            .transpose()?
            .unwrap_or("");
        let path = raw.strip_prefix("./").unwrap_or(raw).trim_end_matches('/');
        ensure!(
            !raw.starts_with('/')
                && raw.len() <= 4096
                && !raw.contains(['\0', '\\'])
                && (path.is_empty() || path.split('/').all(|c| !matches!(c, "" | "." | ".."))),
            "path must be a relative file or directory in the graph"
        );
        let limit = a
            .get("limit")
            .map(|v| v.as_u64().context("limit must be an integer"))
            .transpose()?
            .unwrap_or(20);
        ensure!((1..=100).contains(&limit), "limit must be 1..100");
        Ok(Self {
            literal,
            path,
            limit: limit as usize,
        })
    }
}
/// Translate folded-byte offsets to boundaries in the original UTF-8 string.
fn original_range(line: &str, off: usize, end: usize) -> (usize, usize) {
    if line.is_ascii() {
        return (off, end);
    }
    let mut folded = 0;
    let mut start = None;
    for (i, c) in line.char_indices() {
        let sz = c.case_fold().map(char::len_utf8).sum::<usize>();
        if start.is_none() && folded + sz > off {
            start = Some(i)
        }
        folded += sz;
        if folded >= end {
            return (start.unwrap_or(i), i + c.len_utf8());
        }
    }
    (start.unwrap_or(line.len()), line.len())
}
fn make_hit(line: &str, needle: &str, number: usize, path: &str) -> Option<Value> {
    let offset = fold(line).find(needle)?;
    let (start, end) = original_range(line, offset, offset + needle.len());
    let lo = line[..start]
        .char_indices()
        .rev()
        .take(CONTEXT_CHARS)
        .last()
        .map_or(start, |(i, _)| i);
    let hi = line[end..]
        .char_indices()
        .nth(CONTEXT_CHARS)
        .map_or(line.len(), |(i, _)| end + i);
    Some(
        json!({"file":path,"line":number,"columnBytes":start,"endColumnBytes":end,"snippet":&line[lo..hi],"snippetStartColumnBytes":lo,"kind":"literal"}),
    )
}
const CANDIDATES:&str="SELECT m.path,m.bytes FROM text_fts JOIN text_map m ON m.sid=text_fts.rowid WHERE text_fts MATCH ?1 AND m.repo=?2 AND (?3='' OR m.path=?3 OR substr(m.path,1,length(?3)+1)=?3||'/') ORDER BY m.path LIMIT ?4";

// The returned-file/byte caps alone do not bound SQLite work for a common trigram.
// Interrupt long query plans; an interrupted search is an error, never a false empty set.
fn with_vm_budget<T>(
    db: &Connection,
    ticks: usize,
    ops_per_tick: i32,
    run: impl FnOnce() -> Result<T>,
) -> Result<T> {
    struct Reset<'a>(&'a Connection);
    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            self.0.progress_handler(0, None::<fn() -> bool>);
        }
    }
    let mut ticks = ticks;
    db.progress_handler(
        ops_per_tick,
        Some(move || {
            ticks = ticks.saturating_sub(1);
            ticks == 0
        }),
    );
    let _reset = Reset(db);
    let result = run();
    if let Err(e) = &result {
        if e.downcast_ref::<rusqlite::Error>()
            .and_then(rusqlite::Error::sqlite_error_code)
            == Some(rusqlite::ErrorCode::OperationInterrupted)
        {
            anyhow::bail!("literal search exceeded its SQLite work budget; narrow the literal, path or repository")
        }
    }
    result
}
pub(crate) fn query(db: &Connection, repo: &str, a: &Value) -> Result<Value> {
    let s = Search::parse(a)?;
    with_vm_budget(db, 4000, 1000, || bounded_query(db, repo, s))
}
fn bounded_query(db: &Connection, repo: &str, s: Search<'_>) -> Result<Value> {
    let needle = fold(s.literal);
    let expression = format!("\"{}\"", needle.replace('"', "\"\""));
    let count:usize=db.query_row("SELECT count(*) FROM text_map WHERE repo=?1 AND (?2='' OR path=?2 OR substr(path,1,length(?2)+1)=?2||'/')",params![repo,s.path],|r|r.get(0))?;
    let mut candidates = db.prepare_cached(CANDIDATES)?;
    let rows = candidates
        .query_map(
            params![expression, repo, s.path, CANDIDATE_FILES + 1],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?)),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut truncated = rows.len() > CANDIDATE_FILES;
    let mut remaining = VERIFY_BYTES;
    let mut hits = Vec::new();
    let mut verified = 0;
    let mut fetch = db.prepare_cached("SELECT source FROM file WHERE repo=?1 AND path=?2")?;
    'files: for (path, bytes) in rows.into_iter().take(CANDIDATE_FILES) {
        if bytes > remaining {
            truncated = true;
            continue;
        }
        remaining -= bytes;
        verified += 1;
        let source: String = fetch.query_row(params![repo, path], |row| row.get(0))?;
        for (i, line) in source.lines().enumerate() {
            if let Some(hit) = make_hit(line, &needle, i + 1, &path) {
                if hits.len() == s.limit {
                    truncated = true;
                    break 'files;
                }
                hits.push(hit)
            }
        }
    }
    Ok(
        json!({"matches":hits,"indexedSourceFiles":count,"verifiedCandidateFiles":verified,"verifiedSourceBytes":VERIFY_BYTES-remaining,"candidateFileCap":CANDIDATE_FILES,"verificationByteCap":VERIFY_BYTES,"truncated":truncated,"mode":"case-folded literal; one result per matching line in retained snapshots"}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_search_is_not_a_false_empty_and_handler_is_reset() {
        let db = Connection::open_in_memory().unwrap();
        let workload = || -> Result<i64> {
            Ok(db.query_row("WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<2000) SELECT sum(i) FROM n",[],|r|r.get(0))?)
        };
        let err = with_vm_budget(&db, 2, 100, workload).unwrap_err();
        assert!(err.to_string().contains("work budget"));
        assert_eq!(workload().unwrap(), 2001000);
    }
}
