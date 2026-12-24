//! Explicit reconstruction of attributable derived rows. No read-side repair.
use crate::{GraphFile, ScanAccounting, Snapshot, Store};
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const MAX_FILES: usize = 4096;
const MAX_ROWS: usize = 262_144;
const MAX_PATH_BYTES: usize = 4 * 1024 * 1024;
const MAX_OWNERSHIP_BYTES: usize = 32 * 1024 * 1024;
const MAX_FILE_DATA: u64 = 1024 * 1024;
const MAX_FILE_DATA_TOTAL: u64 = 32 * 1024 * 1024;
const MAX_DERIVED_DATA: u64 = 64 * 1024 * 1024;
const MAX_PROOF: u64 = 16 * 1024 * 1024;
const MAX_ORIGIN: u64 = 64 * 1024;
use crate::context_rank::PROJECT_RANK_HINT_SQL as RANK_HINT_SQL;
const QUALIFIERS: &[&str] = &[
    "virtual_site",
    "contract_site",
    "redux_dispatch_site",
    "direct_call_site",
    "event_bus_site",
];

/// The only previous graph inputs given to the source-side reconstruction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DerivedRepairInput {
    pub revision: String,
    pub files: BTreeMap<String, (String, String)>,
}

/// New source-derived facts. The writer compares them to the admitted manifest
/// and proof; the caller cannot supply replacement provenance or another repo.
pub struct DerivedRepairPublication {
    pub snapshot: Snapshot,
    pub raw: Vec<(String, GraphFile)>,
    pub evidence: Value,
    pub scan: ScanAccounting,
}

#[derive(PartialEq)]
struct Admission {
    input: DerivedRepairInput,
    proof: Value,
    origin: Value,
    scan: ScanAccounting,
}

