//! SQLite manages the WAL file. Maintenance never edits, removes or reopens that file.
use crate::Store;
use anyhow::{ensure, Result};
use rusqlite::{Error, ErrorCode, MAIN_DB};
use serde::Serialize;
use std::time::Duration;

pub const DEFAULT_WAL_HEAL_BYTES: u64 = 64 * 1024 * 1024;

/// True only for SQLite's typed busy/locked result, including one wrapped by anyhow.
pub fn is_storage_contention(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<Error>())
        .any(|e| {
            matches!(
                e.sqlite_error_code(),
                Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
            )
        })
}

/// Positive MiB, rounded down to whole bytes; out-of-range or sub-byte settings use the default.
pub fn wal_heal_bytes(value: Option<&str>) -> u64 {
    let n = value
        .and_then(|s| s.trim().parse::<f64>().ok())
        .unwrap_or_default()
        * 1_048_576.;
    if (1.0..i64::MAX as f64).contains(&n) {
        n as u64
    } else {
        DEFAULT_WAL_HEAL_BYTES
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckpointMode {
    Passive,
    Truncate,
}
#[derive(Debug, Serialize, Clone, Copy)]
pub struct Checkpoint {
    pub busy: i64,
    pub log: i64,
    pub checkpointed: i64,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WalRecovery {
    pub before_bytes: u64,
    pub after_bytes: u64,
    /// True only if our truncate completed and the observed WAL size decreased.
    pub healed: bool,
}
impl Store {
    fn ensure_wal_writer(&self) -> Result<()> {
        ensure!(
            !self.db.is_readonly(MAIN_DB)?,
            "WAL maintenance needs a writable archive"
        );
        ensure!(self.db.is_autocommit(), "checkpoint inside a transaction");
        if let Some(file) = &self.wal_file {
            #[cfg(unix)]
            let identity = file.check().and_then(|_| self.verify_writer_identity());
            #[cfg(not(unix))]
            let identity = file.check();
            if let Err(e) = identity {
                // A failed maintenance call can be followed by drop on a moved handle.
                // Do not initiate a last-close checkpoint in an ambiguous location.
                self.db.set_db_config(
                    rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
                    true,
                )?;
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn wal_size_bytes(&self) -> Result<u64> {
        if let Some(file) = &self.wal_file {
            #[cfg(unix)]
            {
                self.verify_writer_identity()?;
                let size = file.size()?;
                self.verify_writer_identity()?;
                return Ok(size);
            }
            #[cfg(not(unix))]
            {
                let _ = file;
                anyhow::bail!("identity-bound WAL size requires a Unix file identity");
            }
        }
        ensure!(
            self.db.path() == Some(""),
            "WAL size observation requires an identity-bound writable archive"
        );
        Ok(0)
    }
    pub fn wal_autocheckpoint(&self) -> Result<u32> {
        Ok(self
            .db
            .pragma_query_value(None, "wal_autocheckpoint", |r| r.get(0))?)
    }
    /// Connection-local only. Codeweave never disables the default automatically during a publication.
    pub fn set_wal_autocheckpoint(&mut self, pages: u32) -> Result<()> {
        self.ensure_wal_writer()?;
        ensure!(pages <= i32::MAX as u32, "invalid SQLite page count");
        self.db.pragma_update(None, "wal_autocheckpoint", pages)?;
        Ok(())
    }
    /// Use the original validated handle; in particular, never open a *different*
    /// archive if the path is replaced while a reader or embedder keeps it open.
    /// No waiting for busy locks. I/O to backfill committed pages is synchronous.
    pub fn checkpoint_wal(&mut self, mode: CheckpointMode) -> Result<Checkpoint> {
        self.ensure_wal_writer()?;
        let wait: u64 = self
            .db
            .pragma_query_value(None, "busy_timeout", |r| r.get(0))?;
        self.db.busy_timeout(Duration::ZERO)?;
        let sql = match mode {
            CheckpointMode::Passive => "PRAGMA main.wal_checkpoint(PASSIVE)",
            CheckpointMode::Truncate => "PRAGMA main.wal_checkpoint(TRUNCATE)",
        };
        let row = self.db.query_row(sql, [], |r| {
            Ok(Checkpoint {
                busy: r.get(0)?,
                log: r.get(1)?,
                checkpointed: r.get(2)?,
            })
        });
        self.db.busy_timeout(Duration::from_millis(wait))?;
        Ok(row?)
    }
    /// A pinned reader or active writer may prevent completion. No retry loop or
    /// lock waiting: the next writable open can resume when the reader moves on.
    pub fn heal_oversized_wal(&mut self, threshold: u64) -> Result<WalRecovery> {
        self.ensure_wal_writer()?;
        let before = self.wal_size_bytes()?;
        if before <= threshold {
            return Ok(WalRecovery {
                before_bytes: before,
                after_bytes: before,
                healed: false,
            });
        }
        let attempt = (|| -> Result<bool> {
            let c = self.checkpoint_wal(CheckpointMode::Passive)?;
            if c.busy != 0 || c.log < 0 || c.checkpointed != c.log {
                return Ok(false);
            }
            Ok(self.checkpoint_wal(CheckpointMode::Truncate)?.busy == 0)
        })();
        let complete = match attempt {
            Err(e)
                if e.downcast_ref::<Error>().is_some_and(|s| {
                    matches!(
                        s.sqlite_error_code(),
                        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
                    )
                }) =>
            {
                false
            }
            other => other?,
        };
        let after = self.wal_size_bytes()?;
        Ok(WalRecovery {
            before_bytes: before,
            after_bytes: after,
            healed: complete && after < before,
        })
    }
    pub(crate) fn configure_writer_wal(&mut self) -> Result<()> {
        let threshold = wal_heal_bytes(std::env::var("SPANNERCG_WAL_HEAL_MB").ok().as_deref());
        self.db
            .pragma_update(None, "journal_size_limit", threshold as i64)?;
        #[cfg(unix)]
        self.heal_oversized_wal(threshold)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn threshold_is_finite_positive_and_representable_in_sqlite() {
        for setting in [
            None,
            Some(""),
            Some("NaN"),
            Some("inf"),
            Some("-1"),
            Some("0"),
            Some("1e100"),
            Some("0.00000000001"),
        ] {
            assert_eq!(wal_heal_bytes(setting), DEFAULT_WAL_HEAL_BYTES);
        }
        assert_eq!(wal_heal_bytes(Some("0.25")), 262_144);
    }
}
