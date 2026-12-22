//! Supplemental navigation qualifiers for heuristic edges. Use durable site
//! identity, not SQLite's anonymous rowid (which VACUUM is free to change).
use crate::Edge;
use anyhow::Result;
use rusqlite::{params, Connection};

impl Edge {
    /// A vendor-compatible call-shaped edge can describe a set of possible
    /// implementations, rather than a source expression invoking any one of them.
    pub fn dispatch_semantics(&self) -> Option<&'static str> {
        if self.kind != "calls" || self.provenance != "heuristic" {
            return None;
        }
        match self.metadata["dispatch"].as_str()? {
            "possible-virtual" => Some("possible-virtual"),
            "declared-signature"
                if self.metadata["basis"] == "ts-callable-type-property"
                    && self.metadata["runtimeVerified"] == false =>
            {
                Some("declared-signature")
            }
            _ => None,
        }
    }
}

pub(crate) fn prepare(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS virtual_site (
        repo TEXT NOT NULL REFERENCES repo(id) ON DELETE CASCADE,
        src TEXT NOT NULL, dst TEXT NOT NULL, line INTEGER NOT NULL, col INTEGER NOT NULL,
        PRIMARY KEY(repo,src,dst,line,col)) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS contract_site (
          repo TEXT NOT NULL REFERENCES repo(id) ON DELETE CASCADE,
          src TEXT NOT NULL,dst TEXT NOT NULL,line INTEGER NOT NULL,col INTEGER NOT NULL,
          PRIMARY KEY(repo,src,dst,line,col)) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS qualified_call_publication(
          repo TEXT PRIMARY KEY REFERENCES repo(id) ON DELETE CASCADE,
          revision TEXT NOT NULL) WITHOUT ROWID",
    )?;
    Ok(())
}

/// Written in the transaction that reconstructs *all* per-site qualifiers.
/// A newer writer merely opening an old archive is not publication evidence.
pub(crate) fn mark_published(db: &Connection, repo: &str, revision: &str) -> Result<()> {
    db.execute(
        "INSERT INTO qualified_call_publication VALUES(?,?)",
        params![repo, revision],
    )?;
    Ok(())
}

pub(crate) fn has_published_qualifiers(db: &Connection, repo: &str) -> Result<bool> {
    let has: bool=db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='qualified_call_publication')",[], |r|r.get(0))?;
    if !has {
        return Ok(false);
    }
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM repo JOIN qualified_call_publication q ON q.repo=repo.id AND q.revision=repo.revision WHERE repo.id=?)",[repo],|r|r.get(0))?)
}

pub(crate) fn record(db: &Connection, repo: &str, e: &Edge) -> Result<()> {
    if let Some(tag) = e.dispatch_semantics() {
        let sql = if tag == "declared-signature" {
            "INSERT OR IGNORE INTO contract_site VALUES(?,?,?,?,?)"
        } else {
            "INSERT OR IGNORE INTO virtual_site VALUES(?,?,?,?,?)"
        };
        db.prepare_cached(sql)?.execute(params![
            repo,
            e.source,
            e.target,
            e.line.map_or(-1, i64::from),
            e.column.map_or(-1, i64::from)
        ])?;
    }
    Ok(())
}

/// SQL expression for the normalized local edge aliased to `e`. Very old
/// read-only archives need no table migration to remain queryable. When two
/// facts occupy an identical site, label it possible rather than overclaim.
pub(crate) fn qualifier_sql(db: &Connection) -> Result<&'static str> {
    let present: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='virtual_site')",
        [],
        |r| r.get(0),
    )?;
    let contract: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='contract_site')",
        [],
        |r| r.get(0),
    )?;
    Ok(if present && contract {
        "CASE WHEN e.kind='calls' AND e.provenance='heuristic' THEN CASE WHEN EXISTS(SELECT 1 FROM contract_site s WHERE s.repo=e.repo AND s.src=e.src AND s.dst=e.dst AND s.line=coalesce(e.line,-1) AND s.col=coalesce(e.col,-1)) THEN 'declared-signature' WHEN EXISTS(SELECT 1 FROM virtual_site v WHERE v.repo=e.repo AND v.src=e.src AND v.dst=e.dst AND v.line=coalesce(e.line,-1) AND v.col=coalesce(e.col,-1)) THEN 'possible-virtual' END END"
    } else if present {
        "CASE WHEN e.kind='calls' AND e.provenance='heuristic' AND EXISTS(SELECT 1 FROM virtual_site AS v WHERE v.repo=e.repo AND v.src=e.src AND v.dst=e.dst AND v.line=coalesce(e.line,-1) AND v.col=coalesce(e.col,-1)) THEN 'possible-virtual' END"
    } else {
        "NULL"
    })
}
