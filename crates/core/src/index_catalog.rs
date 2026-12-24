//! Exact, source-free local metadata queries, distinct from ranked search and
//! normalized LocalGraph navigation. All operations use one explicit pinned repo.
use crate::ReadView;
use anyhow::{ensure, Context, Result};
use rusqlite::{params, params_from_iter, types::ValueRef, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};

const RECORDS: usize = 4096;
const RAW_BYTES: usize = 2 * 1024 * 1024;
const REPLY_BYTES: usize = 512 * 1024;
const DECODE_BYTES: usize = 16 * 1024 * 1024;
const NODE_BYTES: usize = 1024 * 1024;
const FILES: u64 = 16_384;
const NODES: u64 = 32_768;
const EDGES_AND_REFS: u64 = 131_072;
const REPO_METADATA_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Deserialize)]
#[serde(tag = "operation", rename_all = "camelCase", deny_unknown_fields)]
pub enum LocalIndexRequest {
    Stats,
    /// Existing exact ID batches remain on ReadView::nodes_by_ids, unchanged.
    Nodes {
        selector: CatalogNodeSelector,
    },
    Edges {
        ids: Vec<String>,
        scope: CatalogEdgeScope,
        #[serde(default)]
        kinds: Vec<String>,
    },
    Files {
        paths: Vec<String>,
    },
    NamesByFiles {
        paths: Vec<String>,
    },
    /// Stored SCIP metadata only; does not resolve a target or read source.
    ScipInventory {
        paths: Vec<String>,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "match", rename_all = "camelCase", deny_unknown_fields)]
