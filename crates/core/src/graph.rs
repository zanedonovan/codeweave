use crate::{store::decode, Node};
use anyhow::Result;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Key {
    pub repo: String,
    pub id: String,
}
impl Key {
    pub fn of(repo: &str, id: &str) -> Self {
        Self {
            repo: repo.into(),
            id: id.into(),
        }
    }
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(crate) struct Trail {
    pub from: Key,
    pub to: Key,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub semantics: Option<String>,
    pub provenance: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Relation {
    Call,
    Impact,
    Child,
}
struct Neighbor {
    key: Key,
    node: Node,
    trail: Trail,
}
fn adjacent(
    db: &Connection,
    key: &Key,
    incoming: bool,
    mode: Relation,
    cap: usize,
    semantics: &str,
    local_only: bool,
) -> Result<Vec<Neighbor>> {
    let (here, there) = if incoming {
        ("dst", "src")
    } else {
        ("src", "dst")
    };
    let allowed = match mode {
        Relation::Child => "='contains'",
        Relation::Call => " IN ('calls','references','imports','instantiates','function_ref')",
        Relation::Impact => "!='contains'",
    };
    let local=format!("SELECT e.repo repo,e.{there} id,e.kind kind,e.provenance provenance,e.line line,e.col col,{semantics} semantics FROM edge e WHERE e.repo=?1 AND e.{here}=?2 AND e.kind {allowed}");
    let cross = if mode == Relation::Child {
        String::new()
    } else if incoming {
        format!(" UNION ALL SELECT r.repo,r.src,r.kind,'scip',r.line,r.col,NULL FROM node def JOIN ref r ON r.scip=def.scip WHERE def.repo=?1 AND def.id=?2 AND def.scip IS NOT NULL AND r.kind {allowed} AND (r.repo=def.repo OR def.scip NOT LIKE '% . %') AND (SELECT count(*) FROM node t WHERE t.scip=def.scip)=1")
    } else {
        format!(" UNION ALL SELECT n.repo,n.id,r.kind,'scip',r.line,r.col,NULL FROM ref r JOIN node n ON n.scip=r.scip WHERE r.repo=?1 AND r.src=?2 AND r.scip IS NOT NULL AND r.kind {allowed} AND (r.repo=n.repo OR n.scip NOT LIKE '% . %') AND (SELECT count(*) FROM node t WHERE t.scip=r.scip)=1")
    };
    let restrict = if local_only { " WHERE repo=?1" } else { "" };
    let sql=format!("WITH ranked AS (SELECT *, row_number() OVER (PARTITION BY repo,id ORDER BY CASE provenance WHEN 'scip' THEN 0 WHEN 'tree-sitter' THEN 1 ELSE 2 END,kind,line,col) AS site FROM ({local}{cross}){restrict}), adjacent AS MATERIALIZED(SELECT * FROM ranked ORDER BY site,repo,id,kind,line,col LIMIT ?3) SELECT a.repo,n.data,a.kind,a.provenance,a.line,a.col,a.semantics FROM adjacent a JOIN node n ON n.repo=a.repo AND n.id=a.id ORDER BY a.site,a.repo,a.id,a.kind,a.line,a.col,a.provenance");
    let mut st = db.prepare_cached(&sql)?;
    let v = st
        .query_map(params![key.repo, key.id, cap], |r| {
            let n: Node = decode(r.get(1)?)?;
            let k = Key {
                repo: r.get(0)?,
                id: n.id.clone(),
            };
            let (from, to) = if incoming {
                (k.clone(), key.clone())
            } else {
                (key.clone(), k.clone())
            };
            let kind: String = r.get(2)?;
            Ok(Neighbor {
                key: k,
                node: n,
                trail: Trail {
                    from,
                    to,
                    kind: if kind == "function_ref" {
                        "references".into()
                    } else {
                        kind
                    },
                    provenance: r.get(3)?,
                    line: r.get(4)?,
                    column: r.get(5)?,
                    semantics: r.get(6)?,
                },
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(v)
}
pub(crate) struct Walk {
    pub nodes: BTreeMap<Key, (Node, usize)>,
    pub edges: BTreeSet<Trail>,
    pub truncated: bool,
}
pub(crate) fn walk(
    db: &Connection,
    start: &Key,
    node: &Node,
    incoming: bool,
    impact: bool,
    depth: usize,
    limit: usize,
) -> Result<Walk> {
    walk_scoped(db, start, node, incoming, impact, depth, limit, false)
}
/// Stay in this repository at every hop when explicitly requested.
pub(crate) fn walk_scoped(
    db: &Connection,
    start: &Key,
    node: &Node,
    incoming: bool,
    impact: bool,
    depth: usize,
    limit: usize,
    local: bool,
) -> Result<Walk> {
    let mut out = Walk {
        nodes: BTreeMap::new(),
        edges: BTreeSet::new(),
        truncated: false,
    };
    let mut queue = VecDeque::from([(start.clone(), node.clone(), 0)]);
    let mut visited = BTreeMap::from([(start.clone(), 0usize)]);
    let edge_cap = limit.saturating_mul(4).max(4);
    let semantics = crate::edge_semantics::qualifier_sql(db)?;
    while let Some((key, n, d)) = queue.pop_front() {
        if d >= depth || visited.get(&key) != Some(&d) {
            continue;
        }
        let mut steps = vec![(
            incoming,
            if impact {
                Relation::Impact
            } else {
                Relation::Call
            },
            1,
        )];
        if impact
            && [
                "class",
                "struct",
                "module",
                "trait",
                "interface",
                "protocol",
                "enum",
            ]
            .contains(&n.kind.as_str())
        {
            steps.insert(0, (false, Relation::Child, 0));
        }
        for (dir, mode, cost) in steps {
            let rows = adjacent(db, &key, dir, mode, edge_cap + 1, &semantics, local)?;
            if rows.len() > edge_cap {
                out.truncated = true
            }
            for x in rows.into_iter().take(edge_cap) {
                let nd = d + cost;
                if !visited.contains_key(&x.key) && out.nodes.len() >= limit
                    || out.edges.len() >= edge_cap
                {
                    out.truncated = true;
                    continue;
                }
                out.edges.insert(x.trail);
                if visited.get(&x.key).is_some_and(|p| *p <= nd) {
                    continue;
                }
                visited.insert(x.key.clone(), nd);
                out.nodes.insert(x.key.clone(), (x.node.clone(), nd));
                let next = (x.key, x.node, nd);
                if cost == 0 {
                    queue.push_front(next)
                } else {
                    queue.push_back(next)
                }
            }
        }
    }
    Ok(out)
}
