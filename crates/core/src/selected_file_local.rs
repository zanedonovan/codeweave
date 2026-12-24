//! Explicit, bounded selected-only certificates. This is not a full scan or
//! ordinary module proof, and no existing repository is implicitly activated.
use crate::repair_derived::{
    bounded_key, bounded_payload, canonical_json, canonical_schema_for_selection, data_version,
    digest, ownership,
};
use crate::{GraphFile, Snapshot, Store};
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, TransactionBehavior};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
const PREFIX: &str = "cg1-selected:v1:";
const PROFILE: &str = "file-local-v1";
const MAX_FILES: usize = 256;
const MAX_BYTES: u64 = 32 * 1024 * 1024;
const MAX_ONE: u64 = 1024 * 1024;
const MAX_NODES: usize = 262_144;
const NO_FACT_TABLES: &[&str] = &[
    "edge",
    "ref",
    "text_map",
    "virtual_site",
    "contract_site",
    "redux_dispatch_site",
    "direct_call_site",
    "event_bus_site",
    "publication_scan",
    "project_rank_hint",
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Subject {
    repo: String,
    binding: String,
    version: String,
    paths: Vec<String>,
}
fn local_language(p: &str) -> Option<&'static str> {
    if !bounded_key(p)
        || p.split('/').count() > 64
        || !p.split('/').all(|c| {
            !c.is_empty()
                && !c.starts_with('.')
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
    {
        return None;
    }
    if p.ends_with(".yaml") || p.ends_with(".yml") {
        Some("yaml")
    } else if p.ends_with(".properties") {
        Some("properties")
    } else if p.ends_with(".twig") {
        Some("twig")
    } else {
        None
    }
}
impl Subject {
    fn new(repo: &str, binding: &str, version: &str, paths: &[String]) -> Result<Self> {
        ensure!(
            !repo.trim().is_empty()
                && repo.len() <= 256
                && !repo.chars().any(char::is_control)
                && digest(binding)
                && !version.is_empty()
                && version.len() <= 128
                && !version.chars().any(char::is_control),
            "invalid selected scope identity"
        );
        ensure!(
            !paths.is_empty() && paths.len() <= MAX_FILES,
            "selected path count exceeds budget"
        );
        let sorted: BTreeSet<_> = paths.iter().cloned().collect();
        ensure!(
            sorted.len() == paths.len()
                && sorted.iter().all(|p| local_language(p).is_some())
                && sorted.iter().map(String::len).sum::<usize>() <= 4 * 1024 * 1024,
            "invalid selected path catalog"
        );
        Ok(Self {
            repo: repo.into(),
            binding: binding.into(),
            version: version.into(),
            paths: sorted.into_iter().collect(),
        })
    }
}
fn frame(h: &mut Sha256, b: &str) {
    h.update((b.len() as u64).to_le_bytes());
    h.update(b.as_bytes());
}
fn revision(version: &str, files: &[GraphFile]) -> String {
    let mut h = Sha256::new();
    for s in [PROFILE, version] {
        frame(&mut h, s);
    }
    for f in files {
        for s in [&f.path, &f.language, &f.content_hash] {
            frame(&mut h, s);
        }
    }
    format!("{PREFIX}{:x}", h.finalize())
}
fn raw_key(version: &str, f: &GraphFile) -> String {
    let mut h = Sha256::new();
    for s in [
        "file-local-raw-v1",
        version,
        &f.path,
        &f.language,
        &f.content_hash,
    ] {
        frame(&mut h, s);
    }
    format!("{:x}", h.finalize())
}
fn evidence(version: &str, files: &[GraphFile]) -> Value {
    json!({"version":version,"health":{"eligible":0,"attempted":0,"pending":0},"units":null,"frameworkEvidence":[],"fileLocalSelected":{"profile":PROFILE,"files":files.iter().map(|f|json!({"path":f.path,"language":f.language,"sha256":f.content_hash})).collect::<Vec<_>>()}})
}
fn origin(binding: &str) -> Value {
    json!({"origin":"scopedWorktree","immutable":false,"gitState":"selectedPathsOnly","_localCliRoot":binding})
}
struct Count {
    remaining: usize,
}
impl std::io::Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.remaining = self
            .remaining
            .checked_sub(bytes.len())
            .ok_or_else(|| std::io::Error::other("selected fact byte budget exceeded"))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn facts(files: &[GraphFile], paths: &[String]) -> Result<()> {
    ensure!(
        !files.is_empty() && files.len() <= MAX_FILES && files.len() == paths.len(),
        "selected graph catalog mismatch"
    );
    let mut count = Count {
        remaining: MAX_BYTES as usize,
    };
    let mut ids = BTreeSet::new();
    for (f, path) in files.iter().zip(paths) {
        ensure!(
            f.path == *path
                && local_language(path) == Some(f.language.as_str())
                && digest(&f.content_hash)
                && f.source.is_none()
                && f.edges.is_empty()
                && f.references.is_empty()
                && f.diagnostics.is_empty(),
            "invalid selected file-local graph facts"
        );
        for n in &f.nodes {
            ensure!(
                matches!(f.language.as_str(), "yaml" | "properties")
                    && bounded_key(&n.id)
                    && ids.len() < MAX_NODES
                    && ids.insert(n.id.as_str())
                    && n.kind == "constant"
                    && n.file_path == f.path
                    && n.language == f.language
                    && bounded_key(&n.qualified_name)
                    && n.qualified_name.len() <= 1024
                    && bounded_key(&n.name)
                    && Some(n.name.as_str()) == n.qualified_name.rsplit('.').next()
                    && n.signature.as_deref() == Some(n.qualified_name.as_str())
                    && n.docstring.is_none()
                    && n.scip_symbol.is_none()
                    && n.metadata == json!({"configKeyOrigin":"structural-v1"})
                    && n.start_line > 0
                    && (n.start_line, n.start_column) < (n.end_line, n.end_column),
                "invalid selected local constant"
            );
        }
        let prev = count.remaining;
        serde_json::to_writer(&mut count, f)?;
        ensure!(
            prev - count.remaining <= MAX_ONE as usize,
            "selected file graph exceeds budget"
        );
    }
    Ok(())
}
fn no_other_facts(db: &Connection, repo: &str) -> Result<()> {
    for t in NO_FACT_TABLES {
        if crate::repository::has_table(db, t)? {
            let any: bool = db.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {t} WHERE repo=?)"),
                [repo],
                |r| r.get(0),
            )?;
            ensure!(
                !any,
                "selected repository contains out-of-profile facts or evidence"
            );
        }
    }
    Ok(())
}
fn graph_rows(db: &Connection, repo: &str) -> Result<Vec<GraphFile>> {
    let (n,bytes,max):(u64,u64,u64)=db.query_row("SELECT count(*),coalesce(sum(octet_length(data)),0),coalesce(max(octet_length(data)),0) FROM (SELECT data FROM file WHERE repo=? LIMIT 257)",[repo],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    ensure!(
        n > 0 && n <= MAX_FILES as u64 && bytes <= MAX_BYTES && max <= MAX_ONE,
        "selected file data exceeds bounded scope"
    );
    let mut q = db.prepare(
        "SELECT path,language,data,source IS NULL,ord FROM file WHERE repo=? ORDER BY ord",
    )?;
    let mut rows = q.query([repo])?;
    let mut files = vec![];
    while let Some(r) = rows.next()? {
        let data = r.get_ref(2)?.as_str()?;
        let f: GraphFile = serde_json::from_str(data)?;
        ensure!(
            f.path == r.get_ref(0)?.as_str()?
                && f.language == r.get_ref(1)?.as_str()?
                && r.get::<_, bool>(3)?
                && r.get::<_, usize>(4)? == files.len()
                && serde_json::to_string(&f)? == data,
            "selected file row disagrees with canonical facts"
        );
        files.push(f);
    }
    ensure!(files.len() == n as usize, "selected file row count changed");
    Ok(files)
}
fn verify_raw(db: &Connection, sub: &Subject, files: &[GraphFile]) -> Result<()> {
    bounded_payload(db, "raw_cache", &sub.repo, MAX_BYTES)?;
    let mut expected = BTreeMap::new();
    for f in files {
        ensure!(
            expected.insert(raw_key(&sub.version, f), f).is_none(),
            "duplicate selected raw key"
        );
    }
    let mut q = db.prepare("SELECT key,data FROM raw_cache WHERE repo=?")?;
    let mut rows = q.query([&sub.repo])?;
    while let Some(r) = rows.next()? {
        let f = expected
            .remove(r.get_ref(0)?.as_str()?)
            .context("unexpected selected raw fact row")?;
        ensure!(
            serde_json::to_string(f)? == r.get_ref(1)?.as_str()?,
            "selected raw facts disagree with file facts"
        );
    }
    ensure!(expected.is_empty(), "missing selected raw facts");
    Ok(())
}
fn verify_nodes(db: &Connection, repo: &str, files: &[GraphFile]) -> Result<()> {
    bounded_payload(db, "node", repo, MAX_BYTES)?;
    let mut expected = BTreeMap::new();
    for f in files {
        for n in &f.nodes {
            ensure!(
                expected.insert(n.id.as_str(), n).is_none(),
                "duplicate selected node"
            );
        }
    }
    let mut q=db.prepare("SELECT sid,id,path,name,qname,kind,language,start_line,end_line,scip,data FROM node WHERE repo=?")?;
    let mut rows = q.query([repo])?;
    while let Some(r) = rows.next()? {
        let n = expected
            .remove(r.get_ref(1)?.as_str()?)
            .context("unexpected selected node row")?;
        ensure!(
            n.file_path == r.get_ref(2)?.as_str()?
                && n.name == r.get_ref(3)?.as_str()?
                && n.qualified_name == r.get_ref(4)?.as_str()?
                && n.kind == r.get_ref(5)?.as_str()?
                && n.language == r.get_ref(6)?.as_str()?
                && n.start_line == r.get::<_, u32>(7)?
                && n.end_line == r.get::<_, u32>(8)?
                && r.get::<_, Option<String>>(9)?.is_none()
                && serde_json::to_string(n)? == r.get_ref(10)?.as_str()?,
            "selected node row disagrees with facts"
        );
        let sid: i64 = r.get(0)?;
        // Compare only bounded expected values at the unique rowid. Never
        // materialize arbitrary damaged FTS payloads in the reader/writer.
        let matches: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM names WHERE rowid=?1 AND name=?2 AND qname=?3 AND path=?4 AND segments=?5)",
            rusqlite::params![sid,n.name,n.qualified_name,n.file_path,crate::store::segments(&n.name)], |r|r.get(0))?;
        ensure!(matches, "selected name projection disagrees with facts");
    }
    ensure!(expected.is_empty(), "missing selected node facts");
    Ok(())
}
#[derive(Debug, PartialEq)]
enum PriorState {
    Absent,
    Marker(String),
    Selected {
        revision: String,
        files: Vec<GraphFile>,
    },
}
impl PriorState {
    fn revision(&self) -> Option<&str> {
        match self {
            Self::Absent => None,
            Self::Marker(r) | Self::Selected { revision: r, .. } => Some(r),
        }
    }
}
fn admit(db: &Connection, sub: &Subject, fresh: bool) -> Result<PriorState> {
    // Same exact audited built-in schema projection and cross-repo ownership
    // guard as repair, allowing only known optional publication tables here.
    canonical_schema_for_selection(db)?;
    ownership(db, &sub.repo)?;
    let state = crate::repository::read_state(db, &sub.repo)?;
    let Some(state) = state else {
        ensure!(
            fresh && db.query_row("SELECT count(*) FROM repo", [], |r| r.get::<_, u64>(0))? == 0,
            "unknown repository in existing archive"
        );
        return Ok(PriorState::Absent);
    };
    ensure!(
        !fresh,
        "created selected archive already has repository state"
    );
    if state.indexed_at.is_none() {
        return Ok(PriorState::Marker(state.revision));
    }
    ensure!(
        state.revision.starts_with(PREFIX)
            && digest(state.revision.strip_prefix(PREFIX).unwrap_or("")),
        "existing repository is not a current selected-only publication"
    );
    no_other_facts(db, &sub.repo)?;
    let files = graph_rows(db, &sub.repo)?;
    facts(&files, &sub.paths)?;
    ensure!(
        revision(&sub.version, &files) == state.revision
            && canonical_json(db, "derivation_evidence", &sub.repo, 16 * 1024 * 1024)?
                == evidence(&sub.version, &files)
            && canonical_json(db, "provenance", &sub.repo, 64 * 1024)? == origin(&sub.binding),
        "selected proof, revision, or checkout binding changed"
    );
    verify_raw(db, sub, &files)?;
    verify_nodes(db, &sub.repo, &files)?;
    ensure!(
        crate::edge_semantics::has_published_qualifiers(db, &sub.repo)?,
        "selected publication evidence missing"
    );
    Ok(PriorState::Selected {
        revision: state.revision,
        files,
    })
}

