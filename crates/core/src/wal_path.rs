//! SQLite owns journal traffic; file metadata is used only to decide whether to attempt a checkpoint.
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub(crate) struct WalFile {
    pub(crate) main: PathBuf,
    #[cfg(unix)]
    parent: (u64, u64),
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
        Self::open_as(path, false, true)
    }
    pub(crate) fn reader(path: &Path) -> Result<(Connection, Self)> {
        Self::open_as(path, true, false)
    }
    #[cfg(unix)]
    pub(crate) fn existing_writer(path: &Path) -> Result<(Connection, Self)> {
        Self::open_as(path, false, false)
    }
    fn open_as(path: &Path, read_only: bool, create: bool) -> Result<(Connection, Self)> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?;
        #[cfg(unix)]
        let parent_identity = identity(&fs::metadata(&parent)?);
        let main = parent.join(path.file_name().context("missing archive filename")?);
        let before = regular(&main)?;
        ensure!(create || before.is_some(), "cannot open absent archive");
        for suffix in ["-wal", "-shm", "-journal"] {
            regular(&sibling(&main, suffix))?;
        }
        let db = Connection::open_with_flags(
            &main,
            (if read_only {
                OpenFlags::SQLITE_OPEN_READ_ONLY
            } else {
                OpenFlags::SQLITE_OPEN_READ_WRITE
                    | if create {
                        OpenFlags::SQLITE_OPEN_CREATE
                    } else {
                        OpenFlags::empty()
                    }
            }) | OpenFlags::SQLITE_OPEN_NO_MUTEX
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        // Never let an unsuccessfully validated/rebound SQLite handle checkpoint on close.
        db.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
        #[cfg(unix)]
        ensure!(
            !native_file_moved(&db)? && identity(&fs::metadata(&parent)?) == parent_identity,
            "archive path changed during open"
        );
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
                parent: parent_identity,
                #[cfg(unix)]
                original: identity(&after),
            },
        ))
    }
    #[cfg(unix)]
    pub(crate) fn state(&self) -> Result<crate::ArchivePathState> {
        use crate::ArchivePathState::*;
        let Some(m) = regular(&self.main)? else {
            return Ok(Missing);
        };
        let parent = self.main.parent().context("missing archive parent")?;
        ensure!(
            parent.canonicalize()? == parent,
            "archive directory is now a symlink"
        );
        if identity(&m) != self.original || identity(&fs::metadata(parent)?) != self.parent {
            return Ok(Replaced);
        }
        for suffix in ["-wal", "-shm", "-journal"] {
            regular(&sibling(&self.main, suffix))?;
        }
        Ok(Same)
    }
    #[cfg(unix)]
    pub(crate) fn same(&self, other: &Self) -> bool {
        self.original == other.original && self.parent == other.parent && self.main == other.main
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

#[cfg(unix)]
pub(crate) fn native_file_moved(db: &Connection) -> Result<bool> {
    let mut moved = 0i32;
    // SAFETY: active SQLite connection, static NUL-terminated database name,
    // and one writable C int as required by SQLITE_FCNTL_HAS_MOVED. No ownership
    // escapes this synchronous call. The bundled Unix VFS compares its held inode.
    let rc = unsafe {
        rusqlite::ffi::sqlite3_file_control(
            db.handle(),
            c"main".as_ptr(),
            rusqlite::ffi::SQLITE_FCNTL_HAS_MOVED,
            (&mut moved as *mut i32).cast(),
        )
    };
    ensure!(
        rc == rusqlite::ffi::SQLITE_OK,
        "cannot verify native archive identity"
    );
    Ok(moved != 0)
}
