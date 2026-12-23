//! Bounded incoming-site view of a single published repository. This is not a
//! name-based call resolver, and site counts do not measure runtime frequency.
use super::{Def, Reader};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, Row};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const ROOTS: usize = 8;
const SITES: usize = 96;
const PER_ROOT: usize = 24;
const HINT_SAMPLE: usize = 512;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    id: String,
    name: String,
    kind: String,
    file_path: String,
    line: u32,
}

fn identity(row: &Row<'_>) -> rusqlite::Result<Identity> {
    Ok(Identity {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        file_path: row.get(3)?,
        line: row.get(4)?,
    })
}

fn bounded_node(row: &Row<'_>) -> Result<Identity> {
    // Limit borrowed values before cloning, not after materializing groups.
    for (i, cap) in [1024, 256, 64, 1024].into_iter().enumerate() {
        ensure!(
            row.get_ref(i)?.as_bytes()?.len() <= cap,
            "navigation identity exceeds limit"
        );
    }
    Ok(identity(row)?)
}

type Location = (Option<u32>, Option<u32>);
type Witnesses = BTreeMap<Location, BTreeSet<&'static str>>;
fn provenance(s: &str) -> &'static str {
    match s {
        "scip" => "scip",
        "tree-sitter" => "tree-sitter",
        "heuristic" => "heuristic",
        _ => "other",
    }
}

type GroupKey = (Identity, String, Option<String>);

fn groups(db: &Connection, repo: &str, roots: Vec<Identity>, mut truncated: bool) -> Result<Value> {
    let qualifier = crate::edge_semantics::qualifier_sql(db)?;
    let qualified =
        qualifier != "NULL" && crate::edge_semantics::has_published_qualifiers(db, repo)?;
    let qualifier = if qualified { qualifier } else { "NULL".into() };
    // edge_in supplies the bounded index range. No all-repository count or join
    // over the entire incoming set just to establish that another row exists.
    let mut statement = db.prepare_cached(&format!(
        "WITH incoming AS MATERIALIZED(
        SELECT e.src,e.kind,e.line,e.col,e.provenance,{qualifier} semantics
        FROM edge e INDEXED BY edge_in WHERE e.repo=?1 AND e.dst=?2
        ORDER BY e.kind,e.rowid LIMIT ?3)
        SELECT n.id,n.name,n.kind,n.path,n.start_line,i.kind,i.line,i.col,i.provenance,i.semantics
        FROM incoming i LEFT JOIN node n ON n.repo=?1 AND n.id=i.src ORDER BY i.kind,i.src,i.line,i.col"
    ))?;
    let mut remaining = SITES;
    let mut outputs = Vec::new();
    for root in roots {
        let cap = remaining.min(PER_ROOT);
        let mut rows = statement.query(params![repo, root.id, cap + 1])?;
        let mut sites = BTreeMap::<GroupKey, Witnesses>::new();
        let mut n = 0;
        let mut cut = false;
        while let Some(row) = rows.next()? {
            if n == cap {
                cut = true;
                break;
            }
            n += 1;
            ensure!(
                !matches!(row.get_ref(0)?, rusqlite::types::ValueRef::Null),
                "missing indexed caller identity"
            );
            let raw_kind = row.get_ref(5)?.as_str()?;
            if raw_kind == "contains" {
                continue;
            }
            ensure!(raw_kind.len() <= 80, "relation kind exceeds limit");
            let source = bounded_node(row)?;
            let kind = if raw_kind == "function_ref" {
                "references"
            } else {
                raw_kind
            };
            let semantics: Option<String> = row.get(9)?;
            let prov = provenance(row.get_ref(8)?.as_str()?);
            sites
                .entry((source, kind.into(), semantics))
                .or_default()
                .entry((row.get(6)?, row.get(7)?))
                .or_default()
                .insert(prov);
        }
        remaining -= n;
        truncated |= cut;
        let self_site = sites.iter().any(|((s, k, sem), w)| {
            s.id == root.id
                && k == "calls"
                && sem.is_none()
                && w.keys()
                    .any(|(l, c)| l.is_some_and(|n| n > 0) && c.is_some())
        });
        let groups=sites.into_iter().map(|((source,kind,semantics),w)|{
            let complete=w.keys().filter(|(l,c)|l.is_some_and(|n|n>0)&&c.is_some()).count();
            let locations=w.into_iter().map(|((line,column),provenance)|json!({"line":line,"column":column,"provenance":provenance})).collect::<Vec<_>>();
            json!({"source":source,"kind":kind,"semantics":semantics,"count":complete,"sites":locations,"unlocatedEvidence":locations.len()-complete})
        }).collect::<Vec<_>>();
        outputs.push(json!({"root":root,"recordedSelfCallSitePresent":self_site,"incoming":groups,"truncated":cut}));
    }
    let ambiguous = outputs.len() > 1;
    Ok(
        json!({"groups":outputs,"multipleDefinitions":ambiguous,"truncated":truncated,
        "heuristicSitesQualified":qualified,
        "meaning":"observed explicit indexed sites in this repository only; does not resolve deferred SCIP refs or prove direct execution"}),
    )
}

