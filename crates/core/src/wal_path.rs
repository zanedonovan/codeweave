//! SQLite owns journal traffic; file metadata is used only to decide whether to attempt a checkpoint.
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) struct WalFile {
    main: PathBuf,
    #[cfg(unix)]
    original: (u64, u64),
}
fn regular(p: &Path) -> Result<Option<Metadata>> {
    match fs::symlink_metadata(p) {
        Ok(m) => {
            ensure!(
                m.is_file(),
                "archive and sidecars must be regular files, not symlinks"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(
                    m.nlink() == 1,
                    "archive and sidecars must not be hard-linked"
                );
            }
            Ok(Some(m))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn sibling(p: &Path, suffix: &str) -> PathBuf {
    let mut name = p.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}
#[cfg(unix)]
fn identity(m: &Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (m.dev(), m.ino())
}
impl WalFile {
    pub(crate) fn open(path: &Path) -> Result<(Connection, Self)> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?;
        let main = parent.join(path.file_name().context("missing archive filename")?);
        let before = regular(&main)?;
        for suffix in ["-wal", "-shm", "-journal"] {
            regular(&sibling(&main, suffix))?;
        }
        let db = Connection::open_with_flags(
            &main,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        let after = regular(&main)?.context("archive disappeared during open")?;
        #[cfg(unix)]
        if let Some(b) = before {
            ensure!(
                identity(&b) == identity(&after),
                "archive was replaced during open"
            );
        }
        #[cfg(not(unix))]
        let _ = (&before, &after);
        Ok((
            db,
            Self {
                main,
                #[cfg(unix)]
                original: identity(&after),
            },
        ))
    }
    pub(crate) fn check(&self) -> Result<()> {
        let m = regular(&self.main)?.context("archive no longer present at its path")?;
        #[cfg(unix)]
        ensure!(
            identity(&m) == self.original,
            "archive was replaced; refusing WAL maintenance"
        );
        #[cfg(not(unix))]
        let _ = m;
        regular(&sibling(&self.main, "-wal"))?;
        regular(&sibling(&self.main, "-shm"))?;
        Ok(())
    }
    pub(crate) fn size(&self) -> Result<u64> {
        self.check()?;
        Ok(regular(&sibling(&self.main, "-wal"))?
            .map(|m| m.len())
            .unwrap_or(0))
    }
}
