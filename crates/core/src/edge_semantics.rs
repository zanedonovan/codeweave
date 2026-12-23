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
        match self.metadata["dispatch"].as_str() {
            Some("possible-virtual") => Some("possible-virtual"),
            Some("declared-signature")
                if self.metadata["basis"] == "ts-callable-type-property"
                    && self.metadata["runtimeVerified"] == false =>
            {
                Some("declared-signature")
            }
            None if self.line.is_some_and(|n| n > 0)
                && self.column.is_some()
                && self.metadata["synthesizedBy"] == "redux-thunk" =>
            {
                Some("redux-thunk-dispatch")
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
        CREATE TABLE IF NOT EXISTS redux_dispatch_site (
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
        let sql = if tag == "redux-thunk-dispatch" {
            "INSERT OR IGNORE INTO redux_dispatch_site VALUES(?,?,?,?,?)"
        } else if tag == "declared-signature" {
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
pub(crate) fn qualifier_sql(db: &Connection) -> Result<String> {
    // All identifiers below are constants. Do not iterate or interpolate arbitrary
    // names from the database, and never query supplemental tables on an old reader.
    let mut available = db.prepare_cached(
        "SELECT name FROM sqlite_schema WHERE type='table' AND name IN ('virtual_site','contract_site','redux_dispatch_site')"
    )?;
    let present = available
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<std::collections::BTreeSet<_>>>()?;
    let mut cases = String::new();
    for (table, tag) in [
        ("contract_site", "declared-signature"),
        ("virtual_site", "possible-virtual"),
        ("redux_dispatch_site", "redux-thunk-dispatch"),
    ] {
        if present.contains(table) {
            cases.push_str(&format!(" WHEN EXISTS(SELECT 1 FROM {table} s WHERE s.repo=e.repo AND s.src=e.src AND s.dst=e.dst AND s.line=coalesce(e.line,-1) AND s.col=coalesce(e.col,-1)) THEN '{tag}'"));
        }
    }
    Ok(if cases.is_empty() {
        "NULL".into()
    } else {
        format!("CASE WHEN e.kind='calls' AND e.provenance='heuristic' THEN CASE{cases} END END")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn publisher_and_coordinates_required_and_virtual_or_contract_takes_priority() {
        let mut e = Edge {
            kind: "calls".into(),
            provenance: "heuristic".into(),
            line: Some(4),
            column: Some(0),
            metadata: json!({"synthesizedBy":"redux-thunk"}),
            ..Default::default()
        };
        assert_eq!(e.dispatch_semantics(), Some("redux-thunk-dispatch"));
        for (line, col, expected) in [
            (Some(0), Some(0), None),
            (None, Some(0), None),
            (Some(4), None, None),
        ] {
            e.line = line;
            e.column = col;
            assert_eq!(e.dispatch_semantics(), expected);
        }
        e.line = Some(4);
        e.column = Some(0);
        e.metadata["dispatch"] = json!("possible-virtual");
        assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
        e.metadata["dispatch"] = json!("declared-signature");
        e.metadata["basis"] = json!("ts-callable-type-property");
        e.metadata["runtimeVerified"] = json!(false);
        assert_eq!(e.dispatch_semantics(), Some("declared-signature"));
        e.metadata["dispatch"] = json!("unknown");
        assert_eq!(e.dispatch_semantics(), None);
        e.metadata = json!({"synthesizedBy":"other"});
        assert_eq!(e.dispatch_semantics(), None);
        e.metadata = json!({"synthesizedBy":"redux-thunk"});
        e.provenance = "scip".into();
        assert_eq!(e.dispatch_semantics(), None);
        e.provenance = "heuristic".into();
        e.kind = "references".into();
        assert_eq!(e.dispatch_semantics(), None);
    }
}