/// A read-only admission is bound to the same reader connection and archive.
/// The CLI keeps it alive while it acquires exactly the selected source bodies.
#[cfg(unix)]
pub struct SelectedAdmission {
    subject: Subject,
    old: PriorState,
    observed_version: i64,
    file: crate::wal_path::WalFile,
    reader_instance: std::sync::Arc<()>,
}
#[cfg(unix)]
impl crate::ReadOnlyArchive {
    pub fn selected_admission(
        &self,
        repo: &str,
        binding: &str,
        version: &str,
        paths: &[String],
    ) -> Result<SelectedAdmission> {
        let subject = Subject::new(repo, binding, version, paths)?;
        self.verify_current()?;
        let observed_version = data_version(&self.store().db)?;
        let old = {
            let read = self.store().db.unchecked_transaction()?;
            admit(&read, &subject, false)?
        };
        self.verify_current()?;
        ensure!(
            data_version(&self.store().db)? == observed_version,
            "selected archive changed during admission"
        );
        Ok(SelectedAdmission {
            subject,
            old,
            observed_version,
            file: self.file.clone(),
            reader_instance: self.instance.clone(),
        })
    }
    fn verify_selected_admission(&self, a: &SelectedAdmission) -> Result<()> {
        self.verify_current()?;
        ensure!(
            std::sync::Arc::ptr_eq(&self.instance, &a.reader_instance)
                && self.file.same(&a.file)
                && data_version(&self.store().db)? == a.observed_version,
            "selected archive changed after pinned admission"
        );
        Ok(())
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedOutcome {
    pub published: bool,
    pub revision: String,
    pub base_revision: Option<String>,
    pub files: usize,
    pub nodes: usize,
    pub changed: Vec<String>,
    pub created: Vec<String>,
}

/// A one-operation writer. Fresh main must be an exclusively-created retained
/// empty inode; existing writer admission uses the actual same reader archive.
/// The caller owns an explicit archive lease and actual held checkout fence.
#[cfg(unix)]
pub struct SelectedWriter<'a> {
    store: Store,
    subject: Subject,
    prior: Option<(&'a crate::ReadOnlyArchive, &'a SelectedAdmission)>,
}
#[cfg(unix)]
impl<'a> SelectedWriter<'a> {
    pub fn created(
        path: &std::path::Path,
        parent: &std::fs::File,
        main: &std::fs::File,
        repo: &str,
        binding: &str,
        version: &str,
        paths: &[String],
    ) -> Result<Self> {
        let subject = Subject::new(repo, binding, version, paths)?;
        let (db, file) = crate::wal_path::WalFile::selected_created(path, parent, main)?;
        let store = Store::init_selected_created(db, file)?;
        store.verify_writer_identity()?;
        Ok(Self {
            store,
            subject,
            prior: None,
        })
    }
    pub fn existing(reader: &'a crate::ReadOnlyArchive, a: &'a SelectedAdmission) -> Result<Self> {
        reader.verify_selected_admission(a)?;
        let (db, file) = reader.file.selected_existing()?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        crate::store::validate(&db)?;
        crate::search::register_functions(&db)?;
        db.pragma_update(None, "foreign_keys", true)?;
        let store = Store {
            db,
            wal_file: Some(file),
        };
        store.verify_writer_identity()?;
        reader.verify_selected_admission(a)?;
        Ok(Self {
            store,
            subject: a.subject.clone(),
            prior: Some((reader, a)),
        })
    }
    pub fn publish(
        mut self,
        mut files: Vec<GraphFile>,
        fence: impl FnOnce() -> Result<()>,
    ) -> Result<SelectedOutcome> {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        facts(&files, &self.subject.paths)?;
        let sub = &self.subject;
        let fresh = self.prior.is_none();
        self.store.verify_writer_identity()?;
        let observed = data_version(&self.store.db)?;
        let old = {
            let tx = self.store.db.unchecked_transaction()?;
            admit(&tx, sub, fresh)?
        };
        if let Some((reader, proof)) = self.prior {
            reader.verify_selected_admission(proof)?;
            ensure!(old == proof.old, "selected writer admission changed");
        } else {
            ensure!(
                matches!(old, PriorState::Absent),
                "fresh selected archive is not empty"
            );
        }
        ensure!(
            data_version(&self.store.db)? == observed,
            "selected writer changed after admission"
        );
        let rev = revision(&sub.version, &files);
        let mut changed = vec![];
        let mut created = vec![];
        if let PriorState::Selected {
            revision: previous,
            files: prior,
        } = &old
        {
            for (a, b) in prior.iter().zip(&files) {
                if a.content_hash != b.content_hash {
                    changed.push(b.path.clone());
                }
            }
            if *previous == rev {
                ensure!(
                    prior == &files,
                    "same selected revision has different facts"
                );
            }
        } else {
            created = files.iter().map(|f| f.path.clone()).collect();
        }
        let published = old.revision() != Some(rev.as_str());
        let nodes = files.iter().map(|f| f.nodes.len()).sum();
        let report = SelectedOutcome {
            published,
            revision: rev.clone(),
            base_revision: old.revision().map(str::to_owned),
            files: files.len(),
            nodes,
            changed,
            created,
        };
        let file = self
            .store
            .wal_file
            .as_ref()
            .context("missing selected archive identity")?
            .clone();
        self.store.verify_writer_identity()?;
        let tx = self
            .store
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            data_version(&tx)? == observed && admit(&tx, sub, fresh)? == old,
            "selected admission changed before writer acquisition"
        );
        if let Some((reader, proof)) = self.prior {
            reader.verify_selected_admission(proof)?;
        }
        if published {
            let proof = evidence(&sub.version, &files);
            let provenance = origin(&sub.binding);
            let raw: Vec<_> = files
                .iter()
                .map(|f| (raw_key(&sub.version, f), f.clone()))
                .collect();
            let snapshot = Snapshot {
                repo: sub.repo.clone(),
                revision: rev,
                files,
            };
            Store::write_snapshot(
                &tx,
                &snapshot,
                Some(old.revision()),
                &raw,
                Some(&proof),
                Some(&provenance),
                None,
                true,
            )?;
            let post = admit(&tx, sub, false)?;
            ensure!(
                matches!(&post,PriorState::Selected{revision,files} if revision==&snapshot.revision&&files==&snapshot.files),
                "selected committed facts did not match publication"
            );
        }
        // Final source/ancestor/lease fence after all SQLite writes, before
        // commit. Reader admission checks guard same-connection external ABA.
        fence()?;
        if let Some((reader, proof)) = self.prior {
            reader.verify_selected_admission(proof)?;
        }
        ensure!(
            file.state()? == crate::ArchivePathState::Same
                && !crate::wal_path::native_file_moved(&tx)?
                && data_version(&tx)? == observed,
            "selected archive or writer changed before commit"
        );
        tx.commit()?;
        Ok(report)
    }
}

