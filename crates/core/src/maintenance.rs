//! Explicit maintenance of a held, known-format local writer. Never invoked by
//! readers or HTTP/MCP. No checkpoint is attempted inside an index transaction.
use crate::{Store, WalRecovery};
use anyhow::{ensure, Context, Result};
const MIB: u64 = 1024 * 1024;
/// Connection-local postcommit policy; distinct from writable-open heal size.
/// Limit an explicit override to the same finite range of bytes as automatic
/// scaling (a small explicit value is useful on a constrained filesystem).
pub fn wal_soft_mib(value: Option<&str>, database_bytes: u64) -> u64 {
    let n = value.and_then(|s| s.trim().parse::<f64>().ok());
    if let Some(n) = n.filter(|n| (1.0..=2048.0).contains(n)) {
        return n.floor() as u64;
    }
    (database_bytes / 4 / MIB).clamp(256, 2048)
}

struct Deferred<'a> {
    store: &'a mut Store,
    previous: u32,
    armed: bool,
}
impl Deferred<'_> {
    fn restore(&mut self) -> Result<()> {
        // Restoration changes a connection-local SQLite setting only, including
        // after publication/path failure; do not resolve a new archive name.
        self.store
            .db
            .pragma_update(None, "wal_autocheckpoint", self.previous)?;
        self.armed = false;
        Ok(())
    }
}
impl Drop for Deferred<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.restore();
        }
    }
}
impl Store {
    /// Scoped opt-in around one ordinary writer operation. Preserve the previous
    /// autocheckpoint interval even on a returned error or unwind; an engine
    /// refusal during restoration is reported separately from the operation.
    pub fn with_wal_deferred<T>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let previous = self.wal_autocheckpoint()?;
        ensure!(previous > 0, "writer autocheckpoint already deferred");
        self.set_wal_autocheckpoint(0)?;
        let mut guard = Deferred {
            store: self,
            previous,
            armed: true,
        };
        let result = operation(guard.store);
        guard.restore().context(
            "restore writer autocheckpoint after operation; publication may already be committed",
        )?;
        result
    }
    /// Logical main database bytes; not an observation of remaining disk space.
    pub fn wal_soft_bytes(&self, override_mib: Option<&str>) -> Result<u64> {
        let pages: u64 = self
            .db
            .pragma_query_value(None, "page_count", |r| r.get(0))?;
        let size: u64 = self
            .db
            .pragma_query_value(None, "page_size", |r| r.get(0))?;
        Ok(wal_soft_mib(override_mib, pages.saturating_mul(size)) * MIB)
    }
    /// One actual postcommit attempt, no persistent asynchronous promise/worker.
    /// For an idle database recovered WAL is truncated; busy readers may prevent
    /// it. `limit` is a trigger (zero forces an attempt), not a disk usage quota.
    pub fn maintain_wal(&mut self, limit: u64) -> Result<WalRecovery> {
        self.heal_oversized_wal(limit)
    }
    /// Open an existing writer for an explicit repair. No CREATE, migration,
    /// automatic WAL maintenance or last-close checkpoint. Caller owns the lease.
    pub fn open_for_index_repair(path: impl AsRef<std::path::Path>) -> Result<Self> {
        Self::open_existing_writer(path)
    }
    /// Existing current-schema archive for explicit owner-authorized maintenance.
    pub fn open_existing_writer(path: impl AsRef<std::path::Path>) -> Result<Self> {
        #[cfg(not(unix))]
        {
            let _ = path;
            anyhow::bail!("identity-bound existing writer requires Unix");
        }
        #[cfg(unix)]
        {
            let (db, file) = crate::wal_path::WalFile::existing_writer(path.as_ref())?;
            db.busy_timeout(std::time::Duration::from_secs(5))?;
            crate::store::validate(&db)?;
            crate::search::register_functions(&db)?;
            db.pragma_update(None, "foreign_keys", true)?;
            let s = Self {
                db,
                wal_file: Some(file),
            };
            s.verify_writer_identity()?;
            Ok(s)
        }
    }
    /// Explicit recovery of missing *canonical* indexes in the current schema.
    /// Never change tables or drop an existing object. Validation and repair are
    /// one write transaction on the already selected authorized archive.
    #[cfg(unix)]
    pub fn repair_builtin_indexes(&mut self) -> Result<Vec<String>> {
        self.db.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
        self.verify_writer_identity()?;
        let file = self
            .wal_file
            .as_ref()
            .context("missing archive identity")?
            .clone();
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::store::validate(&tx)?;
        let defs: Vec<_> = include_str!("schema.sql")
            .split(';')
            .map(str::trim)
            .collect();
        for table in ["node", "edge", "ref"] {
            let prefix = format!("CREATE TABLE {table}(");
            let expected = defs
                .iter()
                .find(|s| s.starts_with(&prefix))
                .context("missing built-in table definition")?;
            let sql: Option<String> = tx.query_row(
                "SELECT sql FROM sqlite_schema WHERE name=? AND type='table'",
                [table],
                |r| r.get(0),
            )?;
            ensure!(
                sql.as_deref() == Some(*expected),
                "incompatible structural table; refusing index repair"
            );
        }
        let mut absent = Vec::new();
        for def in defs.iter().filter(|s| s.starts_with("CREATE INDEX ")) {
            let name = def
                .split_whitespace()
                .nth(2)
                .context("invalid built-in index definition")?;
            use rusqlite::OptionalExtension;
            let existing: Option<(String, Option<String>)> = tx
                .query_row(
                    "SELECT type,sql FROM sqlite_schema WHERE name=?",
                    [name],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((kind, sql)) = existing {
                ensure!(
                    kind == "index" && sql.as_deref() == Some(*def),
                    "incompatible named index; refusing repair"
                );
            } else {
                absent.push((name, *def))
            }
        }
        let check = || -> Result<()> {
            ensure!(
                file.state()? == crate::ArchivePathState::Same
                    && !crate::wal_path::native_file_moved(&tx)?,
                "archive identity changed during index repair"
            );
            Ok(())
        };
        check()?;
        let mut repaired = Vec::new();
        for (name, def) in absent {
            tx.execute_batch(def)?;
            repaired.push(name.to_owned());
        }
        check()?;
        tx.commit()?;
        Ok(repaired)
    }
    #[cfg(not(unix))]
    pub fn repair_builtin_indexes(&mut self) -> Result<Vec<String>> {
        anyhow::bail!("identity-bound index repair requires Unix")
    }
}
