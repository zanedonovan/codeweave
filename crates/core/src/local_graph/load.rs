use super::{LocalEdge, LocalGraph, LocalNode};
use crate::ReadView;
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, Row};

const MAX_FILES: i64 = 16_384;
const MAX_NODES: i64 = 32_768;
const MAX_EDGES: i64 = 131_072;
const MAX_BYTES: i64 = 32 * 1024 * 1024;

impl ReadView<'_> {
    /// A complete, immutable projection of this repository's recorded relationships.
    /// Fails rather than silently sampling a repository over these fixed budgets.
    pub fn local_graph(&self, repo: &str) -> Result<LocalGraph> {
        let db = &*self.transaction;
        crate::config_guard::allow_navigation(db)?;
        let revision = self.snapshot_revision(repo)?;
        preflight(db, repo)?;
        let mut g = LocalGraph {
            repo: repo.into(),
            revision,
            ..Default::default()
        };
        {
            // Diagnostics may contain untrusted text; only their presence is exposed.
            let mut s=db.prepare("SELECT path,json_type(data,'$.diagnostics'),json_array_length(data,'$.diagnostics'),coalesce(json_type(data,'$.source'),'null')='null' FROM file WHERE repo=?1 ORDER BY path")?;
            let mut it = s.query([repo])?;
            while let Some(r) = it.next()? {
                ensure!(
                    r.get::<_, bool>(3)?,
                    "malformed graph: inline source in file facts"
                );
                let t: Option<String> = r.get(1)?;
                ensure!(t.as_deref() == Some("array"), "invalid file diagnostics");
                g.partial |= r.get::<_, usize>(2)? != 0;
                g.files.insert(r.get(0)?);
            }
        }
        {
            let mut s=db.prepare("SELECT id,kind,name,qname,path,language,start_line,end_line,json_extract(data,'$.startColumn'),json_extract(data,'$.endColumn'),json_type(data,'$.metadata.isExported') FROM node WHERE repo=?1 ORDER BY id")?;
            let mut it = s.query([repo])?;
            while let Some(r) = it.next()? {
                let exported: Option<String> = r.get(10)?;
                let n = LocalNode {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    name: r.get(2)?,
                    qualified_name: r.get(3)?,
                    file_path: r.get(4)?,
                    language: r.get(5)?,
                    start_line: r.get(6)?,
                    end_line: r.get(7)?,
                    start_column: r.get(8)?,
                    end_column: r.get(9)?,
                    exported: match exported.as_deref() {
                        Some("true") => Some(true),
                        Some("false") => Some(false),
                        _ => None,
                    },
                };
                ensure!(
                    !n.id.is_empty() && g.files.contains(&n.file_path),
                    "invalid node owner"
                );
                g.nodes.insert(n.id.clone(), n);
            }
        }
        // The sparse qualifier exists only on newer writers; older readers receive no guessed label.
        let qualifier = crate::edge_semantics::qualifier_sql(db)?;
        let sql=format!("SELECT e.src,e.dst,e.kind,e.provenance,e.line,e.col,{qualifier} FROM edge e WHERE e.repo=?1 ORDER BY e.src,e.dst,e.kind,e.line,e.col,e.provenance,e.rowid");
        load_edges(db, repo, &sql, &mut g)?;
        // An identical package symbol in another repository makes this definition ambiguous too.
        // Never introduce foreign endpoints into a repo-local read model.
        load_edges(db,repo,"SELECT r.src,n.id,r.kind,'scip',r.line,r.col,NULL FROM ref r JOIN node n ON n.scip=r.scip AND n.repo=r.repo WHERE r.repo=? AND r.scip IS NOT NULL AND (SELECT count(*) FROM (SELECT 1 FROM node other WHERE other.scip=r.scip LIMIT 2))=1 ORDER BY r.src,n.id,r.kind,r.line,r.col,r.rowid",&mut g)?;
        Ok(g)
    }
}
fn load_edges(db: &Connection, repo: &str, sql: &str, g: &mut LocalGraph) -> Result<()> {
    let mut s = db.prepare(sql)?;
    let mut it = s.query([repo])?;
    while let Some(r) = it.next()? {
        let v = edge(r)?;
        ensure!(
            g.edges.len() < MAX_EDGES as usize,
            "local graph exceeds edge budget"
        );
        g.add(v)?;
    }
    Ok(())
}
fn edge(r: &Row<'_>) -> rusqlite::Result<LocalEdge> {
    let kind: String = r.get(2)?;
    let provenance: String = r.get(3)?;
    let semantics: Option<String> = r.get(6)?;
    Ok(LocalEdge {
        source: r.get(0)?,
        target: r.get(1)?,
        kind: if kind == "function_ref" {
            "references".into()
        } else {
            kind
        },
        // A custom publisher's arbitrary text is not a trusted display label.
        provenance: match provenance.as_str() {
            "scip" | "heuristic" | "tree-sitter" => provenance,
            _ => "other".into(),
        },
        line: r.get(4)?,
        column: r.get(5)?,
        semantics: semantics.filter(|s| s == "possible-virtual" || s == "declared-signature"),
        ordinal: 0,
    })
}
fn preflight(db: &Connection, repo: &str) -> Result<()> {
    // All lengths are encoded bytes. The column containing retained source is never accessed.
    let sql="SELECT (SELECT count(*) FROM file WHERE repo=?1),(SELECT count(*) FROM node WHERE repo=?1),
      (SELECT count(*) FROM edge WHERE repo=?1)+(SELECT count(*) FROM ref WHERE repo=?1 AND scip IS NOT NULL),
      (SELECT coalesce(sum(octet_length(data)+octet_length(path)),0) FROM file WHERE repo=?1)
       +(SELECT coalesce(sum(octet_length(data)+octet_length(id)+octet_length(name)+octet_length(qname)+octet_length(path)),0) FROM node WHERE repo=?1)
       +(SELECT coalesce(sum(octet_length(src)+octet_length(dst)+octet_length(kind)+octet_length(provenance)),0) FROM edge WHERE repo=?1)
       +(SELECT coalesce(sum(octet_length(src)+octet_length(scip)),0) FROM ref WHERE repo=?1 AND scip IS NOT NULL)";
    let (f, n, e, b): (i64, i64, i64, i64) = db
        .query_row(sql, [repo], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .context("measure graph read budget")?;
    ensure!(
        f <= MAX_FILES && n <= MAX_NODES && e <= MAX_EDGES && b <= MAX_BYTES,
        "repository exceeds local graph read budget"
    );
    Ok(())
}