pub enum CatalogNodeSelector {
    Names { names: Vec<String> },
    LowerName { name: String },
    Prefix { prefix: String },
    Substring { literal: String },
    Kind { kind: String },
    Files { paths: Vec<String> },
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CatalogEdgeScope {
    Outgoing,
    Incoming,
    Both,
    Induced,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CatalogEdgeLeg {
    Outgoing,
    Incoming,
    Induced,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogNode {
    pub id: String,
    pub name: String,
    pub qualified_name: String,
    pub kind: String,
    pub file_path: String,
    pub language: String,
    pub start_line: u32,
    pub end_line: u32,
    pub start_column: u32,
    pub end_column: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CatalogProvenance {
    TreeSitter,
    Scip,
    Heuristic,
    Unverified,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub provenance: CatalogProvenance,
    pub leg: CatalogEdgeLeg,
    /// An admitted, current sparse declaration/dispatch qualifier only. None
    /// is unknown, not direct or runtime-verified (even for stored calls).
    pub semantics: Option<String>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFile {
    pub path: String,
    pub language: String,
    pub content_hash: Option<String>,
    pub node_count: u64,
    pub source_retained: bool,
}
/// One selected node carrying a non-null relational SCIP key.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogScipPin {
    pub owner_file_path: String,
    pub node_id: String,
    pub kind: String,
    pub symbol_full: String,
    pub start_line: u32,
}
/// Stored reference rows, not compiler occurrence ranges or resolved edges.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogScipReferenceGroup {
    pub owner_file_path: String,
    pub symbol_full: String,
    pub kind: String,
    pub stored_record_count: u64,
    pub first_stored_line: Option<u32>,
    /// Exact same-repository count, including unselected files. Zero is not
    /// evidence of external ownership and one is not resolution authority.
    pub local_stored_pin_count: u64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStats {
    pub nodes: u64,
    pub explicit_edges: u64,
    pub files: u64,
    pub reference_sites: u64,
    pub nodes_by_kind: BTreeMap<String, u64>,
    pub edges_by_kind: BTreeMap<String, u64>,
    pub files_by_language: BTreeMap<String, u64>,
}
#[derive(Debug, Serialize)]
#[serde(tag = "operation", rename_all = "camelCase")]
pub enum LocalIndexSelection {
    Stats {
        stats: CatalogStats,
    },
    Nodes {
        nodes: Vec<CatalogNode>,
    },
    Edges {
        edges: Vec<CatalogEdge>,
    },
    Files {
        files: Vec<CatalogFile>,
    },
    NamesByFiles {
        names: Vec<String>,
    },
    ScipInventory {
        pins: Vec<CatalogScipPin>,
        #[serde(rename = "referenceGroups")]
        reference_groups: Vec<CatalogScipReferenceGroup>,
    },
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalIndexResult {
    pub repo: String,
    pub revision: String,
    #[serde(flatten)]
    pub selection: LocalIndexSelection,
}

#[derive(Default)]
struct Budget {
    records: usize,
    raw: usize,
    decode: usize,
}
impl Budget {
    fn add(&mut self, records: usize, raw: usize, decode: usize) -> Result<()> {
        self.records = self
            .records
            .checked_add(records)
            .context("record budget overflow")?;
        self.raw = self
            .raw
            .checked_add(raw)
            .context("metadata budget overflow")?;
        self.decode = self
            .decode
            .checked_add(decode)
            .context("decode budget overflow")?;
        ensure!(
            self.records <= RECORDS && self.raw <= RAW_BYTES && self.decode <= DECODE_BYTES,
            "exact local catalog exceeds budget; narrow the request"
        );
        Ok(())
    }
}
struct ReplyBound(usize);
impl Write for ReplyBound {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0 = self.0.saturating_add(b.len());
        if self.0 > REPLY_BYTES {
            return Err(io::Error::other("serialized local catalog exceeds 512 KiB"));
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn text(v: &str, max: usize) -> Result<()> {
    ensure!(
        !v.is_empty() && v.len() <= max && !v.chars().any(char::is_control),
        "invalid catalog selector or stored scalar"
    );
    Ok(())
}
fn token(v: &str) -> Result<()> {
    text(v, 128)?;
    ensure!(
        v.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-'),
        "invalid indexed kind or language"
    );
    Ok(())
}
fn path(v: &str) -> Result<()> {
    text(v, 4096)?;
    ensure!(
        !v.contains(['\\', ':']) && v.split('/').all(|c| !matches!(c, "" | "." | "..")),
        "noncanonical indexed file path"
    );
    Ok(())
}
fn list(
    values: &[String],
    max: usize,
    bytes: usize,
    each: usize,
    check: fn(&str) -> Result<()>,
) -> Result<Vec<String>> {
    ensure!(values.len() <= max, "too many requested IDs or selectors");
    let mut total = 0usize;
    for value in values {
        text(value, each)?;
        check(value)?;
        total = total
            .checked_add(value.len())
            .context("selector bytes overflow")?;
    }
    ensure!(total <= bytes, "catalog selector input exceeds budget");
    Ok(values
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}
fn plain(_: &str) -> Result<()> {
    Ok(())
}
fn filters(v: &[String], check: fn(&str) -> Result<()>) -> Result<Vec<String>> {
    list(v, 64, 4096, 4096, check)
}
fn slots(n: usize) -> String {
    vec!["?"; n].join(",")
}
fn in_clause(col: &str, values: &[String]) -> String {
    if values.is_empty() {
        "0".into()
    } else {
        format!("{col} IN ({})", slots(values.len()))
    }
}
fn args<'a>(repo: &'a str, values: &'a [String]) -> impl Iterator<Item = &'a str> {
    std::iter::once(repo).chain(values.iter().map(String::as_str))
}
// SQLite BINARY orders UTF-8 bytes consistently with valid scalar ordering.
// A prefix consisting entirely of U+10FFFF has no finite higher bound.
fn upper_prefix(s: &str) -> Option<String> {
    for (i, c) in s.char_indices().rev() {
        let mut next = u32::from(c) + 1;
        if next == 0xd800 {
            next = 0xe000;
        }
        if let Some(after) = char::from_u32(next) {
            let mut out = s[..i].to_owned();
            out.push(after);
            return Some(out);
        }
    }
    None
}
fn selector(db: &Connection, repo: &str, s: &CatalogNodeSelector) -> Result<(String, Vec<String>)> {
    Ok(match s {
        CatalogNodeSelector::Names { names } => {
            let v = filters(names, plain)?;
            (in_clause("n.name COLLATE BINARY", &v), v)
        }
        CatalogNodeSelector::LowerName { name } => {
            text(name, 4096)?;
            let v = name.to_ascii_lowercase();
            (
                "n.name COLLATE NOCASE=? AND lower(n.name)=?".into(),
                vec![v.clone(), v],
            )
        }
        CatalogNodeSelector::Prefix { prefix } => {
            text(prefix, 4096)?;
            match upper_prefix(prefix) {
                Some(upper) => (
                    "n.name COLLATE BINARY>=? AND n.name COLLATE BINARY<?".into(),
                    vec![prefix.clone(), upper],
                ),
                None => ("n.name COLLATE BINARY>=?".into(), vec![prefix.clone()]),
            }
        }
        CatalogNodeSelector::Substring { literal } => {
            text(literal, 4096)?;
            ensure!(
                bounded_count(db, repo, "node", NODES)? <= NODES,
                "literal substring scan exceeds node budget"
            );
            ("instr(n.name,?)>0".into(), vec![literal.clone()])
        }
        CatalogNodeSelector::Kind { kind } => {
            token(kind)?;
            ensure!(
                bounded_count(db, repo, "node", NODES)? <= NODES,
                "kind catalog scan exceeds node budget"
            );
            ("n.kind=?".into(), vec![kind.clone()])
        }
        CatalogNodeSelector::Files { paths } => {
            let v = filters(paths, path)?;
            (in_clause("n.path", &v), v)
        }
    })
}
fn bounded_count(db: &Connection, repo: &str, table: &str, max: u64) -> Result<u64> {
    // table is never a request input.
    ensure!(
        matches!(table, "file" | "node" | "edge" | "ref"),
        "internal count scope"
    );
    Ok(db.query_row(
        &format!(
            "SELECT count(*) FROM (SELECT 1 FROM {table} WHERE repo=? LIMIT {})",
            max + 1
        ),
        [repo],
        |r| r.get(0),
    )?)
}
fn census(
    db: &Connection,
    sql: &str,
    repo: &str,
    values: &[String],
    budget: &mut Budget,
) -> Result<()> {
    let (n, raw, decode): (usize, usize, usize) =
        db.query_row(sql, params_from_iter(args(repo, values)), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    budget.add(n, raw, decode)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredNodeIdentity {
    id: String,
    name: String,
    qualified_name: String,
    kind: String,
    file_path: String,
    language: String,
    start_line: u32,
    end_line: u32,
    start_column: u32,
    end_column: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredFileIdentity {
    path: String,
    language: String,
    content_hash: String,
}
fn read_node(rows: &mut rusqlite::Rows<'_>) -> Result<Option<CatalogNode>> {
    let Some(r) = rows.next()? else {
        return Ok(None);
    };
    let (id, name, qname, kind, p, lang): (String, String, String, String, String, String) = (
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    );
    let (start, end): (u32, u32) = (r.get(6)?, r.get(7)?);
    let data = r.get_ref(8)?.as_str()?;
    ensure!(
        data.len() <= NODE_BYTES,
        "indexed node exceeds decode bound"
    );
    let v: StoredNodeIdentity = serde_json::from_str(data)?;
    ensure!(
        r.get::<_, bool>(9)?,
        "indexed node has no owning local file"
    );
    ensure!(
        (
            &v.id,
            &v.name,
            &v.qualified_name,
            &v.kind,
            &v.file_path,
            &v.language
        ) == (&id, &name, &qname, &kind, &p, &lang),
        "indexed node scalar differs from relational identity"
    );
    text(&id, 4096)?;
    text(&name, RAW_BYTES)?;
    text(&qname, RAW_BYTES)?;
    token(&kind)?;
    token(&lang)?;
    path(&p)?;
    ensure!(
        v.start_line == start && v.end_line == end && start > 0 && end >= start,
        "invalid indexed node line identity"
    );
    let (start_column, end_column) = (v.start_column, v.end_column);
    ensure!(
        start < end || start_column <= end_column,
        "invalid indexed node column range"
    );
    Ok(Some(CatalogNode {
        id,
        name,
        qualified_name: qname,
        kind,
        file_path: p,
        language: lang,
        start_line: start,
        end_line: end,
        start_column,
        end_column,
    }))
}
fn node_rows(
    db: &Connection,
    repo: &str,
    predicate: &str,
    values: &[String],
    budget: &mut Budget,
) -> Result<Vec<CatalogNode>> {
    let scope = format!(" FROM node n WHERE n.repo=? AND ({predicate})");
    let query=format!("SELECT count(*),coalesce(sum(raw),0),coalesce(sum(decoded),0) FROM (SELECT octet_length(n.id)+octet_length(n.name)+octet_length(n.qname)+octet_length(n.kind)+octet_length(n.path)+octet_length(n.language) raw,octet_length(n.data) decoded{scope} LIMIT {})",RECORDS+1);
    census(db, &query, repo, values, budget)?;
    let sql=format!("SELECT n.id,n.name,n.qname,n.kind,n.path,n.language,n.start_line,n.end_line,n.data,EXISTS(SELECT 1 FROM file f WHERE f.repo=n.repo AND f.path=n.path){scope} ORDER BY n.path,n.start_line,n.id");
    let mut s = db.prepare(&sql)?;
    let mut rows = s.query(params_from_iter(args(repo, values)))?;
    let mut out = vec![];
    while let Some(node) = read_node(&mut rows)? {
        out.push(node)
    }
    Ok(out)
}
fn nodes(
    db: &Connection,
    repo: &str,
    s: &CatalogNodeSelector,
    budget: &mut Budget,
) -> Result<Vec<CatalogNode>> {
    let (predicate, values) = selector(db, repo, s)?;
    node_rows(db, repo, &predicate, &values, budget)
}
fn edge_leg(
    db: &Connection,
    repo: &str,
    ids: &[String],
    kinds: &[String],
    leg: CatalogEdgeLeg,
    qualified: bool,
    budget: &mut Budget,
) -> Result<Vec<(i64, String, CatalogEdge)>> {
    let (pred, mut values) = match leg {
        CatalogEdgeLeg::Outgoing => (in_clause("e.src", ids), ids.to_vec()),
        CatalogEdgeLeg::Incoming => (in_clause("e.dst", ids), ids.to_vec()),
        CatalogEdgeLeg::Induced => {
            let mut all = ids.to_vec();
            all.extend_from_slice(ids);
            (
                format!(
                    "({}) AND ({})",
                    in_clause("e.src", ids),
                    in_clause("e.dst", ids)
                ),
                all,
            )
        }
    };
    let mut scope = format!(" FROM edge e WHERE e.repo=? AND ({pred})");
    if !kinds.is_empty() {
        scope.push_str(&format!(" AND ({})", in_clause("e.kind", kinds)));
        values.extend_from_slice(kinds);
    }
    let query=format!("SELECT count(*),coalesce(sum(raw),0),0 FROM (SELECT octet_length(e.src)+octet_length(e.dst)+octet_length(e.kind)+octet_length(e.provenance) raw{scope} LIMIT {})",RECORDS+1);
    census(db, &query, repo, &values, budget)?;
    let qualifier = if qualified {
        crate::edge_semantics::qualifier_sql(db)?
    } else {
        "NULL".into()
    };
    let q =
        format!("SELECT e.rowid,e.src,e.dst,e.kind,e.line,e.col,e.provenance,{qualifier}{scope}");
    let mut s = db.prepare(&q)?;
    let mut rows = s.query(params_from_iter(args(repo, &values)))?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        let (source, target, kind, provenance): (String, String, String, String) =
            (r.get(1)?, r.get(2)?, r.get(3)?, r.get(6)?);
        text(&source, 4096)?;
        text(&target, 4096)?;
        token(&kind)?;
        let (line, column): (Option<u32>, Option<u32>) = (r.get(4)?, r.get(5)?);
        ensure!(line != Some(0), "invalid indexed edge line");
        let raw_provenance = provenance;
        let provenance = match raw_provenance.as_str() {
            "tree-sitter" => CatalogProvenance::TreeSitter,
            "scip" => CatalogProvenance::Scip,
            "heuristic" => CatalogProvenance::Heuristic,
            _ => CatalogProvenance::Unverified,
        };
        let semantics: Option<String> = r.get(7)?;
        let semantics = semantics.filter(|v| {
            line.is_some()
                && column.is_some()
                && matches!(
                    v.as_str(),
                    "possible-virtual" | "declared-signature" | "redux-thunk-dispatch"
                )
        });
        budget.add(
            0,
            semantics.as_ref().map_or(0, String::len)
                + "unverified".len().saturating_sub(raw_provenance.len())
                + 8,
            0,
        )?;
        out.push((
            r.get(0)?,
            raw_provenance,
            CatalogEdge {
                source,
                target,
                kind,
                line,
                column,
                provenance,
                leg,
                semantics,
            },
        ));
    }
    Ok(out)
}
fn edges(
    db: &Connection,
    repo: &str,
    ids: &[String],
    scope: CatalogEdgeScope,
    kinds: &[String],
    budget: &mut Budget,
) -> Result<Vec<CatalogEdge>> {
    let ids = list(ids, 4096, 1024 * 1024, 4096, plain)?;
    let kinds = filters(kinds, token)?;
    let qualified = crate::edge_semantics::has_published_qualifiers(db, repo)?;
    let legs: &[CatalogEdgeLeg] = match scope {
        CatalogEdgeScope::Both => &[CatalogEdgeLeg::Outgoing, CatalogEdgeLeg::Incoming],
        CatalogEdgeScope::Outgoing => &[CatalogEdgeLeg::Outgoing],
        CatalogEdgeScope::Incoming => &[CatalogEdgeLeg::Incoming],
        CatalogEdgeScope::Induced => &[CatalogEdgeLeg::Induced],
    };
    let mut out = vec![];
    for &leg in legs {
        out.extend(edge_leg(db, repo, &ids, &kinds, leg, qualified, budget)?);
    }
    // Don't inner-join away corrupt endpoints. Validate every referenced node
    // (including the other side) against its relational identity and local owner.
    let endpoints: Vec<String> = out
        .iter()
        .flat_map(|(_, _, e)| [e.source.clone(), e.target.clone()])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ensure!(
        endpoints.len() <= RECORDS * 2,
        "edge endpoint validation exceeds bound"
    );
    let mut endpoint_budget = Budget {
        records: 0,
        raw: 0,
        decode: budget.decode,
    };
    for chunk in endpoints.chunks(256) {
        // Up to 8192 endpoints can validate a bounded 4096-edge result. Only edge
        // records enter the reply; validation-row counts are separate.
        endpoint_budget.records = 0;
        let found = node_rows(
            db,
            repo,
            &in_clause("n.id", chunk),
            chunk,
            &mut endpoint_budget,
        )?;
        ensure!(
            found.len() == chunk.len(),
            "invalid graph: missing local endpoint"
        );
    }
    budget.decode = endpoint_budget.decode;
    // Stable ordering per requested leg and kind, then other endpoint and site.
    // Anonymous rowid is only an internal last tie-break, never a public ID.
    out.sort_by(|(ai, ap, a), (bi, bp, b)| {
        fn endpoints(e: &CatalogEdge) -> (&str, &str) {
            if e.leg == CatalogEdgeLeg::Incoming {
                (&e.source, &e.target)
            } else {
                (&e.target, &e.source)
            }
        }
        (a.leg, &a.kind, endpoints(a), a.line, a.column, ap, ai).cmp(&(
            b.leg,
            &b.kind,
            endpoints(b),
            b.line,
            b.column,
            bp,
            bi,
        ))
    });
    Ok(out.into_iter().map(|(_, _, e)| e).collect())
}
fn files(
    db: &Connection,
    repo: &str,
    paths: &[String],
    budget: &mut Budget,
) -> Result<Vec<CatalogFile>> {
    let values = filters(paths, path)?;
    let scope = format!(
        " FROM file f WHERE f.repo=? AND ({})",
        in_clause("f.path", &values)
    );
    census(db,&format!("SELECT count(*),coalesce(sum(octet_length(f.path)+octet_length(f.language)),0),coalesce(sum(octet_length(f.data)),0){scope}"),repo,&values,budget)?;
    let sql=format!("SELECT f.path,f.language,f.data,f.source IS NOT NULL,(SELECT count(*) FROM (SELECT 1 FROM node n WHERE n.repo=f.repo AND n.path=f.path LIMIT {})){scope} ORDER BY f.path",NODES+1);
    let mut s = db.prepare(&sql)?;
    let mut rows = s.query(params_from_iter(args(repo, &values)))?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        let (p, lang): (String, String) = (r.get(0)?, r.get(1)?);
        path(&p)?;
        token(&lang)?;
        let v: StoredFileIdentity = serde_json::from_str(r.get_ref(2)?.as_str()?)?;
        ensure!(
            v.path == p && v.language == lang,
            "indexed file identity mismatch"
        );
        let hash = v.content_hash.as_str();
        ensure!(
            hash.is_empty()
                || hash.len() == 64
                    && hash
                        .bytes()
                        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')),
            "invalid indexed file digest"
        );
        budget.add(0, hash.len(), 0)?;
        let node_count: u64 = r.get(4)?;
        ensure!(node_count <= NODES, "file node count exceeds scan budget");
        out.push(CatalogFile {
            path: p,
            language: lang,
            content_hash: (!hash.is_empty()).then(|| hash.to_owned()),
            source_retained: r.get(3)?,
            node_count,
        });
    }
    Ok(out)
}
fn stored_scip(value: ValueRef<'_>) -> Result<Option<&str>> {
    if matches!(value, ValueRef::Null) {
        return Ok(None);
    }
    let key = value.as_str()?;
    text(key, 4096)?;
    Ok(Some(key))
}

// Check the complete local key domain before fetching key strings. The
// repo-leading path index includes null keys and never scans a peer's keys.
fn scip_census(db: &Connection, repo: &str) -> Result<()> {
    let (rows, bytes, invalid): (u64, u64, u64) = db.query_row(
        "SELECT count(*),coalesce(sum(bytes),0),coalesce(sum(bad),0)
         FROM (SELECT coalesce(octet_length(scip),0) bytes,
                      CASE WHEN scip IS NULL OR (typeof(scip)='text' AND octet_length(scip) BETWEEN 1 AND 4096)
                      THEN 0 ELSE 1 END bad
               FROM node INDEXED BY node_path WHERE repo=? LIMIT ?)",
        params![repo, NODES + 1],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    ensure!(
        rows <= NODES && bytes <= REPO_METADATA_BYTES && invalid == 0,
        "invalid or over-budget local SCIP pin census"
    );
    Ok(())
}

fn scip_inventory(
    db: &Connection,
    repo: &str,
    paths: &[String],
    budget: &mut Budget,
) -> Result<LocalIndexSelection> {
    let paths = filters(paths, path)?;
    scip_census(db, repo)?;
    let owners = node_rows(db, repo, &in_clause("n.path", &paths), &paths, budget)?;

    // Every selected-owner record counts before key filtering or grouping.
    // There is no inner join that can hide an invalid selected owner, and no
    // conjectured file for unrelated/orphan rows without a selected owner.
    let mut census_refs = db.prepare(
        "SELECT count(*),coalesce(sum(raw),0),coalesce(sum(bad),0)
         FROM (SELECT octet_length(src)+octet_length(kind)+coalesce(octet_length(scip),0) raw,
               CASE WHEN typeof(kind)='text' AND octet_length(kind) BETWEEN 1 AND 128
                     AND (scip IS NULL OR (typeof(scip)='text' AND octet_length(scip) BETWEEN 1 AND 4096))
                    THEN 0 ELSE 1 END bad
               FROM ref INDEXED BY ref_out WHERE repo=? AND src=? LIMIT ?)",
    )?;
    for owner in &owners {
        let remaining = RECORDS - budget.records;
        let (rows, bytes, invalid): (usize, usize, u64) = census_refs
            .query_row(params![repo, owner.id, (remaining + 1) as u64], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
        budget.add(rows, bytes, 0)?;
        ensure!(invalid == 0, "invalid selected SCIP reference scalar");
    }

    let mut by_id = db.prepare("SELECT scip FROM node WHERE repo=? AND id=?")?;
    let mut by_owner = db.prepare(
        "SELECT src,kind,line,col,scip FROM ref INDEXED BY ref_out WHERE repo=? AND src=?",
    )?;
    let mut pins = Vec::new();
    let mut groups = BTreeMap::<(String, String, String), (u64, Option<u32>)>::new();
    for owner in &owners {
        let mut rows = by_id.query(params![repo, owner.id])?;
        let row = rows
            .next()?
            .context("selected SCIP node identity disappeared")?;
        // store::scip intentionally persists local/incomplete symbols as NULL,
        // even if the embedded node JSON retains an original symbol string.
        if let Some(key) = stored_scip(row.get_ref(0)?)? {
            budget.add(0, key.len(), 0)?;
            pins.push(CatalogScipPin {
                owner_file_path: owner.file_path.clone(),
                node_id: owner.id.clone(),
                kind: owner.kind.clone(),
                symbol_full: key.to_owned(),
                start_line: owner.start_line,
            });
        }
        let mut rows = by_owner.query(params![repo, owner.id])?;
        while let Some(row) = rows.next()? {
            ensure!(
                row.get_ref(0)?.as_str()? == owner.id,
                "invalid SCIP reference owner"
            );
            let kind = row.get_ref(1)?.as_str()?;
            token(kind)?;
            let line: Option<u32> = row.get(2)?;
            let _column: Option<u32> = row.get(3)?;
            ensure!(line != Some(0), "invalid indexed reference line");
            let Some(key) = stored_scip(row.get_ref(4)?)? else {
                continue;
            };
            use std::collections::btree_map::Entry;
            let entry = groups.entry((owner.file_path.clone(), key.to_owned(), kind.to_owned()));
            let (count, first) = match entry {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    budget.add(0, owner.file_path.len(), 0)?;
                    entry.insert((0, None))
                }
            };
            *count += 1;
            if let Some(line) = line {
                *first = Some(first.map_or(line, |old| old.min(line)));
            }
        }
    }
    pins.sort_by(|a, b| (&a.owner_file_path, &a.node_id).cmp(&(&b.owner_file_path, &b.node_id)));

    // The preflight bounds the entire repository key census. Borrow each
    // stored key and validate it, even when there are no requested groups.
    // Only keys in the bounded selected output need a materialized counter.
    let mut counts: BTreeMap<String, u64> =
        groups.keys().map(|(_, key, _)| (key.clone(), 0)).collect();
    let mut scan = db.prepare("SELECT scip FROM node INDEXED BY node_path WHERE repo=?")?;
    let mut rows = scan.query([repo])?;
    while let Some(row) = rows.next()? {
        if let Some(key) = stored_scip(row.get_ref(0)?)? {
            if let Some(count) = counts.get_mut(key) {
                *count += 1;
            }
        }
    }
    let reference_groups = groups
        .into_iter()
        .map(
            |((owner_file_path, symbol_full, kind), (stored_record_count, first_stored_line))| {
                let local_stored_pin_count = counts[&symbol_full];
                CatalogScipReferenceGroup {
                    owner_file_path,
                    symbol_full,
                    kind,
                    stored_record_count,
                    first_stored_line,
                    local_stored_pin_count,
                }
            },
        )
        .collect();
    Ok(LocalIndexSelection::ScipInventory {
        pins,
        reference_groups,
    })
}

fn histogram(db: &Connection, repo: &str, table: &str, col: &str) -> Result<BTreeMap<String, u64>> {
    ensure!(
        matches!(
            (table, col),
            ("node", "kind") | ("edge", "kind") | ("file", "language")
        ),
        "internal histogram scope"
    );
    // Check bounded scalar widths before SQLite grouping/sorting or Rust text allocation.
    let invalid:bool=db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE repo=? AND (typeof({col})!='text' OR octet_length({col}) NOT BETWEEN 1 AND 128))"),[repo],|r|r.get(0))?;
    ensure!(
        !invalid,
        "histogram scalar exceeds bound or has invalid type"
    );
    let mut q = db.prepare(&format!(
        "SELECT {col},count(*) FROM {table} WHERE repo=? GROUP BY {col} ORDER BY {col}"
    ))?;
    let mut rows = q.query([repo])?;
    let mut out = BTreeMap::new();
    while let Some(r) = rows.next()? {
        let k: String = r.get(0)?;
        token(&k)?;
        out.insert(k, r.get(1)?);
        ensure!(out.len() <= RECORDS, "too many histogram kinds");
    }
    Ok(out)
}
fn stats(db: &Connection, repo: &str) -> Result<CatalogStats> {
    let (files, nodes, edges, refs) = (
        bounded_count(db, repo, "file", FILES)?,
        bounded_count(db, repo, "node", NODES)?,
        bounded_count(db, repo, "edge", EDGES_AND_REFS)?,
        bounded_count(db, repo, "ref", EDGES_AND_REFS)?,
    );
    ensure!(
        files <= FILES && nodes <= NODES && edges + refs <= EDGES_AND_REFS,
        "repository exceeds exact summary scan budget"
    );
    // Counts describe the actual raw rows, not coverage of source admission.
    // Reject malformed ownership rather than calling a corrupt relation complete.
    let (bytes,orphan):(u64,bool)=db.query_row("SELECT (SELECT coalesce(sum(octet_length(data)+octet_length(path)+octet_length(language)),0) FROM file WHERE repo=?1)+(SELECT coalesce(sum(octet_length(data)+octet_length(id)+octet_length(path)+octet_length(name)+octet_length(qname)+octet_length(kind)+octet_length(language)+coalesce(octet_length(scip),0)),0) FROM node WHERE repo=?1)+(SELECT coalesce(sum(octet_length(src)+octet_length(dst)+octet_length(kind)+octet_length(provenance)),0) FROM edge WHERE repo=?1)+(SELECT coalesce(sum(octet_length(src)+octet_length(kind)+coalesce(octet_length(scip),0)),0) FROM ref WHERE repo=?1), EXISTS(SELECT 1 FROM node n WHERE n.repo=?1 AND NOT EXISTS(SELECT 1 FROM file f WHERE f.repo=n.repo AND f.path=n.path)) OR EXISTS(SELECT 1 FROM edge e WHERE e.repo=?1 AND (NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=e.repo AND n.id=e.src) OR NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=e.repo AND n.id=e.dst))) OR EXISTS(SELECT 1 FROM ref r WHERE r.repo=?1 AND NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=r.repo AND n.id=r.src))",[repo],|r|Ok((r.get(0)?,r.get(1)?)))?;
    ensure!(
        bytes <= REPO_METADATA_BYTES && !orphan,
        "invalid or over-budget indexed summary"
    );
    let nodes_by_kind = histogram(db, repo, "node", "kind")?;
    let edges_by_kind = histogram(db, repo, "edge", "kind")?;
    let files_by_language = histogram(db, repo, "file", "language")?;
    ensure!(
        nodes_by_kind.len() + edges_by_kind.len() + files_by_language.len() <= RECORDS,
        "too many exact histogram groups"
    );
    Ok(CatalogStats {
        nodes,
        explicit_edges: edges,
        files,
        reference_sites: refs,
        nodes_by_kind,
        edges_by_kind,
        files_by_language,
    })
}
impl ReadView<'_> {
    /// Bounded exact metadata from one already published repo; never scans a
    /// checkout, returns stored source, or manufactures effective SCIP links.
    /// On any bound violation, return an error rather than a partial catalog.
    pub fn inspect_index(
        &self,
        repo: &str,
        request: &LocalIndexRequest,
    ) -> Result<LocalIndexResult> {
        text(repo, 4096)?;
        let revision = self.snapshot_revision(repo)?;
        ensure!(!self.unindexed(repo)?, "repository is not published");
        crate::config_guard::allow_navigation(&self.transaction)?;
        let db = &self.transaction;
        let mut budget = Budget::default();
        text(&revision, 4096)?;
        budget.add(0, repo.len() + revision.len(), 0)?;
        let selection = match request {
            LocalIndexRequest::Stats => LocalIndexSelection::Stats {
                stats: stats(db, repo)?,
            },
            LocalIndexRequest::Nodes { selector } => LocalIndexSelection::Nodes {
                nodes: nodes(db, repo, selector, &mut budget)?,
            },
            LocalIndexRequest::Edges { ids, scope, kinds } => LocalIndexSelection::Edges {
                edges: edges(db, repo, ids, *scope, kinds, &mut budget)?,
            },
            LocalIndexRequest::Files { paths } => LocalIndexSelection::Files {
                files: files(db, repo, paths, &mut budget)?,
            },
            LocalIndexRequest::ScipInventory { paths } => {
                scip_inventory(db, repo, paths, &mut budget)?
            }
            LocalIndexRequest::NamesByFiles { paths } => LocalIndexSelection::NamesByFiles {
                names: nodes(
                    db,
                    repo,
                    &CatalogNodeSelector::Files {
                        paths: paths.clone(),
                    },
                    &mut budget,
                )?
                .into_iter()
                .map(|n| n.name)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            },
        };
        let result = LocalIndexResult {
            repo: repo.into(),
            revision,
            selection,
        };
        serde_json::to_writer(ReplyBound(0), &result)
            .context("local catalog serialized reply exceeds budget")?;
        Ok(result)
    }
}
