//! Every reader used by a bearer-authenticated service is opened before serving.
//! The pool never obtains another database by resolving its configured path.
use crate::rpc::SLOTS;
use anyhow::{bail, ensure, Context, Result};
use cg_core::{ReadOnlyArchive, Store};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, TryLockError,
};

pub(crate) struct Ownership {
    refused: AtomicBool,
    lease: Option<(PathBuf, File)>,
}
impl Ownership {
    pub(crate) fn new(lease: Option<(PathBuf, File)>) -> Arc<Self> {
        Arc::new(Self {
            refused: AtomicBool::new(false),
            lease,
        })
    }
    pub(crate) fn verify(&self, f: impl FnOnce() -> Result<()>) -> Result<()> {
        ensure!(
            !self.refused.load(Ordering::Acquire),
            "archive ownership changed; restart required"
        );
        let check = || {
            if let Some((path, file)) = &self.lease {
                check_lease(path, file)?;
            }
            f()?;
            ensure!(
                !self.refused.load(Ordering::Acquire),
                "archive ownership changed; restart required"
            );
            Ok(())
        };
        let r: Result<()> = check();
        if r.is_err() {
            self.refused.store(true, Ordering::Release)
        }
        r
    }
}
#[cfg(unix)]
pub(crate) fn check_lease(path: &Path, file: &File) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let open = file.metadata()?;
    let visible = path.symlink_metadata()?;
    ensure!(
        open.is_file()
            && visible.is_file()
            && open.nlink() == 1
            && visible.nlink() == 1
            && open.ino() == visible.ino()
            && open.dev() == visible.dev(),
        "writer lease identity changed; restart required"
    );
    Ok(())
}
#[cfg(not(unix))]
pub(crate) fn check_lease(path: &Path, file: &File) -> Result<()> {
    // Preserve one-shot writers on platforms without a checked file identity.
    // Supervised archive binding is independently refused by verify_writer_identity.
    ensure!(
        path.symlink_metadata()?.is_file() && file.metadata()?.is_file(),
        "writer lease is not a regular file"
    );
    Ok(())
}
pub(crate) struct Pool {
    readers: Vec<Mutex<ReadOnlyArchive>>,
    ownership: Arc<Ownership>,
}
impl Pool {
    pub(crate) fn open(path: &Path) -> Result<Arc<Self>> {
        let first = ReadOnlyArchive::open(path)?;
        Self::new(first, Ownership::new(None), || ReadOnlyArchive::open(path))
    }
    pub(crate) fn for_writer(writer: &Store, ownership: Arc<Ownership>) -> Result<Arc<Self>> {
        let first = writer.pinned_reader()?;
        Self::new(first, ownership, || writer.pinned_reader())
    }
    fn new(
        first: ReadOnlyArchive,
        ownership: Arc<Ownership>,
        mut extra: impl FnMut() -> Result<ReadOnlyArchive>,
    ) -> Result<Arc<Self>> {
        let mut readers = Vec::with_capacity(SLOTS);
        for _ in 1..SLOTS {
            let next = extra()?;
            ensure!(
                first.same_archive(&next),
                "archive replaced while opening reader pool"
            );
            readers.push(Mutex::new(next));
        }
        ownership.verify(|| first.verify_current())?;
        readers.push(Mutex::new(first));
        Ok(Arc::new(Self { readers, ownership }))
    }
    pub(crate) fn run<T>(&self, f: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        for lock in &self.readers {
            let r = match lock.try_lock() {
                Ok(r) => r,
                Err(TryLockError::WouldBlock) => continue,
                Err(_) => bail!("reader unavailable"),
            };
            self.ownership.verify(|| r.verify_current())?;
            let result = f(r.store());
            self.ownership.verify(|| r.verify_current())?;
            return result;
        }
        bail!("all archive readers are busy; retry")
    }
}
pub(super) fn published(path: &Path) -> Result<Store> {
    Store::open_read_only(path).context(
        "cannot open the configured graph for reading; select an existing published SQLite archive with --db",
    )
}

#[derive(Clone, Default)]
pub(crate) struct ReadAccess(pub(crate) Option<Arc<Pool>>);
impl ReadAccess {
    pub(crate) fn run<T>(&self, path: &Path, f: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        if let Some(pool) = &self.0 {
            return pool.run(f);
        }
        let s = published(path)?;
        f(&s)
    }
}
