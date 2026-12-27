//! An initialized scope is neither an unknown repo nor a published zero-file scan.
use crate::{ReadView, Store};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub(crate) const UNINDEXED_PREFIX: &str = "cg-unindexed:v1:";
#[derive(Clone, Debug)]
pub(crate) struct RepoState {
    pub revision: String,
    pub indexed_at: Option<i64>,
}

pub(crate) fn read_state(db: &Connection, repo: &str) -> Result<Option<RepoState>> {
    let Some((revision, ts)) = db
        .query_row(
            "SELECT revision,indexed_at FROM repo WHERE id=?",
            [repo],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()?
    else {
        return Ok(None);
    };
    Ok(Some(state_from_row(db, repo, revision, ts)?))
}
pub(crate) fn state_from_row(
    db: &Connection,
    repo: &str,
    revision: String,
    ts: i64,
) -> Result<RepoState> {
    let indexed_at = if revision.starts_with(UNINDEXED_PREFIX) {
        let key = &revision[UNINDEXED_PREFIX.len()..];
        ensure!(
            ts == 0
                && key.len() == 32
                && key
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')),
            "invalid unindexed repository marker"
        );
        let facts:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM file WHERE repo=?1) OR EXISTS(SELECT 1 FROM node WHERE repo=?1) OR EXISTS(SELECT 1 FROM edge WHERE repo=?1) OR EXISTS(SELECT 1 FROM ref WHERE repo=?1) OR EXISTS(SELECT 1 FROM raw_cache WHERE repo=?1) OR EXISTS(SELECT 1 FROM provenance WHERE repo=?1) OR EXISTS(SELECT 1 FROM text_map WHERE repo=?1)",[repo],|r|r.get(0))?;
        ensure!(!facts, "unindexed repository contains published facts");
        for name in [
            "derivation_evidence",
            "virtual_site",
            "contract_site",
            "redux_dispatch_site",
            "direct_call_site",
            "event_bus_site",
            "qualified_call_publication",
        ] {
            if has_table(db, name)? {
                // All identifiers are fixed names above, never data supplied by a caller.
                let proof: bool = db.query_row(
                    &format!("SELECT EXISTS(SELECT 1 FROM {name} WHERE repo=?)"),
                    [repo],
                    |r| r.get(0),
                )?;
                ensure!(!proof, "unindexed repository contains publication evidence");
            }
        }
        if crate::context_rank::valid_table(db)? {
            let proof: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM project_rank_hint WHERE repo=?)", [repo], |r| r.get(0))?;
            ensure!(!proof, "unindexed repository contains rank evidence");
        }
        if scan_table(db)? {
            let proof: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM publication_scan WHERE repo=?)",
                [repo],
                |r| r.get(0),
            )?;
            ensure!(!proof, "unindexed repository contains scan receipt");
        }
        None
    } else {
        Some(ts)
    };
    Ok(RepoState {
        revision,
        indexed_at,
    })
}
/// One bounded, durable receipt from an actual full policy scan, not a live checkout query.
#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScanAccounting {
    version: u8,
    pub considered_by_policy: u64,
    pub indexed: u64,
    pub skipped_unsupported: u64,
    pub skipped_oversized: u64,
    pub skipped_binary: u64,
    pub diagnostic_files: u64,
    /// Rejected parse trees omitted from the held published file roster.
    #[serde(default, skip_serializing_if = "zero")]
    pub parse_failures: u64,
}
fn zero(value: &u64) -> bool { *value == 0 }
impl ScanAccounting {
    pub fn from_counts(
        indexed: u64,
        skipped_unsupported: u64,
        skipped_oversized: u64,
        skipped_binary: u64,
        diagnostic_files: u64,
    ) -> Result<Self> {
        Self::from_counts_with_parse_failures(indexed, skipped_unsupported, skipped_oversized, skipped_binary, diagnostic_files, 0)
    }
    pub fn from_counts_with_parse_failures(
        indexed: u64,
        skipped_unsupported: u64,
        skipped_oversized: u64,
        skipped_binary: u64,
        diagnostic_files: u64,
        parse_failures: u64,
    ) -> Result<Self> {
        let considered_by_policy = indexed
            .checked_add(skipped_unsupported)
            .and_then(|n| n.checked_add(skipped_oversized))
            .and_then(|n| n.checked_add(skipped_binary))
            .and_then(|n| n.checked_add(parse_failures))
            .context("scan accounting overflow")?;
        ensure!(diagnostic_files <= indexed, "invalid diagnostic count");
        Ok(Self {
            version: if parse_failures == 0 { 1 } else { 2 },
            considered_by_policy,
            indexed,
            skipped_unsupported,
            skipped_oversized,
            skipped_binary,
            diagnostic_files,
            parse_failures,
        })
    }
    pub fn valid_for(&self, files: u64) -> bool {
        Self::from_counts_with_parse_failures(
            self.indexed,
            self.skipped_unsupported,
            self.skipped_oversized,
            self.skipped_binary,
            self.diagnostic_files,
            self.parse_failures,
        )
        .is_ok_and(|s| s == *self && files == self.indexed)
    }
    pub fn complete(&self) -> bool {
        self.skipped_oversized == 0 && self.skipped_binary == 0 && self.diagnostic_files == 0 && self.parse_failures == 0
    }
}
impl ReadView<'_> {
    pub fn unindexed(&self, repo: &str) -> Result<bool> {
        Ok(read_state(&self.transaction, repo)?
            .context("unknown repository")?
            .indexed_at
            .is_none())
    }
    pub fn published_scan(&self, repo: &str) -> Result<Option<ScanAccounting>> {
        scan(&self.transaction, repo)
    }
}
pub(crate) fn has_table(db: &Connection, name: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name=? AND type='table')",
        [name],
        |r| r.get(0),
    )?)
}
pub(crate) const SCAN_SCHEMA:&str="CREATE TABLE publication_scan(repo TEXT PRIMARY KEY NOT NULL REFERENCES repo(id) ON DELETE CASCADE,revision TEXT NOT NULL,data TEXT NOT NULL)";
fn scan_table(db: &Connection) -> Result<bool> {
    let obj: Option<(String, Option<String>)> = db
        .query_row(
            "SELECT type,sql FROM sqlite_schema WHERE name='publication_scan'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((kind, sql)) = obj else {
        return Ok(false);
    };
    ensure!(
        kind == "table" && sql.as_deref() == Some(SCAN_SCHEMA),
        "incompatible publication scan schema"
    );
    Ok(true)
}
pub(crate) fn scan(db: &Connection, repo: &str) -> Result<Option<ScanAccounting>> {
    let state = read_state(db, repo)?.context("unknown repository")?;
    if state.indexed_at.is_none() || !scan_table(db)? {
        return Ok(None);
    }
    let rec:Option<(String,Option<String>)>=db.query_row("SELECT revision,CASE WHEN octet_length(data)<=4096 THEN data END FROM publication_scan WHERE repo=?",[repo],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
    let Some((revision, raw)) = rec else {
        return Ok(None);
    };
    ensure!(
        revision == state.revision,
        "publication scan revision mismatch"
    );
    let rec: ScanAccounting =
        serde_json::from_str(&raw.context("publication scan exceeds budget")?)
            .context("invalid publication scan accounting")?;
    let count: u64 = db.query_row("SELECT count(*) FROM file WHERE repo=?", [repo], |r| {
        r.get(0)
    })?;
    ensure!(
        rec.valid_for(count),
        "inconsistent publication scan accounting"
    );
    Ok(Some(rec))
}
pub(crate) fn record_scan(
    db: &Connection,
    s: &crate::Snapshot,
    scan: &ScanAccounting,
) -> Result<()> {
    ensure!(
        scan.valid_for(s.files.len() as u64)
            && scan.diagnostic_files
                == s.files.iter().filter(|f| !f.diagnostics.is_empty()).count() as u64,
        "scan receipt disagrees with snapshot"
    );
    if !scan_table(db)? {
        db.execute_batch(SCAN_SCHEMA)?;
    }
    db.execute(
        "INSERT INTO publication_scan VALUES(?,?,?)",
        params![s.repo, s.revision, serde_json::to_string(scan)?],
    )?;
    Ok(())
}
fn valid_id(id: &str) -> Result<()> {
    ensure!(
        !id.trim().is_empty() && id.len() <= 256 && !id.chars().any(char::is_control),
        "invalid repo ID"
    );
    Ok(())
}
impl Store {
    /// Explicit local initialization, not an indexed empty checkout.
    pub fn create_repository(&mut self, repo: &str) -> Result<String> {
        self.reset_scope(repo, None)
    }
    /// Explicit local clear guarded by the caller's exact previously read revision.
    pub fn clear_repository(&mut self, repo: &str, previous: &str) -> Result<String> {
        self.reset_scope(repo, Some(previous))
    }
    fn reset_scope(&mut self, repo: &str, previous: Option<&str>) -> Result<String> {
        valid_id(repo)?;
        ensure!(
            !self.db.is_readonly(rusqlite::MAIN_DB)?,
            "repository lifecycle requires a writer"
        );
        #[cfg(unix)]
        let file = self.wal_file.clone();
        #[cfg(unix)]
        if file.is_some() {
            self.verify_writer_identity()?;
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current = read_state(&tx, repo)?;
        match previous {
            None => ensure!(current.is_none(), "repository already initialized"),
            Some(expected) => {
                ensure!(
                    current.as_ref().is_some_and(|s| s.revision == expected),
                    "publication conflict: repository changed or is absent"
                );
                ensure!(
                    tx.execute(
                        "DELETE FROM repo WHERE id=? AND revision=?",
                        params![repo, expected]
                    )? == 1,
                    "publication conflict while clearing"
                );
            }
        }
        let revision:String=tx.query_row("INSERT INTO repo(id,revision,indexed_at) VALUES(?1,?2||lower(hex(randomblob(16))),0) RETURNING revision",params![repo,UNINDEXED_PREFIX],|r|r.get(0))?;
        ensure!(
            previous != Some(revision.as_str()),
            "unindexed revision collision"
        );
        ensure!(
            read_state(&tx, repo)?
                .is_some_and(|s| s.revision == revision && s.indexed_at.is_none()),
            "invalid initialized scope"
        );
        #[cfg(unix)]
        if let Some(file) = file {
            ensure!(
                file.state()? == crate::ArchivePathState::Same
                    && !crate::wal_path::native_file_moved(&tx)?,
                "archive identity changed during repository lifecycle"
            );
        }
        tx.commit()?;
        Ok(revision)
    }
}