pub(crate) fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub(crate) fn bounded_key(s: &str) -> bool {
    !s.is_empty() && s.len() <= 4096 && !s.chars().any(char::is_control)
}
fn ordinary_path(path: &str, language: &str) -> bool {
    bounded_key(path)
        && path.split('/').count() <= 64
        && path.split('/').all(|c| {
            !c.is_empty()
                && !c.starts_with('.')
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
        && ((language == "typescript" && path.ends_with(".ts") && !path.ends_with(".d.ts"))
            || (language == "javascript" && path.ends_with(".js")))
}
fn scope(repo: &str, revision: &str, binding: &str, version: &str) -> Result<()> {
    ensure!(
        !repo.trim().is_empty()
            && repo.len() <= 256
            && !repo.chars().any(char::is_control)
            && revision.strip_prefix("cg1-ast:").is_some_and(digest)
            && digest(binding)
            && !version.is_empty()
            && version.len() <= 128,
        "invalid explicit derived repair scope"
    );
    Ok(())
}

// Only trusted, built-in DDL is evaluated. Compare exact canonical SQLite
// catalog entries (including generated FTS shadow tables and auto-indexes),
// not root pages, rowids or arbitrary DB-provided executable SQL.
type Schema = BTreeMap<String, (String, String, Option<String>)>;
fn catalog(db: &Connection) -> Result<Schema> {
    let mut q = db.prepare("SELECT name,type,tbl_name,sql FROM sqlite_schema LIMIT 129")?;
    let mut cur = q.query([])?;
    let mut out = BTreeMap::new();
    let mut bytes = 0usize;
    while let Some(row) = cur.next()? {
        ensure!(out.len() < 128, "archive schema exceeds repair scope");
        let n = row.get_ref(0)?.as_str()?;
        let kind = row.get_ref(1)?.as_str()?;
        let table = row.get_ref(2)?.as_str()?;
        let sql = match row.get_ref(3)? {
            rusqlite::types::ValueRef::Null => None,
            x => Some(x.as_str()?),
        };
        bytes += n.len() + kind.len() + table.len() + sql.map_or(0, str::len);
        ensure!(
            bytes <= 1024 * 1024 && sql.is_none_or(|s| s.len() <= 64 * 1024),
            "archive schema exceeds repair scope"
        );
        ensure!(
            out.insert(
                n.into(),
                (kind.into(), table.into(), sql.map(str::to_owned))
            )
            .is_none(),
            "duplicate archive schema identity"
        );
    }
    Ok(out)
}
fn canonical_schema(db: &Connection) -> Result<()> {
    canonical_schema_impl(db, false)
}

pub(crate) fn canonical_schema_for_selection(db: &Connection) -> Result<()> {
    canonical_schema_impl(db, true)
}

fn canonical_schema_impl(db: &Connection, selected: bool) -> Result<()> {
    crate::store::validate(db)?;
    let fk: bool = db.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
    ensure!(fk, "repair requires enforced foreign keys");
    let expected = Connection::open_in_memory()?;
    expected.execute_batch(include_str!("schema.sql"))?;
    expected.execute_batch(include_str!("source_text_schema.sql"))?;
    expected.execute_batch("CREATE TABLE provenance (repo TEXT PRIMARY KEY REFERENCES repo(id) ON DELETE CASCADE, data TEXT NOT NULL)")?;
    let actual = catalog(db)?;
    // Fresh/current explicitly unindexed archives may legitimately lack these
    // two optional publication tables. Repair still requires both, unchanged.
    if !selected || actual.contains_key("derivation_evidence") {
        expected.execute_batch("CREATE TABLE derivation_evidence(repo TEXT PRIMARY KEY NOT NULL REFERENCES repo(id) ON DELETE CASCADE,data TEXT NOT NULL)")?;
    }
    if !selected || actual.contains_key("publication_scan") {
        expected.execute_batch(crate::repository::SCAN_SCHEMA)?;
    }
    crate::config_guard::prepare(&expected)?;
    crate::edge_semantics::prepare(&expected)?;
    if actual.contains_key("project_rank_hint") {
        expected.execute_batch(RANK_HINT_SQL)?;
    }
    ensure!(
        actual == catalog(&expected)?,
        "unsupported archive schema for derived repair"
    );
    Ok(())
}

// Bound peer ownership projections without decoding peer graph/source/metadata.
// A complete canonical composite-key schema rules out direct foreign cascade;
// refuse damaged ambiguous lookups as well, never infer authority from a bare ID.
#[derive(Default)]
struct Parents(BTreeMap<String, BTreeSet<String>>);
impl Parents {
    fn add(&mut self, owner: &str, key: &str) {
        self.0.entry(key.into()).or_default().insert(owner.into());
    }
    fn check(&self, selected: &str, owner: &str, key: &str) -> Result<()> {
        if let Some(owners) = self.0.get(key) {
            if !owners.contains(owner) {
                ensure!(
                    !(owner == selected || owners.contains(selected)),
                    "ambiguous cross-repository repair dependency"
                );
            }
        }
        Ok(())
    }
}
struct Ownership<'a> {
    db: &'a Connection,
    remaining: usize,
}
impl Ownership<'_> {
    fn visit(
        &mut self,
        table: &str,
        columns: &[&str],
        mut f: impl FnMut(&[&str]) -> Result<()>,
    ) -> Result<()> {
        // Every identifier comes from the fixed lists below, not data or caller input.
        let sql = format!(
            "SELECT {} FROM {table} LIMIT {}",
            columns.join(","),
            MAX_ROWS + 1
        );
        let mut stmt = self.db.prepare(&sql)?;
        let mut rows = stmt.query([])?;
        let mut seen = 0usize;
        while let Some(row) = rows.next()? {
            ensure!(seen < MAX_ROWS, "repair ownership row budget exceeded");
            seen += 1;
            let mut keys = Vec::with_capacity(columns.len());
            for i in 0..columns.len() {
                let k = row.get_ref(i)?.as_str()?;
                ensure!(bounded_key(k), "invalid archive ownership key");
                self.remaining = self
                    .remaining
                    .checked_sub(k.len())
                    .context("repair ownership byte budget exceeded")?;
                keys.push(k);
            }
            f(&keys)?;
        }
        Ok(())
    }
}
pub(crate) fn ownership(db: &Connection, selected: &str) -> Result<()> {
    let mut scan = Ownership {
        db,
        remaining: MAX_OWNERSHIP_BYTES,
    };
    let mut files = Parents::default();
    let mut nodes = Parents::default();
    scan.visit("file", &["repo", "path"], |r| {
        files.add(r[0], r[1]);
        Ok(())
    })?;
    scan.visit("node", &["repo", "id", "path"], |r| {
        files.check(selected, r[0], r[2])?;
        nodes.add(r[0], r[1]);
        Ok(())
    })?;
    scan.visit("text_map", &["repo", "path"], |r| {
        files.check(selected, r[0], r[1])
    })?;
    for table in std::iter::once("edge").chain(QUALIFIERS.iter().copied()) {
        scan.visit(table, &["repo", "src", "dst"], |r| {
            nodes.check(selected, r[0], r[1])?;
            nodes.check(selected, r[0], r[2])
        })?;
    }
    scan.visit("ref", &["repo", "src"], |r| {
        nodes.check(selected, r[0], r[1])
    })?;
    // These canonical FKs directly use the row's repo as owner. In particular
    // none links a peer row to a target node. Count/read only owner metadata.
    for table in [
        "raw_cache",
        "provenance",
        "derivation_evidence",
        "publication_scan",
        "qualified_call_publication",
    ] {
        if !matches!(table,"derivation_evidence"|"publication_scan") || crate::repository::has_table(db,table)? {
            scan.visit(table, &["repo"], |_| Ok(()))?;
        }
    }
    if crate::repository::has_table(db, "project_rank_hint")? {
        scan.visit("project_rank_hint", &["repo"], |_| Ok(()))?;
    }
    // Canonical names/text_fts deletion triggers use unique integer PK rowids.
    // Target text_map is disallowed; names rows without owning node are never
    // deleted, and the common insert body refuses a collision with one.
    Ok(())
}
fn no_scip_or_source(db: &Connection, repo: &str) -> Result<()> {
    let bad: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM file WHERE repo=?1 AND source IS NOT NULL) OR EXISTS(SELECT 1 FROM text_map WHERE repo=?1) OR EXISTS(SELECT 1 FROM node WHERE repo=?1 AND scip IS NOT NULL) OR EXISTS(SELECT 1 FROM ref WHERE repo=?1 AND scip IS NOT NULL)", [repo], |r| r.get(0))?;
    ensure!(
        !bad,
        "repair excludes retained source and compiler-owned facts"
    );
    Ok(())
}
pub(crate) fn bounded_payload(db: &Connection, table: &str, repo: &str, limit: u64) -> Result<()> {
    let sql = format!("SELECT count(*),coalesce(sum(octet_length(data)),0) FROM (SELECT data FROM {table} WHERE repo=? LIMIT {})", MAX_ROWS + 1);
    let (n, bytes): (u64, u64) = db.query_row(&sql, [repo], |r| Ok((r.get(0)?, r.get(1)?)))?;
    ensure!(
        n <= MAX_ROWS as u64 && bytes <= limit,
        "repair projection payload exceeds budget"
    );
    Ok(())
}
pub(crate) fn canonical_json(db: &Connection, table: &str, repo: &str, cap: u64) -> Result<Value> {
    let sql =
        format!("SELECT CASE WHEN octet_length(data)<=?1 THEN data END FROM {table} WHERE repo=?2");
    let raw: Option<String> = db
        .query_row(&sql, rusqlite::params![cap, repo], |r| r.get(0))
        .optional()?
        .flatten();
    let raw = raw.context("missing or oversized repair evidence")?;
    let value: Value = serde_json::from_str(&raw).context("invalid repair evidence")?;
    ensure!(
        value.is_object() && serde_json::to_string(&value)? == raw,
        "noncanonical repair evidence"
    );
    Ok(value)
}
fn manifest(db: &Connection, repo: &str) -> Result<BTreeMap<String, (String, String)>> {
    let (count, bytes, max): (u64,u64,u64) = db.query_row(
        "SELECT count(*),coalesce(sum(octet_length(data)),0),coalesce(max(octet_length(data)),0) FROM (SELECT data FROM file WHERE repo=? LIMIT 4097)", [repo], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    ensure!(
        count > 0
            && count <= MAX_FILES as u64
            && bytes <= MAX_FILE_DATA_TOTAL
            && max <= MAX_FILE_DATA,
        "repair file manifest exceeds supported scope"
    );
    let mut stmt = db.prepare("SELECT path,language,ord,
      CASE WHEN json_valid(data) THEN CASE WHEN json_type(data,'$.path')='text' AND json_extract(data,'$.path')=path
      AND json_type(data,'$.language')='text' AND json_extract(data,'$.language')=language
      AND json_type(data,'$.source')='null' AND json_type(data,'$.contentHash')='text'
      AND NOT EXISTS(SELECT 1 FROM json_each(data) GROUP BY key HAVING count(*)>1)
      THEN json_extract(data,'$.contentHash') END END FROM file WHERE repo=? ORDER BY ord")?;
    let mut rows = stmt.query([repo])?;
    let mut out = BTreeMap::new();
    let mut path_bytes = 0usize;
    let mut last = String::new();
    while let Some(r) = rows.next()? {
        let path = r.get_ref(0)?.as_str()?;
        let lang = r.get_ref(1)?.as_str()?;
        let hash: Option<String> = r.get(3)?;
        let hash = hash.context("invalid repair file identity")?;
        ensure!(
            ordinary_path(path, lang)
                && digest(&hash)
                && path > last.as_str()
                && r.get::<_, usize>(2)? == out.len(),
            "invalid repair file manifest"
        );
        path_bytes += path.len();
        ensure!(
            path_bytes <= MAX_PATH_BYTES,
            "repair manifest path budget exceeded"
        );
        last = path.to_owned();
        out.insert(path.to_owned(), (lang.to_owned(), hash));
    }
    ensure!(
        out.len() == count as usize,
        "inconsistent repair file manifest"
    );
    Ok(out)
}
fn proof_ok(
    proof: &Value,
    version: &str,
    files: &BTreeMap<String, (String, String)>,
) -> Result<()> {
    let units = proof["units"]
        .as_object()
        .context("unsupported nonordinary derivation evidence")?;
    ensure!(
        proof["version"].as_str() == Some(version)
            && units.len() == files.len()
            && units.keys().eq(files.keys())
            && units.values().all(|u| u["scoped"] == true)
            && proof["frameworkEvidence"]
                .as_array()
                .is_some_and(Vec::is_empty),
        "unsupported current ordinary derivation evidence"
    );
    Ok(())
}
fn admit(
    db: &Connection,
    repo: &str,
    revision: &str,
    binding: &str,
    version: &str,
) -> Result<Admission> {
    canonical_schema(db)?; // before ANY semantic read, including repo
    let state = crate::repository::read_state(db, repo)?.context("unknown repair repository")?;
    ensure!(
        state.indexed_at.is_some() && state.revision == revision,
        "repair publication conflict"
    );
    no_scip_or_source(db, repo)?;
    if crate::repository::has_table(db, "project_rank_hint")? {
        let marked: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM project_rank_hint WHERE repo=?)",
            [repo],
            |r| r.get(0),
        )?;
        ensure!(
            !marked,
            "repair requires an absence-only project rank profile"
        );
    }
    let files = manifest(db, repo)?;
    let origin = canonical_json(db, "provenance", repo, MAX_ORIGIN)?;
    ensure!(
        origin["origin"] == "worktree"
            && origin["immutable"] == false
            && origin["_localCliRoot"].as_str() == Some(binding)
            && origin["gitState"].is_string()
            && origin
                .as_object()
                .is_some_and(|o| o.keys().all(|k| matches!(
                    k.as_str(),
                    "origin" | "immutable" | "_localCliRoot" | "gitState" | "commit" | "scope"
                ))),
        "repair requires an exact bounded local worktree binding"
    );
    let proof = canonical_json(db, "derivation_evidence", repo, MAX_PROOF)?;
    proof_ok(&proof, version, &files)?;
    let scan = crate::repository::scan(db, repo)?
        .context("repair requires prior full publication evidence")?;
    ensure!(
        scan.complete() && scan.diagnostic_files == 0,
        "repair excludes partial source publication"
    );
    bounded_payload(db, "node", repo, MAX_DERIVED_DATA)?;
    bounded_payload(db, "raw_cache", repo, MAX_DERIVED_DATA)?;
    ownership(db, repo)?;
    Ok(Admission {
        input: DerivedRepairInput {
            revision: revision.into(),
            files,
        },
        proof,
        origin,
        scan,
    })
}
fn source_manifest<'a>(
    files: impl IntoIterator<Item = &'a GraphFile>,
) -> Result<BTreeMap<String, (String, String)>> {
    let mut out = BTreeMap::new();
    for f in files {
        ensure!(
            f.source.is_none()
                && f.diagnostics.is_empty()
                && ordinary_path(&f.path, &f.language)
                && digest(&f.content_hash)
                && f.nodes.iter().all(|n| n.scip_symbol.is_none())
                && f.references.iter().all(|r| r.scip_symbol.is_none()),
            "invalid rederived repair source"
        );
        ensure!(
            out.insert(f.path.clone(), (f.language.clone(), f.content_hash.clone()))
                .is_none(),
            "duplicate repair source"
        );
    }
    Ok(out)
}
fn candidate(
    p: &DerivedRepairPublication,
    old: &Admission,
    repo: &str,
    version: &str,
) -> Result<()> {
    ensure!(
        p.snapshot.repo == repo
            && p.snapshot.revision == old.input.revision
            && p.snapshot.files.len() <= MAX_FILES
            && source_manifest(&p.snapshot.files)? == old.input.files,
        "repair source revision or manifest changed"
    );
    let keys: BTreeSet<_> = p.raw.iter().map(|(k, _)| k.as_str()).collect();
    ensure!(
        keys.len() == p.raw.len()
            && p.raw.len() == old.input.files.len()
            && keys.iter().all(|k| digest(k))
            && source_manifest(p.raw.iter().map(|(_, f)| f))? == old.input.files,
        "repair raw derivation identity changed"
    );
    bound_candidate(p)?;
    proof_ok(&p.evidence, version, &old.input.files)?;
    ensure!(
        p.evidence == old.proof && p.scan == old.scan,
        "repair current ordinary proof or scan changed"
    );
    Ok(())
}
// Count encoded bytes without allocating a second copy of derived graph JSON.
struct Count(usize);
impl std::io::Write for Count {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(data.len())
            .ok_or_else(|| std::io::Error::other("repair serialization budget exceeded"))?;
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn serialized<T: serde::Serialize>(value: &T, cap: usize) -> Result<usize> {
    let mut count = Count(cap);
    serde_json::to_writer(&mut count, value).context("repair derived payload exceeds budget")?;
    Ok(cap - count.0)
}
fn bound_candidate(p: &DerivedRepairPublication) -> Result<()> {
    let mut counts = [0usize; 3];
    let mut bytes = MAX_FILE_DATA_TOTAL as usize;
    for f in &p.snapshot.files {
        for (sum, n) in counts
            .iter_mut()
            .zip([f.nodes.len(), f.edges.len(), f.references.len()])
        {
            *sum = sum
                .checked_add(n)
                .context("repair derived row budget overflow")?;
            ensure!(*sum <= MAX_ROWS, "repair derived row budget exceeded");
        }
        let consumed = serialized(f, bytes.min(MAX_FILE_DATA as usize))?;
        bytes -= consumed;
    }
    let mut bytes = MAX_DERIVED_DATA as usize;
    for (_, f) in &p.raw {
        let consumed = serialized(f, bytes.min(MAX_FILE_DATA as usize))?;
        bytes -= consumed;
    }
    serialized(&p.evidence, MAX_PROOF as usize)?;
    Ok(())
}
pub(crate) fn data_version(db: &Connection) -> Result<i64> {
    Ok(db.pragma_query_value(None, "data_version", |r| r.get(0))?)
}

impl Store {
    /// Owner preflight on an already identity-checked read-only archive.
    /// Never calls ReadView::read_view (which reads repo before schema).
    pub fn check_derived_repair(
        &self,
        repo: &str,
        revision: &str,
        binding: &str,
        version: &str,
    ) -> Result<()> {
        scope(repo, revision, binding, version)?;
        let tx = self.db.unchecked_transaction()?;
        admit(&tx, repo, revision, binding, version)?;
        Ok(())
    }

