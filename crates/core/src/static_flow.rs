//! Bounded witnesses of ordinary local source calls, not runtime execution.
use crate::{edge_semantics, explore_budget};
use anyhow::Result;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const HOPS: usize = 3;
const PER_NODE: usize = 12;
const TOTAL_ROWS: usize = 72;
const TOTAL_QUERIES: usize = 32;
const ID_LIMIT: usize = 1024;
const NAME_LIMIT: usize = 256;

#[derive(Clone, Debug)]
pub(crate) struct Definition {
    pub(crate) id: String,
    pub(crate) start: u32,
    pub(crate) end: u32,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Hop {
    from: String,
    to: String,
    line: u32,
    column: u32,
}
struct Fuel {
    rows: usize,
    queries: usize,
}
enum Search {
    Missing,
    Unique(Vec<Hop>),
    Uncertain,
}
pub(crate) fn js(lang: &str) -> bool {
    matches!(lang, "typescript" | "javascript" | "tsx" | "jsx")
}
fn identifier(word: &str) -> bool {
    let mut chars = word.chars();
    word.len() <= NAME_LIMIT
        && chars
            .next()
            .is_some_and(|c| c == '_' || c == '$' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c == '$' || c.is_alphanumeric())
}
pub(crate) fn names(query: &str) -> Option<(&str, &str)> {
    let mut words = query.split_whitespace();
    let a = words.next()?;
    let b = words.next()?;
    (words.next().is_none() && a != b && identifier(a) && identifier(b)).then_some((a, b))
}
pub(crate) fn definition(db: &Connection, repo: &str, name: &str) -> Result<Option<Definition>> {
    let mut stmt = db.prepare_cached("SELECT id,language,start_line,end_line FROM node WHERE repo=?1 AND name=?2 AND kind='function' LIMIT 2")?;
    let mut rows = stmt.query(params![repo, name])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    if row.get_ref(0)?.as_bytes()?.len() > ID_LIMIT || !js(row.get_ref(1)?.as_str()?) {
        return Ok(None);
    }
    let def = Definition {
        id: row.get(0)?,
        start: row.get(2)?,
        end: row.get(3)?,
    };
    if rows.next()?.is_some() || def.start == 0 || def.end < def.start {
        return Ok(None);
    }
    Ok(Some(def))
}

/// One row-range at a time; limits apply before qualification, joins or deduplication.
/// A competing destination at the same coordinates invalidates the entire site.
fn next_sites(
    db: &Connection,
    repo: &str,
    from: &Definition,
    fuel: &mut Fuel,
) -> Result<Option<Vec<(Definition, Hop)>>> {
    if fuel.rows == 0 || fuel.queries == 0 {
        return Ok(None);
    }
    fuel.queries -= 1;
    let limit = fuel.rows.min(PER_NODE);
    let qualifier = edge_semantics::qualifier_sql(db)?;
    let mut stmt = db.prepare_cached(&format!("WITH sites AS MATERIALIZED(SELECT repo,src,dst,kind,line,col,provenance FROM edge INDEXED BY edge_out WHERE repo=?1 AND src=?2 AND kind='calls' ORDER BY rowid LIMIT ?3) SELECT e.dst,e.line,e.col,e.provenance,n.kind,n.language,n.start_line,n.end_line,d.certified,{qualifier} FROM sites e LEFT JOIN node n ON n.repo=?1 AND n.id=e.dst LEFT JOIN direct_call_site d ON d.repo=?1 AND d.src=?2 AND d.dst=e.dst AND d.line=e.line AND d.col=e.col"))?;
    let mut rows = stmt.query(params![repo, &from.id, limit + 1])?;
    let mut coords: BTreeMap<(u32, u32), Vec<(Definition, bool)>> = BTreeMap::new();
    let mut count = 0;
    while let Some(row) = rows.next()? {
        if count == limit {
            return Ok(None);
        }
        count += 1;
        fuel.rows -= 1;
        if row.get_ref(0)?.as_bytes()?.len() > ID_LIMIT
            || matches!(row.get_ref(4)?, rusqlite::types::ValueRef::Null)
        {
            return Ok(None);
        }
        let (Some(line), Some(column)) =
            (row.get::<_, Option<u32>>(1)?, row.get::<_, Option<u32>>(2)?)
        else {
            continue;
        };
        if !(from.start..=from.end).contains(&line) {
            continue;
        }
        let def = Definition {
            id: row.get(0)?,
            start: row.get(6)?,
            end: row.get(7)?,
        };
        let supported = row.get_ref(3)?.as_str()? == "heuristic"
            && row.get_ref(4)?.as_str()? == "function"
            && js(row.get_ref(5)?.as_str()?)
            && def.start > 0
            && def.end >= def.start
            && row.get::<_, Option<bool>>(8)? == Some(true)
            && row.get::<_, Option<String>>(9)?.is_none();
        coords
            .entry((line, column))
            .or_default()
            .push((def, supported));
    }
    let mut links = BTreeMap::new();
    for ((line, column), entries) in coords {
        let Some((def, true)) = entries.first() else {
            continue;
        };
        if def.id == from.id
            || entries.len() != 1
            || entries.iter().any(|(d, ok)| !ok || d.id != def.id)
        {
            continue;
        }
        let hop = Hop {
            from: from.id.clone(),
            to: def.id.clone(),
            line,
            column,
        };
        // BTreeMap coordinates are ordered: retain earliest site for a declaration pair.
        links
            .entry(def.id.clone())
            .or_insert_with(|| (def.clone(), hop));
    }
    Ok(Some(links.into_values().collect()))
}
fn shortest(
    db: &Connection,
    repo: &str,
    start: &Definition,
    end: &Definition,
    fuel: &mut Fuel,
) -> Result<Search> {
    let mut queue = VecDeque::from([(start.clone(), Vec::<Hop>::new())]);
    let mut found: Option<Vec<Hop>> = None;
    while let Some((from, path)) = queue.pop_front() {
        if path.len() >= HOPS || found.as_ref().is_some_and(|p| path.len() >= p.len()) {
            continue;
        }
        let Some(steps) = next_sites(db, repo, &from, fuel)? else {
            return Ok(Search::Uncertain);
        };
        for (next, hop) in steps {
            if next.id == start.id || path.iter().any(|h| h.to == next.id) {
                continue;
            }
            let mut witness = path.clone();
            witness.push(hop);
            if next.id == end.id {
                if found.is_some() {
                    return Ok(Search::Uncertain);
                }
                found = Some(witness);
            } else if witness.len() < HOPS && found.as_ref().is_none_or(|p| witness.len() < p.len())
            {
                queue.push_back((next, witness));
            }
        }
    }
    Ok(found.map_or(Search::Missing, Search::Unique))
}
pub(crate) fn append(
    db: &Connection,
    repo: &str,
    query: &str,
    result: &mut Value,
    limit: usize,
) -> Result<()> {
    let Some((a, b)) = names(query) else {
        return Ok(());
    };
    if !edge_semantics::has_published_qualifiers(db, repo)?
        || !crate::repository::has_table(db, "direct_call_site")?
    {
        return Ok(());
    }
    let (Some(a), Some(b)) = (definition(db, repo, a)?, definition(db, repo, b)?) else {
        return Ok(());
    };
    let retained: BTreeSet<&str> = result["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["repo"] == repo)
        .filter_map(|n| n["id"].as_str())
        .collect();
    if !retained.contains(a.id.as_str()) || !retained.contains(b.id.as_str()) {
        return Ok(());
    }
    let mut fuel = Fuel {
        rows: TOTAL_ROWS,
        queries: TOTAL_QUERIES,
    };
    let left = shortest(db, repo, &a, &b, &mut fuel)?;
    if matches!(left, Search::Uncertain) {
        return Ok(());
    }
    let right = shortest(db, repo, &b, &a, &mut fuel)?;
    let path = match (left, right) {
        (Search::Unique(p), Search::Missing) | (Search::Missing, Search::Unique(p)) => p,
        _ => return Ok(()),
    };
    if path.len() < 2
        || path
            .iter()
            .any(|h| !retained.contains(h.from.as_str()) || !retained.contains(h.to.as_str()))
    {
        return Ok(());
    }
    result["staticFlow"] = json!({"repo":repo,"kind":"ordinary-indexed-call-path","runtimeVerified":false,"sites":path});
    if !explore_budget::fits(result, limit) {
        result
            .as_object_mut()
            .expect("explore object")
            .remove("staticFlow");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edge, GraphFile, Node, Snapshot, Store};

    fn node(id: &str, name: &str) -> Node {
        Node {
            id: id.into(),
            name: name.into(),
            qualified_name: name.into(),
            file_path: "code.ts".into(),
            language: "typescript".into(),
            kind: "function".into(),
            start_line: 1,
            end_line: 12,
            ..Default::default()
        }
    }
    fn direct(from: &str, to: &str, line: u32, col: u32) -> Edge {
        Edge {
            source: from.into(),
            target: to.into(),
            kind: "calls".into(),
            line: Some(line),
            column: Some(col),
            provenance: "heuristic".into(),
            metadata: json!({"basis":"same-file","ordinaryDirect":true}),
        }
    }
    fn nodes() -> Vec<Node> {
        vec![
            node("a", "alpha"),
            node("b", "middle"),
            node("c", "omega"),
            node("d", "other"),
        ]
    }
    fn chain() -> Vec<Edge> {
        vec![direct("a", "b", 2, 4), direct("b", "c", 3, 8)]
    }
    fn archive(nodes: Vec<Node>, edges: Vec<Edge>) -> Store {
        let mut s = Store::memory().unwrap();
        s.replace(&Snapshot {
            repo: "r".into(),
            revision: "one".into(),
            files: vec![GraphFile {
                path: "code.ts".into(),
                language: "typescript".into(),
                nodes,
                edges,
                ..Default::default()
            }],
        })
        .unwrap();
        s
    }
    fn view(ids: &[&str]) -> Value {
        json!({"repo":"r","nodes":ids.iter().map(|id|json!({"repo":"r","id":id})).collect::<Vec<_>>(),"untouched":true})
    }
    fn evidence(s: &Store, query: &str, ids: &[&str], limit: usize) -> Value {
        let mut result = view(ids);
        append(&s.db, "r", query, &mut result, limit).unwrap();
        assert_eq!(result["untouched"], true);
        result["staticFlow"].clone()
    }
    const ALL: &[&str] = &["a", "b", "c", "d"];
    #[test]
    fn unique_certified_flow_has_actual_sites_and_query_order_is_not_direction() {
        let mut edges = chain();
        edges.push(direct("a", "b", 2, 1));
        let s = archive(nodes(), edges);
        let f = evidence(&s, "alpha omega", ALL, 4096);
        assert_eq!(
            f["sites"],
            json!([{"from":"a","to":"b","line":2,"column":1},{"from":"b","to":"c","line":3,"column":8}])
        );
        assert_eq!(f["runtimeVerified"], false);
        assert_eq!(f, evidence(&s, "omega alpha", ALL, 4096));
        assert!(evidence(&s, "alpha omega", &["a", "c"], 4096).is_null());
        assert!(evidence(&s, "alpha omega", ALL, 64).is_null());
        for query in [
            "alpha",
            "alpha alpha",
            "alpha omega other",
            "alpha.* omega",
            "Alpha omega",
        ] {
            assert!(evidence(&s, query, ALL, 4096).is_null());
        }
    }
    #[test]
    fn denies_competing_paths_sites_and_non_direct_or_old_evidence() {
        let mut diamond = chain();
        diamond.extend([direct("a", "d", 4, 2), direct("d", "c", 5, 2)]);
        let mut direct_short = chain();
        direct_short.push(direct("a", "c", 5, 2));
        let mut reverse = chain();
        reverse.push(direct("c", "a", 5, 2));
        let mut collision = chain();
        collision.push(direct("a", "d", 2, 4));
        let mut unmarked = chain();
        unmarked[0].metadata = json!({"basis":"same-file"});
        let mut uncertain = chain();
        uncertain[0].metadata = json!({"basis":"spring-event"});
        let mut duplicate = chain();
        let mut raw = duplicate[0].clone();
        raw.metadata = json!({"basis":"same-file","runtimeVerified":false});
        duplicate.push(raw);
        let mut qualified = chain();
        qualified[0].metadata = json!({"basis":"same-file","dispatch":"possible-virtual"});
        let mut unlocated = chain();
        unlocated[1].column = None;
        let mut outside = chain();
        outside[1].line = Some(30);
        for edges in [
            diamond,
            direct_short,
            reverse,
            collision,
            uncertain,
            unmarked,
            duplicate,
            qualified,
            unlocated,
            outside,
        ] {
            let s = archive(nodes(), edges);
            assert!(evidence(&s, "alpha omega", ALL, 4096).is_null());
        }
        let s = archive(nodes(), chain());
        s.db.execute("DELETE FROM qualified_call_publication WHERE repo='r'", [])
            .unwrap();
        assert!(evidence(&s, "alpha omega", ALL, 4096).is_null());
        let s = archive(nodes(), chain());
        s.db.execute("DROP TABLE direct_call_site", []).unwrap();
        assert!(evidence(&s, "alpha omega", ALL, 4096).is_null());
    }
    #[test]
    fn denies_duplicate_names_foreign_language_and_bounded_prefix() {
        let mut duplicated = nodes();
        duplicated.push(node("e", "alpha"));
        let s = archive(duplicated, chain());
        assert!(evidence(&s, "alpha omega", ALL, 4096).is_null());
        let mut foreign = nodes();
        foreign[1].language = "python".into();
        let s = archive(foreign, chain());
        assert!(evidence(&s, "alpha omega", ALL, 4096).is_null());
        let mut many = chain();
        for col in 0..PER_NODE as u32 {
            many.push(direct("a", "d", 6, col));
        }
        let s = archive(nodes(), many);
        assert!(evidence(&s, "alpha omega", ALL, 4096).is_null());
        let s = archive(
            nodes(),
            vec![
                direct("a", "b", 2, 4),
                direct("b", "d", 3, 4),
                direct("d", "c", 4, 4),
            ],
        );
        assert_eq!(
            evidence(&s, "alpha omega", ALL, 4096)["sites"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
    }
}
