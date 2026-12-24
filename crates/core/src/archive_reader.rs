//! An explicitly refreshable local reader is not a self-rebinding server authorization.
use crate::{wal_path::WalFile, Store};
use anyhow::{ensure, Context, Result};
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArchivePathState {
    Same,
    Missing,
    Replaced,
}

/// Holds one read-only SQLite connection. Never switches files unless the local owner asks.
pub struct ReadOnlyArchive {
    store: Store,
    pub(crate) file: WalFile,
    pub(crate) instance: std::sync::Arc<()>,
}
impl ReadOnlyArchive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let (db, file) = WalFile::reader(path.as_ref())?;
        let this = Self {
            store: Store::init(db, true, None)?,
            file,
            instance: std::sync::Arc::new(()),
        };
        this.verify_current()?;
        Ok(this)
    }
    pub fn store(&self) -> &Store {
        &self.store
    }
    #[cfg(unix)]
    pub fn path_state(&self) -> Result<ArchivePathState> {
        let state = self.file.state()?;
        if state == ArchivePathState::Same && crate::wal_path::native_file_moved(&self.store.db)? {
            return Ok(ArchivePathState::Replaced);
        }
        Ok(state)
    }
    #[cfg(not(unix))]
    pub fn path_state(&self) -> Result<ArchivePathState> {
        anyhow::bail!("identity-bound archives require a Unix file identity")
    }
    pub fn verify_current(&self) -> Result<()> {
        ensure!(
            self.path_state()? == ArchivePathState::Same,
            "archive identity changed"
        );
        Ok(())
    }
    pub fn reopen_if_replaced(&mut self) -> Result<bool> {
        if self.path_state()? != ArchivePathState::Replaced {
            return Ok(false);
        }
        let next = Self::open(&self.file.main)?;
        // A restore can race another restore. Only switch to a currently visible validated file.
        next.verify_current()?;
        #[cfg(unix)]
        if self.file.same(&next.file) {
            return Ok(false);
        }
        *self = next;
        Ok(true)
    }
    #[cfg(unix)]
    pub fn same_archive(&self, another: &Self) -> bool {
        self.file.same(&another.file)
    }
    #[cfg(not(unix))]
    pub fn same_archive(&self, _: &Self) -> bool {
        false
    }
}
impl Store {
    /// Checks both the discovered name and SQLite's held inode; never follows it after a restore.
    #[cfg(unix)]
    pub fn verify_writer_identity(&self) -> Result<()> {
        let f = self
            .wal_file
            .as_ref()
            .context("writer requires an identity-bound filesystem archive")?;
        ensure!(
            f.state()? == ArchivePathState::Same && !crate::wal_path::native_file_moved(&self.db)?,
            "archive identity changed; restart after verifying the replacement"
        );
        Ok(())
    }
    #[cfg(not(unix))]
    pub fn verify_writer_identity(&self) -> Result<()> {
        anyhow::bail!("identity-bound archives require a Unix file identity")
    }
    /// Keep a supervised writer on this held archive even on shutdown. Do not let
    /// SQLite perform last-close maintenance against sidecar names after a restore.
    pub fn supervise_writer(&mut self) -> Result<()> {
        self.verify_writer_identity()?;
        self.db.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
        Ok(())
    }
    /// Opens a fresh *reader* only under the authority of this currently held writer.
    pub fn pinned_reader(&self) -> Result<ReadOnlyArchive> {
        self.verify_writer_identity()?;
        let f = self
            .wal_file
            .as_ref()
            .context("writer has no archive identity")?;
        let reader = ReadOnlyArchive::open(&f.main)?;
        #[cfg(unix)]
        ensure!(
            f.same(&reader.file),
            "archive changed while preparing reader"
        );
        self.verify_writer_identity()?;
        Ok(reader)
    }
}
