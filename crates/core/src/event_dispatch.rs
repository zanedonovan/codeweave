//! Possible callback evidence between exact retained names in the local snapshot.
use crate::{edge_semantics, explore_budget, static_flow};
use anyhow::Result;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const LIMIT: usize = 8;

pub(crate) fn append(
    db: &Connection,
    repo: &str,
    query: &str,
    result: &mut Value,
    limit: usize,
) -> Result<()> {
    let Some((a, b)) = static_flow::names(query) else {
        return Ok(());
    };
    if !edge_semantics::has_published_qualifiers(db, repo)?
        || !crate::repository::has_table(db, "event_bus_site")?
    {
        return Ok(());
    }
    let (Some(a), Some(b)) = (
        static_flow::definition(db, repo, a)?,
        static_flow::definition(db, repo, b)?,
    ) else {
        return Ok(());
    };
    let visible = |id: &str| {
        result["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|n| n["repo"] == repo && n["id"] == id)
    };
    if !visible(&a.id) || !visible(&b.id) {
        return Ok(());
    }
    let mut statement=db.prepare_cached("WITH forward AS MATERIALIZED(SELECT * FROM event_bus_site WHERE repo=?1 AND src=?2 AND dst=?3 ORDER BY line,col LIMIT ?4), backward AS MATERIALIZED(SELECT * FROM event_bus_site WHERE repo=?1 AND src=?3 AND dst=?2 ORDER BY line,col LIMIT ?4), sites AS MATERIALIZED(SELECT * FROM forward UNION ALL SELECT * FROM backward) SELECT s.src,s.dst,s.line,s.col,s.registration_line,s.registration_col,s.event_key,s.certified,n.path,n.language,(f.source IS NOT NULL),r.path,r.language,(g.source IS NOT NULL),(SELECT CASE WHEN count(*)<65 AND sum(CASE WHEN dst=s.dst AND line=s.line AND col=s.col AND provenance='heuristic' THEN 1 ELSE 0 END)=1 THEN 1 ELSE 0 END FROM (SELECT dst,line,col,provenance FROM edge INDEXED BY edge_out WHERE repo=s.repo AND src=s.src AND kind='possible_event_callback' LIMIT 65)),(f.path IS NOT NULL AND g.path IS NOT NULL) FROM sites s LEFT JOIN node n ON n.repo=s.repo AND n.id=s.src LEFT JOIN file f ON f.repo=s.repo AND f.path=n.path LEFT JOIN node r ON r.repo=s.repo AND r.id=s.dst LEFT JOIN file g ON g.repo=s.repo AND g.path=r.path")?;
    let mut rows = statement.query(params![repo, &a.id, &b.id, LIMIT + 1])?;
    let mut observations = Vec::new();
    let mut seen = BTreeSet::new();
    let mut count = 0;
    while let Some(row) = rows.next()? {
        count += 1;
        if count > LIMIT {
            return Ok(());
        }
        if [8, 9, 11, 12].iter().any(|i| {
            matches!(
                row.get_ref(*i),
                Ok(rusqlite::types::ValueRef::Null) | Err(_)
            )
        }) {
            return Ok(());
        }
        if !row.get::<_, bool>(15)? {
            return Ok(());
        }
        if !row.get::<_, bool>(7)? || !row.get::<_, bool>(14)? {
            continue;
        }
        let from: String = row.get(0)?;
        let to: String = row.get(1)?;
        let (source, target) = if from == a.id && to == b.id {
            (&a, &b)
        } else if from == b.id && to == a.id {
            (&b, &a)
        } else {
            continue;
        };
        let (line, col, reg_line, reg_col): (u32, u32, u32, u32) =
            (row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?);
        if line == 0
            || reg_line == 0
            || !(source.start..=source.end).contains(&line)
            || !seen.insert((from.clone(), to.clone(), line, col))
        {
            continue;
        }
        // Bound before allocating strings from a potentially older local DB.
        if row.get_ref(8)?.as_bytes()?.len() > 1024 || row.get_ref(11)?.as_bytes()?.len() > 1024 {
            return Ok(());
        }
        let from_file: String = row.get(8)?;
        let target_file: String = row.get(11)?;
        let mut item = json!({"from":source.id,"to":target.id,"line":line,"column":col,"registration":{"filePath":target_file,"line":reg_line,"column":reg_col}});
        let key_ref = row.get_ref(6)?;
        if row.get::<_, bool>(10)?
            && row.get::<_, bool>(13)?
            && crate::display_source_allowed(&from_file, row.get_ref(9)?.as_str()?)
            && crate::display_source_allowed(&target_file, row.get_ref(12)?.as_str()?)
        {
            if let Ok(key) = key_ref.as_str() {
                if edge_semantics::valid_event_key(key) {
                    item["eventKey"] = json!(key);
                }
            }
        }
        observations.push(item);
    }
    if observations.is_empty() {
        return Ok(());
    }
    result["eventDispatch"] = json!({"repo":repo,"kind":"possible_event_callback","registrationExecutionVerified":false,"sites":observations});
    if !explore_budget::fits(result, limit) {
        result
            .as_object_mut()
            .expect("explore object")
            .remove("eventDispatch");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edge, GraphFile, Node, Snapshot, Store};
    fn graph(retained: bool, conflicting: bool) -> Store {
        let n = |id: &str, path: &str| Node {
            id: id.into(),
            kind: "function".into(),
            name: id.into(),
            qualified_name: id.into(),
            language: "typescript".into(),
            file_path: path.into(),
            start_line: 1,
            end_line: 2,
            ..Default::default()
        };
        let edge = Edge {
            source: "send".into(),
            target: "receive".into(),
            kind: "possible_event_callback".into(),
            line: Some(1),
            column: Some(4),
            provenance: "heuristic".into(),
            metadata: json!({"synthesizedBy":"ts-singleton-event","registrationExecutionVerified":false,"registrationLine":3,"registrationColumn":0,"eventKey":"invoice.settled"}),
        };
        let mut edges = vec![edge.clone()];
        if conflicting {
            let mut other = edge;
            other.metadata["registrationColumn"] = json!(7);
            edges.push(other);
        }
        let file = |path: &str, id: &str, edges: Vec<Edge>| GraphFile {
            path: path.into(),
            language: "typescript".into(),
            source: retained.then(|| "function demo(){}\n\n".into()),
            nodes: vec![n(id, path)],
            edges,
            ..Default::default()
        };
        let mut db = Store::memory().unwrap();
        db.replace(&Snapshot {
            repo: "r".into(),
            revision: "one".into(),
            files: vec![
                file("send.ts", "send", edges),
                file("receive.ts", "receive", vec![]),
            ],
        })
        .unwrap();
        db
    }
    fn result(db: &Store, ids: &[&str], limit: usize) -> Value {
        let mut v = json!({"repo":"r","nodes":ids.iter().map(|id|json!({"repo":"r","id":id})).collect::<Vec<_>>()});
        append(&db.db, "r", "send receive", &mut v, limit).unwrap();
        v["eventDispatch"].clone()
    }
    #[test]
    fn exact_current_possible_only_site_and_retention_limits() {
        let db = graph(true, false);
        let v = result(&db, &["send", "receive"], 4096);
        assert_eq!(v["registrationExecutionVerified"], false);
        assert_eq!(v["sites"][0]["eventKey"], "invoice.settled");
        assert_eq!(
            v["sites"][0]["registration"],
            json!({"filePath":"receive.ts","line":3,"column":0})
        );
        assert!(result(&db, &["send"], 4096).is_null());
        assert!(result(&db, &["send", "receive"], 64).is_null());
        let db = graph(false, false);
        let v = result(&db, &["send", "receive"], 4096);
        assert!(v["sites"][0].get("eventKey").is_none());
        db.db
            .execute("DELETE FROM qualified_call_publication WHERE repo='r'", [])
            .unwrap();
        assert!(result(&db, &["send", "receive"], 4096).is_null());
    }
    #[test]
    fn conflicting_registration_and_missing_matching_edge_are_not_certified() {
        let db = graph(true, true);
        assert!(result(&db, &["send", "receive"], 4096).is_null());
        let db = graph(true, false);
        db.db
            .execute("DELETE FROM edge WHERE kind='possible_event_callback'", [])
            .unwrap();
        assert!(result(&db, &["send", "receive"], 4096).is_null());
        let db = graph(true, false);
        db.db.execute("DROP TABLE event_bus_site", []).unwrap();
        assert!(result(&db, &["send", "receive"], 4096).is_null());
    }
}
