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
        CREATE TABLE IF NOT EXISTS direct_call_site (
          repo TEXT NOT NULL REFERENCES repo(id) ON DELETE CASCADE,
          src TEXT NOT NULL,dst TEXT NOT NULL,line INTEGER NOT NULL,col INTEGER NOT NULL,
          certified INTEGER NOT NULL CHECK(certified IN (0,1)),
          PRIMARY KEY(repo,src,dst,line,col)) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS event_bus_site (
          repo TEXT NOT NULL REFERENCES repo(id) ON DELETE CASCADE,
          src TEXT NOT NULL,dst TEXT NOT NULL,line INTEGER NOT NULL,col INTEGER NOT NULL,
          registration_line INTEGER NOT NULL,registration_col INTEGER NOT NULL,event_key TEXT,
          certified INTEGER NOT NULL CHECK(certified IN (0,1)),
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

pub(crate) fn record(db: &Connection, repo: &str, e: &Edge, ordinary_origin: bool) -> Result<()> {
    if e.kind == "calls" && ordinary_origin {
        if let (Some(line), Some(column)) = (e.line.filter(|n| *n > 0), e.column) {
            // Negative records dominate contradictory positive evidence at the same
            // durable site; absence of a dispatch tag is not a direct certificate.
            let ordinary = ordinary_origin && e.provenance == "heuristic"
                && e.metadata.as_object().is_some_and(|m| m.len() == 2)
                && e.metadata["ordinaryDirect"] == true
                && matches!(e.metadata["basis"].as_str(), Some("same-file" | "esm-export"));
            db.prepare_cached("INSERT INTO direct_call_site VALUES(?,?,?,?,?,?) ON CONFLICT(repo,src,dst,line,col) DO UPDATE SET certified=min(certified,excluded.certified)")?.execute(params![repo,e.source,e.target,line,column,ordinary])?;
        }
    }
    if e.kind == "possible_event_callback" {
        if let (Some(line),Some(column))=(e.line.filter(|n|*n>0),e.column) {
            let reg_line=e.metadata["registrationLine"].as_u64().and_then(|n|u32::try_from(n).ok()).filter(|n|*n>0);
            let reg_col=e.metadata["registrationColumn"].as_u64().and_then(|n|u32::try_from(n).ok());
            let key=e.metadata["eventKey"].as_str().filter(|v| valid_event_key(v));
            let shape = e.metadata.as_object().is_some_and(|m| m.keys().all(|k| matches!(k.as_str(),"synthesizedBy"|"registrationExecutionVerified"|"registrationLine"|"registrationColumn"|"eventKey")) && (!m.contains_key("eventKey") || key.is_some()));
            let supported=ordinary_origin && e.provenance=="heuristic" && shape && e.metadata["synthesizedBy"]=="ts-singleton-event" && e.metadata["registrationExecutionVerified"]==false && reg_line.is_some() && reg_col.is_some();
            db.prepare_cached("INSERT INTO event_bus_site VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(repo,src,dst,line,col) DO UPDATE SET certified=CASE WHEN certified=1 AND excluded.certified=1 AND registration_line=excluded.registration_line AND registration_col=excluded.registration_col AND event_key IS excluded.event_key THEN 1 ELSE 0 END,event_key=CASE WHEN certified=1 AND excluded.certified=1 AND registration_line=excluded.registration_line AND registration_col=excluded.registration_col AND event_key IS excluded.event_key THEN event_key ELSE NULL END")?.execute(params![repo,e.source,e.target,line,column,reg_line.unwrap_or(0),reg_col.unwrap_or(0),key.filter(|_|supported),supported])?;
        }
    }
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

pub(crate) fn valid_event_key(v:&str)->bool {
    !v.is_empty() && v.len()<=128 && !v.starts_with("__") && v.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'.'|b':'|b'-')) && !["constructor","prototype","toString","toLocaleString","valueOf","hasOwnProperty","isPrototypeOf","propertyIsEnumerable"].contains(&v)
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
