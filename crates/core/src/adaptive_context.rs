//! Optional adaptive presentation over a bounded, already selected snapshot.
use crate::edge_semantics;
use anyhow::Result;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Row = (String, String, String);
struct Spine {
    files: BTreeSet<String>,
    sites: [Value; 2],
}
const FILE_NODES: usize = 96;
fn named(words: &[&str], name: &str) -> bool {
    words.contains(&name)
}
fn unique(db: &Connection, repo: &str, name: &str, id: &str) -> Result<bool> {
    let mut s = db.prepare_cached("SELECT id FROM node WHERE repo=?1 AND name=?2 LIMIT 2")?;
    let ids = s
        .query_map([repo, name], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids.len() == 1 && ids[0] == id)
}
fn spine(db: &Connection, repo: &str, words: &[&str], view: &Value) -> Result<Option<Spine>> {
    if !edge_semantics::has_published_qualifiers(db, repo)? {
        return Ok(None);
    }
    let mut named_nodes = BTreeMap::new();
    for n in view["nodes"].as_array().into_iter().flatten() {
        if n["repo"] != repo || !matches!(n["kind"].as_str(), Some("method" | "function")) {
            continue;
        }
        let (Some(name), Some(id), Some(path)) =
            (n["name"].as_str(), n["id"].as_str(), n["filePath"].as_str())
        else {
            continue;
        };
        if named(words, name) && unique(db, repo, name, id)? {
            named_nodes.insert(
                id,
                (
                    path,
                    n["startLine"].as_u64().unwrap_or(0),
                    n["endLine"].as_u64().unwrap_or(0),
                ),
            );
        }
    }
    // Context selection can retain a requested method through a search hit
    // without expanding its outgoing neighbors. Read only the retained named
    // endpoints' materialized sites; never re-resolve by a name or from disk.
    let query = format!("WITH sites AS MATERIALIZED(SELECT * FROM edge WHERE repo=? AND src=? AND kind='calls' LIMIT 65) SELECT dst,line,col,{} FROM sites e", edge_semantics::qualifier_sql(db)?);
    let mut stmt = db.prepare_cached(&query)?;
    let mut links = BTreeMap::new();
    for (&from, &(_, start, end)) in &named_nodes {
        let sites = stmt
            .query_map([repo, from], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<u64>>(1)?,
                    r.get::<_, Option<u64>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if sites.len() > 64 {
            return Ok(None);
        }
        for (to, line, column, qualifier) in sites {
            let (Some(line), Some(column), None) = (line, column, qualifier) else {
                continue;
            };
            if from == to || start == 0 || !(start..=end).contains(&line) {
                continue;
            }
            let Some((&to, _)) = named_nodes.get_key_value(to.as_str()) else {
                continue;
            };
            // Repeated static sites to one definition form one link. Cite
            // the earliest source location deterministically.
            let entry = links.entry((from, to)).or_insert((line, column));
            *entry = (*entry).min((line, column));
        }
    }
    let mut chain = None;
    for (&(a, b), &(l1, c1)) in &links {
        for (&(x, c), &(l2, c2)) in &links {
            if b == x && a != c {
                if chain.is_some() {
                    return Ok(None);
                }
                let site = |from: &str, to: &str, line: u64, column: u64| json!({"from":from,"to":to,"line":line,"column":column,"kind":"calls","repo":repo});
                chain = Some(Spine {
                    files: [named_nodes[a].0, named_nodes[b].0, named_nodes[c].0]
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                    sites: [site(a, b, l1, c1), site(b, c, l2, c2)],
                });
            }
        }
    }
    Ok(chain)
}

#[derive(Default)]
struct Plan {
    keep: BTreeSet<String>,
    members: Vec<Value>,
    family: String,
}
// Require an unambiguous single family occupying this file. Ordinary mixed
// files, missing ownership, duplicate type identities or caps leave it intact.
fn file_plan(
    db: &Connection,
    repo: &str,
    path: &str,
    words: &[&str],
    spine: &BTreeSet<String>,
) -> Result<Option<Plan>> {
    let mut st = db.prepare_cached(
        "SELECT id,name,kind FROM node WHERE repo=? AND path=? ORDER BY start_line LIMIT 97",
    )?;
    let rows = st
        .query_map([repo, path], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<Row>>>()?;
    if rows.len() > FILE_NODES
        || rows.iter().any(|(i, n, k)| {
            i.len() > 1024
                || n.len() > 256
                || !matches!(
                    k.as_str(),
                    "class" | "interface" | "method" | "import" | "file"
                )
        })
    {
        return Ok(None);
    }
    let mut supers = BTreeSet::new();
    let mut bases = BTreeSet::new();
    for (id, name, _) in rows
        .iter()
        .filter(|x| matches!(x.2.as_str(), "class" | "interface"))
    {
        if !unique(db, repo, name, id)? {
            return Ok(None);
        }
        let mut q=db.prepare_cached("WITH sites AS MATERIALIZED(SELECT * FROM edge WHERE repo=? AND src=? AND kind IN ('extends','implements') LIMIT 2) SELECT t.id,t.name,CASE WHEN e.line BETWEEN n.start_line AND n.end_line AND e.col IS NOT NULL THEN t.kind ELSE 'unknown' END FROM sites e JOIN node t ON t.repo=e.repo AND t.id=e.dst JOIN node n ON n.repo=e.repo AND n.id=e.src")?;
        let parents = q
            .query_map([repo, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<Row>>>()?;
        let target = match parents.as_slice() {
            [] => {
                bases.insert(id.clone());
                id
            }
            [(t, n, k)]
                if t.len() <= 1024
                    && n.len() <= 256
                    && matches!(k.as_str(), "class" | "interface")
                    && unique(db, repo, n, t)? =>
            {
                t
            }
            _ => return Ok(None),
        };
        supers.insert(target.clone());
    }
    if supers.len() != 1 {
        return Ok(None);
    }
    let family = supers.into_iter().next().unwrap();
    // Bound input rows before deduplication (no DISTINCT over all implementers).
    let mut q=db.prepare_cached("SELECT e.src,n.kind,e.line,n.start_line,n.end_line,e.col,n.path FROM edge e JOIN node n ON n.repo=e.repo AND n.id=e.src WHERE e.repo=? AND e.dst=? AND e.kind IN ('extends','implements') LIMIT 33")?;
    let samples = q
        .query_map([repo, &family], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<u64>>(2)?,
                r.get::<_, u64>(3)?,
                r.get::<_, u64>(4)?,
                r.get::<_, Option<u64>>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if samples.len() > 32 {
        return Ok(None);
    }
    let mut spine_family = false;
    let distinct = samples
        .into_iter()
        .filter(|(id, k, l, a, b, c, _)| {
            id != &family
                && k == "class"
                && l.is_some_and(|i| (*a..=*b).contains(&i))
                && c.is_some()
        })
        .map(|r| {
            spine_family |= spine.contains(&r.6);
            r.0
        })
        .collect::<BTreeSet<_>>();
    if distinct.len() < 3
        || (!spine_family
            && !rows
                .iter()
                .any(|(id, name, _)| id == &family && named(words, name)))
    {
        return Ok(None);
    }
    let mut plan = Plan {
        family,
        ..Default::default()
    };
    for (id, name, kind) in &rows {
        if kind != "method" {
            continue;
        }
        let mut owners = db.prepare_cached(
            "SELECT src FROM edge WHERE repo=? AND dst=? AND kind='contains' LIMIT 2",
        )?;
        let owners = owners
            .query_map([repo, id], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let [owner] = owners.as_slice() else {
            return Ok(None);
        };
        if !rows
            .iter()
            .any(|r| &r.0 == owner && matches!(r.2.as_str(), "class" | "interface"))
        {
            return Ok(None);
        }
        if named(words, name) {
            if bases.contains(owner) {
                plan.keep.insert(id.clone());
            } else if unique(db, repo, name, id)? {
                return Ok(None);
            }
        }
        // Only already-indexed signatures. No raw file re-read or dynamic extraction.
        let sig: Option<String> = db.query_row(
            "SELECT substr(json_extract(data,'$.signature'),1,300) FROM node WHERE repo=? AND id=?",
            [repo, id],
            |r| r.get(0),
        )?;
        plan.members.push(json!({"name":name,"signature":sig}));
    }
    if !bases.is_empty() && plan.keep.is_empty() {
        return Ok(None);
    }
    Ok(Some(plan))
}
pub(crate) fn adapt(
    db: &Connection,
    repo: &str,
    query: &str,
    view: &mut Value,
    max: usize,
) -> Result<()> {
    let words = query.split_whitespace().take(24).collect::<Vec<_>>();
    if words.len() < 3 {
        return Ok(());
    }
    let Some(spine) = spine(db, repo, &words, view)? else {
        return Ok(());
    };
    let mut changed = view.clone();
    let nodes = changed["nodes"]
        .as_array_mut()
        .expect("bounded explore node list");
    let paths: BTreeSet<_> = nodes
        .iter()
        .filter(|n| n["repo"] == repo && n["code"]["available"] == true)
        .filter_map(|n| n["filePath"].as_str().map(str::to_owned))
        .collect();
    let mut removed = 0;
    let mut any = false;
    for path in paths.difference(&spine.files) {
        let Some(plan) = file_plan(db, repo, path, &words, &spine.files)? else {
            continue;
        };
        let focused = !plan.keep.is_empty();
        // Preserve the actual named base method, not just a promise about it.
        if focused
            && !plan.keep.iter().all(|id| {
                nodes
                    .iter()
                    .any(|n| n["repo"] == repo && n["id"] == *id && n["code"]["available"] == true)
            })
        {
            continue;
        }
        let mut signature = Some(plan.members);
        for n in nodes.iter_mut().filter(|n| {
            n["repo"] == repo && n["filePath"] == *path && n["code"]["available"] == true
        }) {
            if plan.keep.contains(n["id"].as_str().unwrap_or("")) {
                continue;
            }
            removed += n["code"]["text"].as_str().map_or(0, str::len);
            n["code"] = json!({"available":false,"presentation":if focused{"focused"}else{"signatures"},"familyId":plan.family});
            if let Some(s) = signature.take() {
                n["code"]["members"] = json!(s);
            }
            any = true;
        }
    }
    if any {
        changed["sourceBytes"] = json!(view["sourceBytes"]
            .as_u64()
            .unwrap_or(0)
            .saturating_sub(removed as u64));
        changed["adaptiveSpineFiles"] = json!(spine.files);
        changed["adaptiveSpineSites"] = json!(spine.sites);
        if serde_json::to_vec(&changed)?.len() <= max {
            *view = changed;
        }
    }
    Ok(())
}