fn from_def(d: Def) -> Result<Identity> {
    ensure!(
        d.id.len() <= 1024
            && d.name.len() <= 256
            && d.kind.len() <= 64
            && d.file_path.len() <= 1024,
        "navigation identity exceeds limit"
    );
    Ok(Identity {
        id: d.id,
        name: d.name,
        kind: d.kind,
        file_path: d.file_path,
        line: d.start_line,
    })
}

pub(super) fn named(
    db: &Connection,
    repo: &str,
    q: &str,
    reader: &mut impl Reader,
) -> Result<Value> {
    ensure!(!q.trim().is_empty(), "symbol required");
    let mut roots = reader.exact(q)?;
    roots.retain(|d| !matches!(d.kind.as_str(), "file" | "import" | "export"));
    let partial = roots.len() > ROOTS || reader.incomplete();
    roots.truncate(ROOTS);
    roots.sort_by(|a, b| {
        (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
    });
    groups(
        db,
        repo,
        roots
            .into_iter()
            .map(from_def)
            .collect::<Result<Vec<_>>>()?,
        partial,
    )
}

pub(super) fn expand(db: &Connection, repo: &str, id: &str) -> Result<Value> {
    ensure!(
        !id.is_empty() && id.len() <= 1024,
        "exact indexed identity required"
    );
    let mut stmt =
        db.prepare_cached("SELECT id,name,kind,path,start_line FROM node WHERE repo=? AND id=?")?;
    let mut rows = stmt.query([repo, id])?;
    let root = bounded_node(
        rows.next()?
            .context("indexed identity is not present at this revision")?,
    )?;
    groups(db, repo, vec![root], false)
}

/// Suggest a useful *example* from a bounded observed slice. A limited slice
/// cannot claim the globally most-called symbol.
pub(super) fn hint(db: &Connection, repo: &str) -> Result<Value> {
    let mut count = 0usize;
    let mut sample = BTreeMap::<String, usize>::new();
    // The sample is restricted by the repository index and includes skipped rows.
    let mut stmt = db.prepare_cached(
        "SELECT dst,kind FROM edge INDEXED BY edge_in WHERE repo=? ORDER BY dst,kind,rowid LIMIT ?",
    )?;
    let mut rows = stmt.query(params![repo, HINT_SAMPLE + 1])?;
    let mut truncated = false;
    while let Some(row) = rows.next()? {
        if count == HINT_SAMPLE {
            truncated = true;
            break;
        }
        count += 1;
        if row.get_ref(1)?.as_str()? == "calls" {
            if row.get_ref(0)?.as_bytes()?.len() > 1024 {
                truncated = true;
                continue;
            }
            *sample.entry(row.get(0)?).or_default() += 1;
        }
    }
    let mut candidates = Vec::new();
    let mut node =
        db.prepare_cached("SELECT id,name,kind,path,start_line FROM node WHERE repo=? AND id=?")?;
    for (id, count) in sample {
        let mut rows = node.query([repo, &id])?;
        let Some(row) = rows.next()? else {
            truncated = true;
            continue;
        };
        let Ok(n) = bounded_node(row) else {
            truncated = true;
            continue;
        };
        if !matches!(n.kind.as_str(), "method" | "function")
            || n.name.len() > 32
            || n.name.is_empty()
            || !n
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            continue;
        }
        let third_party = n
            .file_path
            .split('/')
            .any(|p| matches!(p, "vendor" | "deps" | "third_party" | "node_modules"));
        candidates.push((third_party, std::cmp::Reverse(count), n));
    }
    candidates.sort();
    let name = candidates.first().map(|(_, _, n)| n.name.as_str());
    Ok(
        json!({"symbol":name,"truncated":truncated,"meaning":"example from bounded explicit edge sample, not global frequency"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Edge, GraphFile, Node, Snapshot, Store};
    use serde_json::json;
    fn node(id: &str, path: &str, name: &str, kind: &str) -> Node {
        Node {
            id: id.into(),
            name: name.into(),
            kind: kind.into(),
            qualified_name: name.into(),
            file_path: path.into(),
            language: "typescript".into(),
            start_line: 1,
            end_line: 100,
            ..Node::default()
        }
    }
    fn edge(from: &str, to: &str, line: Option<u32>, kind: &str, prov: &str) -> Edge {
        Edge {
            source: from.into(),
            target: to.into(),
            kind: kind.into(),
            line,
            column: Some(0),
            provenance: prov.into(),
            ..Default::default()
        }
    }
    fn archive() -> Store {
        let mut s = Store::memory().unwrap();
        let f = |path: &str, nodes, edges| GraphFile {
            path: path.into(),
            language: "typescript".into(),
            nodes,
            edges,
            ..GraphFile::default()
        };
        let mut roots = vec![
            node("a", "own.ts", "work", "function"),
            node("b", "own.ts", "work", "class"),
            node("x", "own.ts", "caller", "function"),
            node("y", "own.ts", "other", "function"),
        ];
        let mut relations = vec![
            edge("x", "a", Some(2), "calls", "heuristic"),
            edge("x", "a", Some(2), "calls", "scip"),
            edge("x", "a", Some(3), "calls", "heuristic"),
            edge("a", "a", Some(1), "calls", "heuristic"),
            edge("y", "b", Some(8), "references", "tree-sitter"),
            edge("x", "a", None, "calls", "heuristic"),
        ];
        let mut dispatch = edge("x", "a", Some(7), "calls", "heuristic");
        dispatch.metadata = json!({"synthesizedBy":"redux-thunk"});
        relations.push(dispatch);
        relations.push(edge("y", "b", Some(9), "function_ref", "scip"));
        roots.push(node("caller", "own.ts", "decoy", "function"));
        let fs = vec![
            f("own.ts", roots, relations),
            f(
                "vendor/lib.ts",
                vec![
                    node("v", "vendor/lib.ts", "vendored", "function"),
                    node("z", "vendor/lib.ts", "z", "function"),
                ],
                (1..20)
                    .map(|i| edge("z", "v", Some(i), "calls", "heuristic"))
                    .collect(),
            ),
        ];
        for repo in ["main", "other"] {
            s.replace(&Snapshot {
                repo: repo.into(),
                revision: "one".into(),
                files: fs.clone(),
            })
            .unwrap();
        }
        s
    }
    #[test]
    fn exact_roots_group_observed_sites_and_pin_expansion() {
        let s = archive();
        let read = |a| s.query(Some("main"), "symbol_uses", &a);
        let v = read(json!({"query":"work","graph":true})).unwrap();
        assert_eq!(v["multipleDefinitions"], true);
        assert_eq!(v["groups"].as_array().unwrap().len(), 2);
        let a = &v["groups"][0];
        let b = &v["groups"][1];
        assert_eq!(a["root"]["id"], "a");
        assert_eq!(b["root"]["id"], "b");
        assert_eq!(a["recordedSelfCallSitePresent"], true);
        let direct = a["incoming"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["source"]["id"] == "x" && r["semantics"].is_null())
            .unwrap();
        assert_eq!(direct["count"], 2);
        assert_eq!(direct["unlocatedEvidence"], 1);
        assert!(direct["sites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["provenance"] == json!(["heuristic", "scip"])));
        assert!(a["incoming"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["semantics"] == "redux-thunk-dispatch"));
        assert_eq!(b["incoming"][0]["kind"], "references");
        assert_eq!(b["incoming"][0]["count"], 2);
        assert_eq!(
            read(json!({"query":"a","expand":true,"atRevision":"one"})).unwrap()["groups"],
            json!([a])
        );
        for a in [
            json!({"query":"work","expand":true,"atRevision":"one"}),
            json!({"query":"a","expand":true}),
            json!({"query":"a","expand":true,"atRevision":"two"}),
            json!({"query":"work","graph":true,"suggest":true}),
            json!({"query":"work","graph":"true"}),
            json!({"query":"work","hint":true}),
            json!({"query":" ","graph":true}),
        ] {
            assert!(read(a).is_err());
        }
        assert_eq!(
            read(json!({"query":"missing","graph":true})).unwrap()["groups"],
            json!([])
        );
        assert_eq!(
            read(json!({"query":"","hint":true})).unwrap()["symbol"],
            "work"
        );
        // A surviving qualifier table row does not certify publication.
        s.db.execute(
            "DELETE FROM qualified_call_publication WHERE repo='main'",
            [],
        )
        .unwrap();
        let unqualified = read(json!({"query":"work","graph":true})).unwrap();
        assert_eq!(unqualified["heuristicSitesQualified"], false);
        let incoming = unqualified["groups"][0]["incoming"].as_array().unwrap();
        assert!(incoming.iter().all(|r| r["semantics"].is_null()));
        assert!(incoming.iter().any(|r| r["sites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|site| site["line"] == 7)));
        let sibling = s
            .query(
                Some("other"),
                "symbol_uses",
                &json!({"query":"work","graph":true}),
            )
            .unwrap();
        assert_eq!(sibling["heuristicSitesQualified"], true);
        assert!(sibling["groups"][0]["incoming"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["semantics"] == "redux-thunk-dispatch"));
    }
    #[test]
    fn damaged_source_id_refuses_read_and_containment_rows_consume_window() {
        let s = archive();
        // Disposable snapshot damage control, not a source/body parity case.
        s.db.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO edge VALUES('main','missing','a','calls',1,0,'heuristic')").unwrap();
        assert!(s
            .query(
                Some("main"),
                "symbol_uses",
                &json!({"query":"work","graph":true})
            )
            .is_err());

        let mut s = Store::memory().unwrap();
        let path = "scope.ts";
        let a = node("target", path, "target", "function");
        let p = node("owner", path, "owner", "class");
        let e = (0..60)
            .map(|i| edge("owner", "target", Some(i), "contains", "tree-sitter"))
            .collect();
        s.replace(&Snapshot {
            repo: "r".into(),
            revision: "one".into(),
            files: vec![GraphFile {
                path: path.into(),
                language: "typescript".into(),
                nodes: vec![a, p],
                edges: e,
                ..Default::default()
            }],
        })
        .unwrap();
        let v = s
            .query(
                Some("r"),
                "symbol_uses",
                &json!({"query":"target","graph":true}),
            )
            .unwrap();
        assert_eq!(v["groups"][0]["incoming"], json!([]));
        assert_eq!(v["groups"][0]["truncated"], true);
        assert!(s
            .query(Some("r"), "symbol_uses", &json!({"query":"","hint":true}))
            .unwrap()["symbol"]
            .is_null());
    }

    #[test]
    fn compact_reply_cap_refuses_oversized_graph_metadata() {
        let mut s = Store::memory().unwrap();
        let path = format!("a{}.ts", "🌍".repeat(220));
        // Retained source does not enter navigation. Escape-heavy display names
        // exercise serialized-envelope cap using actual snapshot query.
        let mut nodes = vec![node("target", &path, "target", "function")];
        let mut edges = vec![];
        for i in 0..24 {
            let id = format!("{i}{}", "\"".repeat(300));
            nodes.push(node(&id, &path, &"\"".repeat(120), "function"));
            edges.push(edge(&id, "target", Some(i + 1), "calls", "heuristic"));
        }
        let huge_revision = format!("rev{}", "\n".repeat(260 * 1024));
        s.replace(&Snapshot {
            repo: "r".into(),
            revision: huge_revision,
            files: vec![GraphFile {
                path,
                language: "typescript".into(),
                nodes,
                edges,
                ..Default::default()
            }],
        })
        .unwrap();
        assert!(s
            .query(
                Some("r"),
                "symbol_uses",
                &json!({"query":"target","graph":true})
            )
            .is_err());
    }
    #[test]
    fn bounded_windows_report_partial_instead_of_false_complete_counts() {
        let mut s = Store::memory().unwrap();
        let path = "all.ts";
        let mut nodes = vec![node("caller", path, "caller", "function")];
        let mut edges = vec![];
        for i in 0..10 {
            let id = format!("root{i}");
            nodes.push(node(&id, path, "many", "function"));
            for line in 1..=90 {
                edges.push(edge("caller", &id, Some(line), "calls", "heuristic"));
            }
        }
        s.replace(&Snapshot {
            repo: "wide".into(),
            revision: "one".into(),
            files: vec![GraphFile {
                path: path.into(),
                language: "typescript".into(),
                nodes,
                edges,
                ..Default::default()
            }],
        })
        .unwrap();
        let q = |a| s.query(Some("wide"), "symbol_uses", &a).unwrap();
        let v = q(json!({"query":"many","graph":true}));
        assert_eq!(v["groups"].as_array().unwrap().len(), ROOTS);
        assert_eq!(v["truncated"], true);
        assert!(v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["truncated"] == true));
        let n: usize = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["incoming"].as_array().unwrap())
            .map(|g| g["count"].as_u64().unwrap() as usize)
            .sum();
        assert_eq!(n, SITES);
        assert_eq!(q(json!({"query":"","hint":true}))["truncated"], true);
    }
}