    /// One same-connection admission, source derivation and actual transactional
    /// repair. The source-side closure cannot use this borrowed writer. The
    /// final fence validates held checkout and lease through the caller.
    #[cfg(unix)]
    pub fn repair_derived<T, F>(
        &mut self,
        repo: &str,
        revision: &str,
        binding: &str,
        version: &str,
        derive: impl FnOnce(&DerivedRepairInput) -> Result<(DerivedRepairPublication, F, T)>,
    ) -> Result<T>
    where
        F: FnOnce() -> Result<()>,
    {
        scope(repo, revision, binding, version)?;
        self.verify_writer_identity()?;
        let start = data_version(&self.db)?;
        let old = {
            let tx = self.db.unchecked_transaction()?;
            admit(&tx, repo, revision, binding, version)?
        };
        ensure!(
            data_version(&self.db)? == start,
            "repair publication changed during admission"
        );
        let (publication, fence, output) = derive(&old.input)?;
        candidate(&publication, &old, repo, version)?;
        ensure!(
            data_version(&self.db)? == start,
            "repair publication changed during derivation"
        );
        self.verify_writer_identity()?;
        let file = self
            .wal_file
            .as_ref()
            .context("missing repair archive identity")?
            .clone();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            data_version(&tx)? == start,
            "repair publication changed before writer acquisition"
        );
        ensure!(
            admit(&tx, repo, revision, binding, version)? == old,
            "repair admission changed before publication"
        );
        // All canonical cascade ownership was just rechecked. Explicit deletion
        // includes orphan edge/ref/node rows that ordinary repo cascade misses.
        tx.execute("DELETE FROM edge WHERE repo=?", [repo])?;
        tx.execute("DELETE FROM ref WHERE repo=?", [repo])?;
        tx.execute("DELETE FROM node WHERE repo=?", [repo])?;
        Store::write_snapshot(
            &tx,
            &publication.snapshot,
            Some(Some(revision)),
            &publication.raw,
            Some(&publication.evidence),
            Some(&old.origin),
            Some(&publication.scan),
            true,
        )?;
        let bad:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM node n WHERE n.repo=?1 AND NOT EXISTS(SELECT 1 FROM file f WHERE f.repo=n.repo AND f.path=n.path)) OR EXISTS(SELECT 1 FROM edge e WHERE e.repo=?1 AND (NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=e.repo AND n.id=e.src) OR NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=e.repo AND n.id=e.dst))) OR EXISTS(SELECT 1 FROM ref r WHERE r.repo=?1 AND NOT EXISTS(SELECT 1 FROM node n WHERE n.repo=r.repo AND n.id=r.src))",[repo],|r|r.get(0))?;
        ensure!(!bad, "incomplete derived repair");
        fence()?;
        ensure!(
            file.state()? == crate::ArchivePathState::Same
                && !crate::wal_path::native_file_moved(&tx)?,
            "repair archive identity changed"
        );
        ensure!(
            data_version(&tx)? == start,
            "repair publication changed before commit"
        );
        tx.commit()?;
        Ok(output)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::{Edge, Node, Reference};
    use serde_json::json;
    use std::path::Path;

    const EPOCH: &str = "repair-test-current";
    const REV: &str = "cg1-ast:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const BINDING: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    fn graph(path: &str, id: &str) -> GraphFile {
        GraphFile {
            path: path.into(),
            language: "typescript".into(),
            content_hash: "c".repeat(64),
            nodes: vec![Node {
                id: id.into(),
                kind: "function".into(),
                name: id.into(),
                qualified_name: id.into(),
                file_path: path.into(),
                language: "typescript".into(),
                start_line: 1,
                end_line: 1,
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    fn publication(repo: &str) -> DerivedRepairPublication {
        let own = if repo == "target" {
            "target-only"
        } else {
            "peer-only"
        };
        let path = if repo == "target" {
            "target.ts"
        } else {
            "peer.ts"
        };
        let mut files = vec![graph("entry.ts", "same"), graph(path, own)];
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files[0].edges.push(Edge {
            source: "same".into(),
            target: own.into(),
            kind: "calls".into(),
            line: Some(1),
            column: Some(0),
            provenance: "heuristic".into(),
            ..Default::default()
        });
        files[0].references.push(Reference {
            from_node_id: "same".into(),
            reference_kind: "function_ref".into(),
            line: 1,
            column: 0,
            ..Default::default()
        });
        let mut units = BTreeMap::new();
        for f in &files {
            units.insert(f.path.clone(), json!({"scoped":true}));
        }
        let evidence = json!({"version":EPOCH,"units":units,"health":{"eligible":1,"attempted":1,"pending":0},"frameworkEvidence":[]});
        let raw = files
            .iter()
            .enumerate()
            .map(|(i, f)| (format!("{:064x}", i), f.clone()))
            .collect();
        DerivedRepairPublication {
            snapshot: Snapshot {
                repo: repo.into(),
                revision: REV.into(),
                files,
            },
            raw,
            evidence,
            scan: ScanAccounting::from_counts(2, 0, 0, 0, 0).unwrap(),
        }
    }
    fn origin() -> Value {
        json!({"origin":"worktree","immutable":false,"gitState":"notObserved","_localCliRoot":BINDING})
    }
    fn seed(path: &Path) -> Store {
        let mut store = Store::open(path).unwrap();
        for id in ["target", "peer"] {
            let p = publication(id);
            store
                .replace_with_scan_evidence(
                    &p.snapshot,
                    None,
                    &p.raw,
                    &p.evidence,
                    Some(&origin()),
                    &p.scan,
                )
                .unwrap();
        }
        store
    }
    fn damaged(store: &Store) {
        store.db.pragma_update(None, "foreign_keys", false).unwrap();
        store
            .db
            .execute("DELETE FROM edge WHERE repo='target'", [])
            .unwrap();
        store.db.execute("INSERT INTO ref(repo,src,kind,line,col,scip) VALUES('target','orphan','function_ref',2,1,NULL)",[]).unwrap();
        store.db.pragma_update(None, "foreign_keys", true).unwrap();
    }
    fn counts(db: &Connection, repo: &str) -> (i64, i64, i64) {
        db.query_row("SELECT (SELECT count(*) FROM edge WHERE repo=?1),(SELECT count(*) FROM ref WHERE repo=?1),(SELECT count(*) FROM names JOIN node ON node.sid=names.rowid WHERE node.repo=?1)",[repo],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap()
    }
    fn actual_repair(store: &mut Store) -> Result<()> {
        store.repair_derived("target", REV, BINDING, EPOCH, |_| {
            Ok((publication("target"), || Ok(()), ()))
        })
    }
    #[test]
    fn same_revision_projection_repair_is_atomic_for_pinned_and_fresh_readers() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("graph.sqlite");
        let mut s = seed(&path);
        damaged(&s);
        let peer = counts(&s.db, "peer");
        let old = Store::open_read_only(&path).unwrap();
        let view = old.db.unchecked_transaction().unwrap();
        assert_eq!(counts(&view, "target"), (0, 2, 2));
        actual_repair(&mut s).unwrap();
        assert_eq!(s.revision("target").unwrap().as_deref(), Some(REV));
        assert_eq!(counts(&view, "target"), (0, 2, 2));
        let fresh = Store::open_read_only(&path).unwrap();
        assert_eq!(counts(&fresh.db, "target"), (1, 1, 2));
        assert_eq!(counts(&fresh.db, "peer"), peer);
        actual_repair(&mut s).unwrap();
        assert_eq!(counts(&s.db, "target"), (1, 1, 2));
        assert_eq!(counts(&s.db, "peer"), peer);
    }
    #[test]
    fn same_revision_external_commit_is_not_authority_to_overwrite() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("graph.sqlite");
        let mut s = seed(&path);
        damaged(&s);
        let external = Connection::open(&path).unwrap();
        let old: i64 = external
            .query_row("SELECT indexed_at FROM repo WHERE id='target'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let err = s
            .repair_derived("target", REV, BINDING, EPOCH, |_| {
                external.execute(
                    "UPDATE repo SET indexed_at=indexed_at+1 WHERE id='target'",
                    [],
                )?;
                Ok((publication("target"), || Ok(()), ()))
            })
            .unwrap_err();
        assert!(err.to_string().contains("changed during derivation"));
        assert_eq!(
            external
                .query_row("SELECT indexed_at FROM repo WHERE id='target'", [], |r| r
                    .get::<_, i64>(
                    0
                ))
                .unwrap(),
            old + 1
        );
        assert_eq!(s.revision("target").unwrap().as_deref(), Some(REV));
        assert_eq!(counts(&s.db, "target"), (0, 2, 2));
        actual_repair(&mut s).unwrap();
        assert_eq!(counts(&s.db, "target"), (1, 1, 2));
    }
    #[test]
    fn foreign_ownership_and_unknown_rank_profile_refuse_without_cascade() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("graph.sqlite");
        let mut s = seed(&path);
        // Legitimate overlapping 'same' IDs own their respective actual parents.
        actual_repair(&mut s).unwrap();
        let original_target = counts(&s.db, "target");
        let original_peer = counts(&s.db, "peer");
        for (add,remove) in [
          ("INSERT INTO ref(repo,src,kind,line,col) VALUES('peer','target-only','function_ref',999,0)","DELETE FROM ref WHERE repo='peer' AND line=999"),
          ("INSERT INTO edge VALUES('peer','same','target-only','calls',999,0,'heuristic')","DELETE FROM edge WHERE repo='peer' AND line=999"),
          ("INSERT INTO ref(repo,src,kind,line,col) VALUES('target','peer-only','function_ref',999,0)","DELETE FROM ref WHERE repo='target' AND line=999"),
          ("INSERT INTO direct_call_site VALUES('peer','same','target-only',999,0,1)","DELETE FROM direct_call_site WHERE repo='peer' AND line=999"),
          ("INSERT INTO text_map(repo,path,bytes) VALUES('peer','target.ts',0)","DELETE FROM text_map WHERE repo='peer' AND path='target.ts'"),
        ] {
            s.db.pragma_update(None,"foreign_keys",false).unwrap();s.db.execute(add,[]).unwrap();s.db.pragma_update(None,"foreign_keys",true).unwrap();
            let target=counts(&s.db,"target");let peer=counts(&s.db,"peer");
            let err=actual_repair(&mut s).unwrap_err();assert!(err.to_string().contains("cross-repository"),"{err}");
            assert_eq!(counts(&s.db,"target"),target);assert_eq!(counts(&s.db,"peer"),peer);
            s.db.execute(remove,[]).unwrap();
        }
        assert_eq!(counts(&s.db, "target"), original_target);
        assert_eq!(counts(&s.db, "peer"), original_peer);
        s.db.execute_batch(RANK_HINT_SQL).unwrap();
        s.db.execute(
            "INSERT INTO project_rank_hint VALUES('peer',?,'example.com/peer',NULL)",
            [REV],
        )
        .unwrap();
        actual_repair(&mut s).unwrap();
        let peer: String =
            s.db.query_row(
                "SELECT go_token FROM project_rank_hint WHERE repo='peer'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(peer, "example.com/peer");
        s.db.execute(
            "INSERT INTO project_rank_hint VALUES('target',?,NULL,NULL)",
            [REV],
        )
        .unwrap();
        assert!(actual_repair(&mut s)
            .unwrap_err()
            .to_string()
            .contains("rank profile"));
        assert_eq!(counts(&s.db, "target"), original_target);
    }
    #[test]
    fn exact_schema_and_unassignable_fts_never_authorize_unrelated_cleanup() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("graph.sqlite");
        let mut s = seed(&path);
        damaged(&s);
        s.db.execute_batch("CREATE TRIGGER foreign_trigger BEFORE DELETE ON repo BEGIN DELETE FROM ref WHERE repo='peer'; END;").unwrap();
        let err = actual_repair(&mut s).unwrap_err();
        assert!(err.to_string().contains("unsupported archive schema"));
        assert_eq!(counts(&s.db, "target"), (0, 2, 2));
        assert_eq!(counts(&s.db, "peer"), (1, 1, 2));
        s.db.execute_batch("DROP TRIGGER foreign_trigger").unwrap();
        let sid: i64 =
            s.db.query_row("SELECT max(sid)+1 FROM node", [], |r| r.get(0))
                .unwrap();
        s.db.execute("INSERT INTO names(rowid,name,qname,path,segments) VALUES(?,'unknown','unknown','unknown','unknown')",[sid]).unwrap();
        let err = actual_repair(&mut s).unwrap_err();
        assert!(err.to_string().contains("unassignable name row"), "{err:#}");
        assert_eq!(counts(&s.db, "target"), (0, 2, 2));
        assert_eq!(counts(&s.db, "peer"), (1, 1, 2));
        assert!(s
            .db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM names WHERE rowid=?)",
                [sid],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
    }
    #[test]
    fn actual_sqlite_full_or_final_identity_refusal_rolls_back_repair() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("graph.sqlite");
        let mut s = seed(&path);
        damaged(&s);
        let old = Store::open_read_only(&path).unwrap();
        let view = old.db.unchecked_transaction().unwrap();
        assert_eq!(counts(&view, "target"), (0, 2, 2));
        let err = s
            .repair_derived("target", REV, BINDING, EPOCH, |_| {
                Ok((
                    publication("target"),
                    || anyhow::bail!("final held source changed"),
                    (),
                ))
            })
            .unwrap_err();
        assert!(err.to_string().contains("final held source changed"));
        assert_eq!(counts(&s.db, "target"), (0, 2, 2));
        let pages: i64 =
            s.db.pragma_query_value(None, "page_count", |r| r.get(0))
                .unwrap();
        s.db.pragma_update(None, "max_page_count", pages).unwrap();
        let err = s
            .repair_derived("target", REV, BINDING, EPOCH, |_| {
                let mut p = publication("target");
                p.snapshot.files[0].nodes[0].metadata = Value::String("x".repeat(350_000));
                Ok((p, || Ok(()), ()))
            })
            .unwrap_err();
        assert!(
            err.chain().any(|e| e
                .downcast_ref::<rusqlite::Error>()
                .and_then(rusqlite::Error::sqlite_error_code)
                == Some(rusqlite::ErrorCode::DiskFull)),
            "{err:#}"
        );
        assert_eq!(counts(&view, "target"), (0, 2, 2));
        let fresh = Store::open_read_only(&path).unwrap();
        assert_eq!(counts(&fresh.db, "target"), (0, 2, 2));
        assert_eq!(counts(&fresh.db, "peer"), (1, 1, 2));
        s.db.pragma_update(None, "max_page_count", 2_147_483_646i64)
            .unwrap();
        actual_repair(&mut s).unwrap();
        assert_eq!(counts(&s.db, "target"), (1, 1, 2));
        assert_eq!(counts(&view, "target"), (0, 2, 2));
    }
}
