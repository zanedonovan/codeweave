//! Location-only evidence. A reachable test-like file is not proof a test ran.
use crate::{affected::test_name, edge_semantics, Node};
use anyhow::Result;
use rusqlite::{params, Connection, Statement};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const ROOTS: usize = 4;
const HOPS: usize = 3;
const PER_NODE: usize = 12;
const TOTAL_QUERIES: usize = 32;
const TOTAL_ROWS: usize = 72;
const ID_BYTES: usize = 1024;
const PATH_BYTES: usize = 1024;
const NAME_BYTES: usize = 256;

pub(crate) fn callable(kind: &str) -> bool {
    matches!(kind, "function" | "method" | "constructor")
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Site {
    caller_id: String,
    callee_id: String,
    caller_file: String,
    caller_name: String,
    line: u32,
    column: u32,
    provenance: String,
}

struct Fuel {
    queries: usize,
    rows: usize,
}

fn entry(
    stmt: &mut Statement<'_>,
    repo: &str,
    root: &Node,
    fuel: &mut Fuel,
) -> Result<(Option<Value>, bool)> {
    let mut queue = VecDeque::from([(root.id.clone(), Vec::<Site>::new())]);
    let mut seen = BTreeSet::from([root.id.clone()]);
    let mut direct = Vec::new();
    let mut tests = BTreeMap::new();
    let mut incomplete = false;
    while let Some((id, chain)) = queue.pop_front() {
        if fuel.queries == 0 || fuel.rows == 0 {
            incomplete = true;
            break;
        }
        fuel.queries -= 1;
        let limit = fuel.rows.min(PER_NODE);
        let mut rows = stmt.query(params![repo, id, limit + 1])?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            if count == limit {
                incomplete = true;
                break;
            }
            count += 1;
            fuel.rows -= 1;
            // Do not turn virtual dispatch, missing coordinates or an enclosing
            // file's import into a concrete call. Filter *after* indexed LIMIT
            // so arbitrarily many unsupported rows cannot exhaust the scanner.
            let (line, col, kind, blocked): (Option<u32>, Option<u32>, String, bool) =
                (row.get(3)?, row.get(4)?, row.get(6)?, row.get(9)?);
            let (Some(line), Some(column)) = (line, col) else {
                continue;
            };
            if blocked
                || !callable(&kind)
                || line == 0
                || !(row.get::<_, u32>(7)?..=row.get::<_, u32>(8)?).contains(&line)
            {
                continue;
            }
            // Inspect borrowed SQLite fields before duplicating a caller into
            // direct and multi-hop witnesses. Refuse rather than shorten IDs.
            if row.get_ref(0)?.as_bytes()?.len() > ID_BYTES
                || row.get_ref(1)?.as_bytes()?.len() > PATH_BYTES
                || row.get_ref(2)?.as_bytes()?.len() > NAME_BYTES
                || row.get_ref(5)?.as_bytes()?.len() > 64
            {
                incomplete = true;
                continue;
            }
            let site = Site {
                caller_id: row.get(0)?,
                callee_id: id.clone(),
                caller_file: row.get(1)?,
                caller_name: row.get(2)?,
                line,
                column,
                provenance: row.get(5)?,
            };
            if chain.is_empty() {
                direct.push(site.clone());
            }
            if !seen.insert(site.caller_id.clone()) {
                continue;
            }
            let mut witness = Vec::with_capacity(chain.len() + 1);
            witness.push(site.clone());
            witness.extend_from_slice(&chain);
            if test_name(&site.caller_file) {
                // BFS keeps one shortest observed concrete chain per test file.
                tests.entry(site.caller_file.clone()).or_insert_with(|| {
                    json!({
                        "file":site.caller_file,"hops":witness.len(),"calls":witness
                    })
                });
            }
            if witness.len() < HOPS {
                queue.push_back((site.caller_id, witness));
            }
        }
    }
    let item = (!direct.is_empty()).then(|| {
        json!({
            "rootId":root.id,"file":root.file_path,"name":root.name,"directCallSites":direct,
            "testFileEvidence":tests.into_values().collect::<Vec<_>>(),
            "incomplete":incomplete
        })
    });
    Ok((item, incomplete))
}

pub(crate) fn collect<'a>(
    db: &Connection,
    repo: &str,
    roots: impl Iterator<Item = &'a Node>,
) -> Result<Value> {
    let qualifier = edge_semantics::qualifier_sql(db)?;
    // Older read-only archives cannot distinguish a heuristic direct link
    // from a virtual alternative. Decline those unqualified heuristic rows.
    let qualified = qualifier != "NULL" && edge_semantics::has_published_qualifiers(db, repo)?;
    let expr = if qualified {
        format!("({qualifier}) IS NOT NULL")
    } else {
        "e.provenance='heuristic'".into()
    };
    // All equality terms belong to edge_in. SQLite can walk a single bounded
    // range in rowid order; no sort or scan of every caller before LIMIT.
    let mut stmt = db.prepare_cached(&format!(
        "SELECT e.src,n.path,n.name,e.line,e.col,e.provenance,n.kind,n.start_line,n.end_line,{expr}
        FROM edge e INDEXED BY edge_in JOIN node n ON n.repo=e.repo AND n.id=e.src
        WHERE e.repo=?1 AND e.dst=?2 AND e.kind='calls' ORDER BY e.rowid LIMIT ?3"
    ))?;
    let mut fuel = Fuel {
        queries: TOTAL_QUERIES,
        rows: TOTAL_ROWS,
    };
    let mut groups = Vec::new();
    let mut truncated = false;
    for (i, n) in roots.enumerate() {
        if i >= ROOTS || fuel.queries == 0 || fuel.rows == 0 {
            truncated = true;
            break;
        }
        if n.id.len() > ID_BYTES || n.file_path.len() > PATH_BYTES || n.name.len() > NAME_BYTES {
            truncated = true;
            continue;
        }
        let (g, cut) = entry(&mut stmt, repo, n, &mut fuel)?;
        truncated |= cut;
        groups.extend(g);
    }
    Ok(
        json!({"groups":groups,"truncated":truncated,"maxCallerHops":HOPS,"heuristicSitesQualified":qualified,
        "scope":"selected repo; materialized static call sites between callables; test-like paths on those chains only, not runtime coverage"}),
    )
}
