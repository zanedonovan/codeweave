use crate::{GraphFile, Snapshot};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use serde::de::DeserializeOwned;
use std::{path::Path, time::Duration};

pub struct Store {
    pub(crate) db: Connection,
    pub(crate) wal_file: Option<crate::wal_path::WalFile>,
}
pub(crate) fn decode<T: DeserializeOwned>(data: String) -> rusqlite::Result<T> {
    serde_json::from_str(&data).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })
}
fn scip(s: Option<&str>) -> Option<&str> {
    let s = s?;
    let mut p = s.splitn(5, ' ');
    let scheme = p.next()?;
    if scheme.is_empty() || scheme == "local" {
        return None;
    }
    for _ in 0..3 {
        if p.next()?.is_empty() {
            return None;
        }
    }
    (!p.next()?.trim().is_empty()).then_some(s)
}
pub(crate) fn segments(s: &str) -> String {
    let mut out = String::new();
    let mut previous = ' ';
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_alphanumeric() {
            out.push(' ')
        } else {
            if c.is_uppercase()
                && (previous.is_lowercase()
                    || previous.is_uppercase() && chars.peek().is_some_and(|x| x.is_lowercase()))
            {
                out.push(' ')
            }
            out.extend(c.to_lowercase());
        }
        previous = c;
    }
    // Retain every original token and position (including repeats and terms
    // after the 12th): the public query command shares this FTS column.
    // Append only genuinely new normalized postings for bounded explore.
    let mut extra = crate::identifier_words::segments(s);
    for legacy in out.split_whitespace() {
        extra.retain(|word| word != legacy);
        if extra.is_empty() {
            break;
        }
    }
    for word in extra {
        out.push(' ');
        out.push_str(&word);
    }
    out
}
pub(crate) fn validate(db: &Connection) -> Result<()> {
    let app: i64 = db.pragma_query_value(None, "application_id", |r| r.get(0))?;
    let v: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    ensure!(app == 0x43475253, "not a code graph database");
    ensure!(
        v == 4,
        "unsupported graph schema version: {v}; open once with the writer (setup) to migrate v2/v3"
    );
    Ok(())
}
pub(crate) fn has_evidence(db: &Connection) -> Result<bool> {
    Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='derivation_evidence')", [], |r|r.get(0))?)
}
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if path == Path::new(":memory:") {
            return Self::memory();
        }
        let (db, file) = crate::wal_path::WalFile::open(path)?;
        Self::init(db, false, Some(file))
    }
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|error| {
            if error.sqlite_error_code() == Some(rusqlite::ErrorCode::CannotOpen)
                && path
                    .symlink_metadata()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
            {
                anyhow::Error::new(error).context("archive not found; not initialized")
            } else {
                error.into()
            }
        })?;
        Self::init(db, true, None)
    }
    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, false, None)
    }
    pub(crate) fn init(
        db: Connection,
        ro: bool,
        wal_file: Option<crate::wal_path::WalFile>,
    ) -> Result<Self> {
        Self::init_impl(db, ro, wal_file, false)
    }
    #[cfg(unix)]
    pub(crate) fn init_selected_created(db: Connection, file: crate::wal_path::WalFile) -> Result<Self> {
        Self::init_impl(db, false, Some(file), true)
    }
    fn init_impl(
        mut db: Connection, ro: bool, wal_file: Option<crate::wal_path::WalFile>, selected_created: bool,
    ) -> Result<Self> {
        // A rejected foreign/damaged archive must not run a SQLite last-close
        // checkpoint as a side effect of testing its schema.
        db.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
        db.busy_timeout(Duration::from_secs(5))?;
        crate::search::register_functions(&db)?;
        db.pragma_update(None, "foreign_keys", true)?;
        if ro {
            db.pragma_update(None, "query_only", true)?;
            validate(&db)?
        } else {
            #[cfg(unix)]
            if selected_created {
                let file=wal_file.as_ref().context("missing selected archive identity")?;
                ensure!(file.state()?==crate::ArchivePathState::Same&&!crate::wal_path::native_file_moved(&db)?,"selected archive changed before initialization");
            }
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let a: i64 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
            let count: i64 = tx.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )?;
            if selected_created {
                ensure!(a == 0 && count == 0, "created selected archive is not empty");
                #[cfg(unix)] {
                    let file=wal_file.as_ref().context("missing selected archive identity")?;
                    ensure!(file.state()?==crate::ArchivePathState::Same&&!crate::wal_path::native_file_moved(&tx)?,"selected archive changed before schema initialization");
                }
            }
            if a == 0 && count == 0 {
                tx.execute_batch(include_str!("schema.sql"))?;
                tx.pragma_update(None, "application_id", 0x43475253)?;
                tx.pragma_update(None, "user_version", 2)?
            } else {
                ensure!(a == 0x43475253, "not a code graph database");
            }
            let v: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
            if v == 2 {
                crate::source_text::migrate(&tx)?;
                tx.pragma_update(None, "user_version", 3)?;
            }
            if (2..=3).contains(&v) {
                tx.execute_batch("CREATE TABLE provenance (repo TEXT PRIMARY KEY REFERENCES repo(id) ON DELETE CASCADE, data TEXT NOT NULL); PRAGMA user_version=4;")?;
            }
            validate(&tx)?;
            #[cfg(unix)]
            if selected_created {
                let file = wal_file.as_ref().context("missing selected archive identity")?;
                ensure!(file.state()? == crate::ArchivePathState::Same && !crate::wal_path::native_file_moved(&tx)?, "selected archive identity changed during initialization");
            }
            crate::config_guard::prepare(&tx)?;
            crate::edge_semantics::prepare(&tx)?;
            #[cfg(unix)]
            if selected_created {
                let file = wal_file.as_ref().context("missing selected archive identity")?;
                ensure!(file.state()? == crate::ArchivePathState::Same && !crate::wal_path::native_file_moved(&tx)?, "selected archive identity changed before schema commit");
            }
            tx.commit()?;
            #[cfg(unix)]
            if selected_created {
                let file = wal_file.as_ref().context("missing selected archive identity")?;
                ensure!(file.state()? == crate::ArchivePathState::Same && !crate::wal_path::native_file_moved(&db)?, "selected archive identity changed before WAL setup");
            }
            db.pragma_update(None, "journal_mode", "WAL")?;
        }
        let mut store = Self { db, wal_file };
        if !ro && !selected_created {
            store.configure_writer_wal()?;
            store.db.set_db_config(
                rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
                false,
            )?;
        }
        if selected_created {
            store.verify_writer_identity()?;
            // NO_CKPT_ON_CLOSE remains enabled. A selected writer never runs
            // implicit WAL healing against a rebound pathname.
        }
        Ok(store)
    }
    /// Consuming diagnostic fixture hook; excluded from the shipped library and service.
    #[cfg(feature = "verification-probes")]
    #[doc(hidden)]
    pub fn into_verification_connection(self) -> Connection {
        self.db
    }

    /// Non-shipping fixture hook for checked operations on the subject connection.
    #[cfg(feature = "verification-probes")]
    #[doc(hidden)]
    pub fn verification_connection(&self) -> &Connection {
        &self.db
    }

    /// Effective settings on this connection, not SQLite compile-time defaults.
    pub fn connection_info(&self) -> Result<serde_json::Value> {
        let journal: String = self
            .db
            .pragma_query_value(None, "journal_mode", |r| r.get(0))?;
        let wait: u64 = self
            .db
            .pragma_query_value(None, "busy_timeout", |r| r.get(0))?;
        Ok(
            serde_json::json!({"backend":"rusqlite", "sqliteVersion":rusqlite::version(),
                              "journalMode":journal, "busyTimeoutMs":wait}),
        )
    }

    pub fn repos(&self) -> Result<Vec<String>> {
        let mut q = self.db.prepare("SELECT id FROM repo ORDER BY id")?;
        let v = q
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    pub fn revision(&self, repo: &str) -> Result<Option<String>> {
        Ok(crate::repository::read_state(&self.db, repo)?.map(|s| s.revision))
    }
    pub fn drop_repo(&mut self, repo: &str) -> Result<bool> {
        Ok(self.db.execute("DELETE FROM repo WHERE id=?", [repo])? != 0)
    }
    pub fn replace(&mut self, s: &Snapshot) -> Result<()> {
        self.write(s, None, &[], None, None, None, None)
    }
    pub fn replace_if_revision(&mut self, s: &Snapshot, previous: Option<&str>) -> Result<()> {
        self.write(s, Some(previous), &[], None, None, None, None)
    }
    pub fn replace_with_cache(
        &mut self,
        s: &Snapshot,
        previous: Option<&str>,
        raw: &[(String, GraphFile)],
    ) -> Result<()> {
        self.write(s, Some(previous), raw, None, None, None, None)
    }
    /// Optional versioned derivation proof, committed in the same transaction as the graph.
    pub fn replace_with_evidence(
        &mut self,
        s: &Snapshot,
        previous: Option<&str>,
        raw: &[(String, GraphFile)],
        evidence: &serde_json::Value,
        provenance: Option<&serde_json::Value>,
    ) -> Result<()> {
        self.write(s, Some(previous), raw, Some(evidence), provenance, None, None)
    }
    /// Full native publisher: include a small actual scan receipt in the same graph transaction.
    pub fn replace_with_scan_evidence(
        &mut self,
        s: &Snapshot,
        previous: Option<&str>,
        raw: &[(String, GraphFile)],
        evidence: &serde_json::Value,
        provenance: Option<&serde_json::Value>,
        scan: &crate::ScanAccounting,
    ) -> Result<()> {
        self.write(
            s,
            Some(previous),
            raw,
            Some(evidence),
            provenance,
            Some(scan),
            None,
        )
    }
    /// A full scan can certify revision-bound private ranking metadata.
    pub fn replace_with_ranked_scan_evidence(
        &mut self, s: &Snapshot, previous: Option<&str>, raw: &[(String, GraphFile)],
        evidence: &serde_json::Value, provenance: Option<&serde_json::Value>,
        scan: &crate::ScanAccounting, hints: Option<&crate::context_rank::ProjectRankHints>,
    ) -> Result<()> {
        self.write(s, Some(previous), raw, Some(evidence), provenance, Some(scan), hints)
    }
    pub fn has_derivation_evidence(&self, repo: &str, rev: &str) -> Result<bool> {
        if !has_evidence(&self.db)? {
            return Ok(false);
        }
        Ok(self.db.query_row("SELECT EXISTS(SELECT 1 FROM derivation_evidence b JOIN repo r ON r.id=b.repo WHERE r.id=?1 AND r.revision=?2)",params![repo,rev],|r|r.get(0))?)
    }
    /// Read only the requested published revision. Manual/older snapshots carry no proof.
    pub fn derivation_evidence(&self, repo: &str, rev: &str) -> Result<Option<serde_json::Value>> {
        if !has_evidence(&self.db)? {
            return Ok(None);
        }
        Ok(self.db.query_row("SELECT b.data FROM derivation_evidence b JOIN repo r ON r.id=b.repo WHERE r.id=?1 AND r.revision=?2", params![repo,rev],|r|decode(r.get(0)?)).optional()?)
    }
    fn write(
        &mut self,
        s: &Snapshot,
        expected: Option<Option<&str>>,
        raw: &[(String, GraphFile)],
        evidence: Option<&serde_json::Value>,
        provenance: Option<&serde_json::Value>,
        scan: Option<&crate::ScanAccounting>,
        hints: Option<&crate::context_rank::ProjectRankHints>,
    ) -> Result<()> {
        ensure!(
            !s.repo.trim().is_empty() && !s.revision.trim().is_empty(),
            "empty repo or revision"
        );
        ensure!(
            !s.revision.starts_with(crate::repository::UNINDEXED_PREFIX),
            "reserved unindexed revision"
        );
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        Self::write_snapshot(&tx, s, expected, raw, evidence, provenance, scan, false)?;
        if let Some(hints) = hints {
            crate::context_rank::publish_hints(&tx, &s.repo, &s.revision, hints)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The common publication body, used only inside an existing write transaction.
    /// A repair must refuse an unassignable FTS row at a newly allocated node SID.
    pub(crate) fn write_snapshot(
        tx: &Connection,
        s: &Snapshot,
        expected: Option<Option<&str>>,
        raw: &[(String, GraphFile)],
        evidence: Option<&serde_json::Value>,
        provenance: Option<&serde_json::Value>,
        scan: Option<&crate::ScanAccounting>,
        protect_unassigned_names: bool,
    ) -> Result<()> {
        let actual = crate::repository::read_state(tx, &s.repo)?.map(|s| s.revision);
        if let Some(expected) = expected {
            ensure!(
                actual.as_deref() == expected,
                "publication conflict: repository changed while indexing"
            );
        }
        crate::context_rank::valid_table(&tx)?;
        tx.execute("DELETE FROM repo WHERE id=?", [&s.repo])?;
        tx.execute(
            "INSERT INTO repo VALUES(?,?,unixepoch())",
            params![s.repo, s.revision],
        )?;
        crate::edge_semantics::mark_published(&tx, &s.repo, &s.revision)?;
        {
            let mut f = tx.prepare_cached("INSERT INTO file VALUES(?,?,?,?,?,?)")?;
            let mut n=tx.prepare_cached("INSERT INTO node(repo,id,path,name,qname,kind,language,start_line,end_line,scip,data) VALUES(?,?,?,?,?,?,?,?,?,?,?)")?;
            let mut ft = tx.prepare_cached(
                "INSERT INTO names(rowid,name,qname,path,segments) VALUES(?,?,?,?,?)",
            )?;
            for (i, file) in s.files.iter().enumerate() {
                ensure!(
                    !file.path.contains(['\0', '\\'])
                        && !file.path.split('/').any(|p| matches!(p, "" | "." | "..")),
                    "invalid relative path {:?}",
                    file.path
                );
                let facts = crate::edge_identity::FileFacts::from(file);
                f.execute(params![
                    s.repo,
                    file.path,
                    file.language,
                    serde_json::to_string(&facts)?,
                    file.source,
                    i
                ])?;
                if let Some(source) = &file.source {
                    crate::source_text::index(&tx, &s.repo, &file.path, source)?;
                }
                for node in &file.nodes {
                    ensure!(
                        node.file_path == file.path
                            && !node.id.is_empty()
                            && node.start_line > 0
                            && node.end_line >= node.start_line,
                        "invalid node {:?} in {}",
                        node.id,
                        file.path
                    );
                    n.execute(params![
                        s.repo,
                        node.id,
                        file.path,
                        node.name,
                        node.qualified_name,
                        node.kind,
                        node.language,
                        node.start_line,
                        node.end_line,
                        scip(node.scip_symbol.as_deref()),
                        serde_json::to_string(node)?
                    ])
                    .with_context(|| format!("persist node {} in {}", node.id, file.path))?;
                    let sid = tx.last_insert_rowid();
                    if protect_unassigned_names {
                        let occupied: bool = tx.query_row(
                            "SELECT EXISTS(SELECT 1 FROM names WHERE rowid=?)",
                            [sid], |r| r.get(0),
                        )?;
                        ensure!(!occupied, "unassignable name row prevents derived repair");
                    }
                    ft.execute(params![
                        sid,
                        node.name,
                        node.qualified_name,
                        file.path,
                        segments(&node.name)
                    ])?;
                }
            }
        }
        {
            let mut e = tx.prepare_cached("INSERT INTO edge VALUES(?,?,?,?,?,?,?)")?;
            let mut r = tx.prepare_cached("INSERT INTO ref VALUES(?,?,?,?,?,?)")?;
            for f in &s.files {
                let ordinary_origins: std::collections::BTreeSet<_> = f.nodes.iter()
                    .filter(|n| n.kind == "function" && crate::static_flow::js(&n.language) && n.file_path == f.path)
                    .map(|n| n.id.as_str()).collect();
                for edge in crate::edge_identity::unique(&f.edges) {
                    e.execute(params![
                        s.repo,
                        edge.source,
                        edge.target,
                        edge.kind,
                        edge.line,
                        edge.column,
                        edge.provenance
                    ])
                    .with_context(|| {
                        format!("{}: edge {} -> {}", f.path, edge.source, edge.target)
                    })?;
                    crate::edge_semantics::record(&tx, &s.repo, edge, ordinary_origins.contains(edge.source.as_str()))?;
                }
                for rf in &f.references {
                    r.execute(params![
                        s.repo,
                        rf.from_node_id,
                        rf.reference_kind,
                        rf.line,
                        rf.column,
                        scip(rf.scip_symbol.as_deref())
                    ])?;
                }
            }
        }
        {
            let mut cache = tx.prepare_cached("INSERT INTO raw_cache VALUES(?,?,?)")?;
            for (key, f) in raw {
                let mut facts = f.clone();
                facts.source = None;
                cache.execute(params![s.repo, key, serde_json::to_string(&facts)?])?;
            }
        }
        if let Some(data) = evidence {
            tx.execute_batch("CREATE TABLE IF NOT EXISTS derivation_evidence(repo TEXT PRIMARY KEY NOT NULL REFERENCES repo(id) ON DELETE CASCADE,data TEXT NOT NULL)")?;
            tx.execute(
                "INSERT INTO derivation_evidence VALUES(?,?)",
                params![s.repo, serde_json::to_string(data)?],
            )?;
        }
        if let Some(p) = provenance {
            tx.execute(
                "INSERT INTO provenance(repo,data) VALUES(?,?)",
                params![s.repo, serde_json::to_string(p)?],
            )?;
        }
        if let Some(scan) = scan {
            crate::repository::record_scan(&tx, s, scan)?;
        }
        Ok(())
    }
    /// Attach local origin information only if it still describes this published revision.
    /// On concurrent replacement the caller must retry; unknown provenance is never inherited.
    pub fn set_provenance(
        &mut self,
        repo: &str,
        rev: &str,
        data: &serde_json::Value,
    ) -> Result<()> {
        ensure!(
            !rev.starts_with(crate::repository::UNINDEXED_PREFIX),
            "unindexed scope has no source provenance"
        );
        let n=self.db.execute("INSERT INTO provenance(repo,data) SELECT id,?3 FROM repo WHERE id=?1 AND revision=?2 ON CONFLICT(repo) DO UPDATE SET data=excluded.data",params![repo,rev,serde_json::to_string(data)?])?;
        ensure!(n == 1, "publication conflict while recording provenance");
        Ok(())
    }
    pub fn raw_cache(&self, repo: &str) -> Result<Vec<(String, GraphFile)>> {
        let mut st = self
            .db
            .prepare("SELECT key,data FROM raw_cache WHERE repo=? ORDER BY key")?;
        let v = st
            .query_map([repo], |r| Ok((r.get(0)?, decode(r.get(1)?)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    }
    pub fn snapshot(&self, repo: &str) -> Result<Option<Snapshot>> {
        let tx = self.db.unchecked_transaction()?;
        let Some(revision) = self.revision(repo)? else {
            return Ok(None);
        };
        let mut st = tx.prepare("SELECT data,source FROM file WHERE repo=? ORDER BY ord")?;
        let files = st
            .query_map([repo], |r| {
                let mut f: GraphFile = decode(r.get(0)?)?;
                f.source = r.get(1)?;
                Ok(f)
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(Snapshot {
            repo: repo.into(),
            revision,
            files,
        }))
    }
}

#[cfg(test)]
#[path = "../tests/support/sqlite_full.rs"]
mod sqlite_full;

#[cfg(test)]
mod connection_diagnostics_tests {
    use super::*;
    #[test]
    fn settings_belong_to_this_handle_not_to_driver_defaults_or_an_external_reader() {
        let store = Store::memory().unwrap();
        store.db.busy_timeout(Duration::from_millis(37)).unwrap();
        let info = store.connection_info().unwrap();
        assert_eq!(info["backend"], "rusqlite");
        assert_eq!(info["journalMode"], "memory");
        assert_eq!(info["busyTimeoutMs"], 37);
        store.db.busy_timeout(Duration::ZERO).unwrap();
        assert_eq!(store.connection_info().unwrap()["busyTimeoutMs"], 0);
    }
}
