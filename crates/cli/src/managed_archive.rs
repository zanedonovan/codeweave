//! Only the fixed, local default archive gets a Git policy. An external --db is not a checkout.
use anyhow::Result;
use std::path::Path;

pub(super) const DEFAULT_DB: &str = ".spannercg/index.sqlite3";
pub(super) struct Managed {
    #[cfg(unix)]
    runtime: Option<std::fs::File>,
}

impl Managed {
    pub(super) fn acquire(db: &Path) -> Result<Self> {
        #[cfg(unix)]
        {
            use rustix::fs::{mkdirat, open, openat, Mode, OFlags};
            use rustix::io::Errno;
            if db.as_os_str() != DEFAULT_DB {
                return Ok(Self { runtime: None });
            }
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            crate::safe_root(Path::new("."))?;
            let cwd = open(".", flags, Mode::empty())?;
            // Setup has no repository selector of its own. Never create an ignore policy
            // under a checkout whose fixed policy input is linked or invalid.
            cg_indexer::repo_id_held(std::fs::File::from(rustix::io::dup(&cwd)?))?;
            match mkdirat(&cwd, ".spannercg", Mode::RWXU) {
                Ok(()) | Err(Errno::EXIST) => (),
                Err(e) => return Err(e.into()),
            }
            let dir = openat(&cwd, ".spannercg", flags, Mode::empty())?;
            let dir = std::fs::File::from(dir);
            use std::os::unix::fs::MetadataExt;
            let metadata = dir.metadata()?;
            anyhow::ensure!(
                // SAFETY: geteuid has no inputs or preconditions.
                metadata.uid() == unsafe { libc::geteuid() } && metadata.mode() & 0o022 == 0,
                "managed archive requires a same-user directory not writable by others"
            );
            Ok(Self { runtime: Some(dir) })
        }
        #[cfg(not(unix))]
        {
            let _ = db;
            // Do not change ordinary storage semantics without a checked directory handle.
            Ok(Self {})
        }
    }

    /// Run only following successful setup or publication. Never open an existing ignore leaf.
    pub(super) fn finish(&self, store: &cg_core::Store) -> Result<()> {
        #[cfg(unix)]
        if let Some(dir) = &self.runtime {
            install_in(dir, Path::new(".spannercg"), store)?;
        }
        #[cfg(not(unix))]
        let _ = store;
        Ok(())
    }
}

#[cfg(unix)]
fn install_in(dir: &std::fs::File, visible_name: &Path, store: &cg_core::Store) -> Result<()> {
    use anyhow::{ensure, Context};
    use std::os::unix::fs::MetadataExt;
    let held = dir.metadata()?;
    let visible = std::fs::symlink_metadata(visible_name)?;
    ensure!(
        visible.is_dir() && (visible.dev(), visible.ino()) == (held.dev(), held.ino()),
        "managed archive directory changed"
    );
    store.verify_writer_identity()?;
    crate::lifecycle::install_archive_ignore(dir)
        .context("archive operation succeeded, but its Git policy could not be installed")
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs::{self, File};
    #[test]
    fn held_runtime_policy_never_applies_to_a_replacement_directory() {
        let t = tempfile::tempdir().unwrap();
        let original = t.path().join(".spannercg");
        let retired = t.path().join("old-runtime");
        fs::create_dir(&original).unwrap();
        let held = File::open(&original).unwrap();
        let store = cg_core::Store::open(original.join("index.sqlite3")).unwrap();
        fs::rename(&original, &retired).unwrap();
        fs::create_dir(&original).unwrap();
        assert!(install_in(&held, &original, &store)
            .unwrap_err()
            .to_string()
            .contains("directory changed"));
        assert!(!original.join(".gitignore").exists() && !retired.join(".gitignore").exists());
        fs::remove_dir(&original).unwrap();
        fs::rename(&retired, &original).unwrap();
        install_in(&held, &original, &store).unwrap();
        assert!(original.join(".gitignore").is_file());
    }
}