/// No source/metadata values in status, and never an inference of full coverage.
pub(crate) fn reported_scope(
    db: &Connection,
    repo: &str,
    rev: &str,
    files_count: u64,
) -> Result<Option<Value>> {
    if !rev.starts_with(PREFIX) {
        return Ok(None);
    }
    // This is a bounded presentation check of the actual selected catalog and
    // its revision, not extended checkout or writer authority.
    canonical_schema_for_selection(db)?;
    no_other_facts(db, repo)?;
    let provenance = canonical_json(db, "provenance", repo, 64 * 1024)?;
    let binding = provenance["_localCliRoot"]
        .as_str()
        .context("missing selected origin binding")?;
    ensure!(
        digest(binding)
            && provenance == origin(binding)
            && crate::edge_semantics::has_published_qualifiers(db, repo)?,
        "selected status origin or revision evidence disagrees"
    );
    let proof = canonical_json(db, "derivation_evidence", repo, 16 * 1024 * 1024)?;
    let version = proof["version"]
        .as_str()
        .context("invalid selected status proof")?;
    let files = graph_rows(db, repo)?;
    let paths = files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
    ensure!(
        paths.windows(2).all(|p| p[0] < p[1]),
        "invalid selected status catalog order"
    );
    facts(&files, &paths)?;
    ensure!(
        files.len() as u64 == files_count
            && revision(version, &files) == rev
            && proof == evidence(version, &files),
        "selected status proof disagrees with graph"
    );
    Ok(Some(
        json!({"kind":"fileLocalSelected","files":files_count,"scope":"selectedPathsOnly"}),
    ))
}
#[cfg(all(test, unix))]
mod tests;
