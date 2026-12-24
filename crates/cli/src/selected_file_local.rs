//! Explicit local selected-only writer. No server/watch or ordinary sync fallback.
use anyhow::Result;
use serde_json::Value;
use std::path::Path;

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux {
    use super::*;
    use anyhow::{ensure, Context};
    use cg_core::{ReadOnlyArchive, SelectedWriter};
    use rustix::fs::{open, openat, statat, AtFlags, FileType, Mode, OFlags};
    use rustix::io::Errno;
    use std::{
        ffi::{OsStr, OsString},
        fs::File,
        os::unix::fs::MetadataExt,
        path::PathBuf,
    };
    struct Archive {
        parent: File,
        name: PathBuf,
        key: (u64, u64),
        db: PathBuf,
        leaf: OsString,
        lease: OsString,
    }
    impl Archive {
        fn new(db: &Path, root: &Path) -> Result<Self> {
            ensure!(
                db.is_absolute() && !db.starts_with(root),
                "selected-only archive must be explicit, absolute and outside the checkout"
            );
            let name = db.parent().context("missing selected archive parent")?;
            ensure!(name.canonicalize()?==name&&!name.starts_with(root),"selected-only archive parent must be an existing canonical directory outside checkout");
            let leaf = db
                .file_name()
                .context("missing selected archive name")?
                .to_owned();
            let parent: File = open(
                name,
                OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::DIRECTORY,
                Mode::empty(),
            )?
            .into();
            let m = parent.metadata()?;
            let mut lease = leaf.clone();
            lease.push(".writer.lock");
            let a = Self {
                parent,
                name: name.into(),
                key: (m.dev(), m.ino()),
                db: db.into(),
                leaf,
                lease,
            };
            a.verify()?;
            Ok(a)
        }
        fn verify(&self) -> Result<()> {
            let held = self.parent.metadata()?;
            let current = self.name.symlink_metadata()?;
            ensure!(
                held.is_dir()
                    && current.is_dir()
                    && (held.dev(), held.ino()) == self.key
                    && (current.dev(), current.ino()) == self.key
                    && self.name.canonicalize()? == self.name,
                "selected archive parent changed"
            );
            Ok(())
        }
        fn entry(&self, which: &OsStr) -> Result<Option<(u64, u64)>> {
            match statat(&self.parent, which, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(m) => {
                    ensure!(
                        FileType::from_raw_mode(m.st_mode) == FileType::RegularFile
                            && m.st_nlink == 1,
                        "unsafe selected archive or sidecar identity"
                    );
                    Ok(Some((m.st_dev as u64, m.st_ino as u64)))
                }
                Err(Errno::NOENT) => Ok(None),
                Err(e) => Err(e.into()),
            }
        }
        fn main(&self) -> Result<Option<(u64, u64)>> {
            self.verify()?;
            self.entry(&self.leaf)
        }
        fn absent_sidecars(&self) -> Result<()> {
            self.verify()?;
            ensure!(
                self.entry(&self.leaf)?.is_none(),
                "selected archive was created concurrently"
            );
            for suffix in ["-wal", "-shm", "-journal"] {
                let mut n = self.leaf.clone();
                n.push(suffix);
                ensure!(
                    self.entry(&n)?.is_none(),
                    "stale sidecar at absent selected archive"
                );
            }
            Ok(())
        }
        fn create(&self) -> Result<File> {
            self.absent_sidecars()?;
            let fd: File = openat(
                &self.parent,
                &self.leaf,
                OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                Mode::from_bits_truncate(0o600),
            )?
            .into();
            let m = fd.metadata()?;
            ensure!(
                m.is_file()
                    && m.nlink() == 1
                    && m.len() == 0
                    && self.main()? == Some((m.dev(), m.ino())),
                "created selected archive identity changed"
            );
            Ok(fd)
        }
        fn lease(&self) -> Result<File> {
            self.verify()?;
            // Create/open only in the already held parent, not a replaced
            // pathname. A subsequent identity mismatch cannot create a lock
            // in an unrelated replacement directory.
            let l: File = openat(
                &self.parent,
                &self.lease,
                OFlags::RDWR
                    | OFlags::CREATE
                    | OFlags::CLOEXEC
                    | OFlags::NOFOLLOW
                    | OFlags::NONBLOCK,
                Mode::from_bits_truncate(0o600),
            )?
            .into();
            let m = l.metadata()?;
            ensure!(
                m.is_file() && m.nlink() == 1,
                "unsafe selected writer lease"
            );
            l.try_lock()
                .context("writer busy: another cooperating writer or daemon owns this graph")?;
            self.verify()?;
            self.check_lease(&l)?;
            Ok(l)
        }
        fn check_lease(&self, l: &File) -> Result<()> {
            self.verify()?;
            crate::archive_access::check_lease(&self.name.join(&self.lease), l)?;
            let m = l.metadata()?;
            ensure!(
                self.entry(&self.lease)? == Some((m.dev(), m.ino())),
                "selected writer lease binding changed"
            );
            Ok(())
        }
    }
    pub(super) fn sync(db: &Path, repo: &str, root: &Path, paths: &[String]) -> Result<Value> {
        ensure!(
            root.is_absolute() && crate::safe_root(root)? == root,
            "selected checkout requires an explicit canonical absolute root"
        );
        let held = crate::watch_scope::HeldRoot::open(root, false)?;
        let fd = held.duplicate()?;
        let binding = cg_indexer::checkout_identity(root, &fd)?;
        let archive = Archive::new(db, root)?;
        let initial = archive.main()?;
        let version = cg_indexer::file_local_derivation_version();
        // Existing authority is read-only and bound to this exact main before
        // source reads. The same reader connection survives to the final fence.
        let reader = if initial.is_some() {
            let r = ReadOnlyArchive::open(db)?;
            ensure!(
                archive.main()? == initial,
                "selected archive changed before reader binding"
            );
            Some(r)
        } else {
            archive.absent_sidecars()?;
            None
        };
        let admission = reader
            .as_ref()
            .map(|r| r.selected_admission(repo, &binding, version, paths))
            .transpose()?;
        let prepared = cg_indexer::prepare_file_local(fd, root, paths)?;
        ensure!(
            prepared.binding() == binding,
            "selected checkout binding changed"
        );
        // A failed source/policy preflight never creates a database or lock.
        if initial.is_none() {
            archive.absent_sidecars()?;
        } else {
            ensure!(
                archive.main()? == initial,
                "selected archive changed before writer lease"
            );
        }
        let lease = archive.lease()?;
        let fence = || {
            prepared.verify()?;
            archive.check_lease(&lease)
        };
        let outcome = match (&reader, &admission) {
            (Some(reader), Some(token)) => {
                ensure!(
                    archive.main()? == initial,
                    "selected archive changed before writer open"
                );
                let writer = SelectedWriter::existing(reader, token)?;
                writer.publish(prepared.files().to_vec(), fence)?
            }
            (None, None) => {
                let main = archive.create()?;
                let writer = SelectedWriter::created(
                    &archive.db,
                    &archive.parent,
                    &main,
                    repo,
                    &binding,
                    version,
                    paths,
                )?;
                writer.publish(prepared.files().to_vec(), fence)?
            }
            _ => anyhow::bail!("inconsistent selected archive authority"),
        };
        let report = cg_indexer::IndexReport {
            repo: repo.into(),
            revision: outcome.revision,
            published: outcome.published,
            files: outcome.files,
            extracted: outcome.files,
            nodes: outcome.nodes,
            source_changes: cg_indexer::SourceChanges {
                base_revision: outcome.base_revision,
                files_checked: outcome.files,
                added: outcome.created,
                modified: outcome.changed,
                removed: vec![],
            },
            ..Default::default()
        };
        let mut result = serde_json::to_value(report)?;
        result["selectedScope"] = serde_json::json!({"kind":"fileLocalSelected","files":outcome.files,"scope":"selectedPathsOnly"});
        result["provenance"] = serde_json::json!({"origin":"scopedWorktree","immutable":false,"gitState":"selectedPathsOnly"});
        Ok(result)
    }
}

pub(super) fn sync(db: &Path, repo: &str, root: &Path, paths: &[String]) -> Result<Value> {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        linux::sync(db, repo, root, paths)
    }
    #[cfg(not(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )))]
    {
        let _ = (db, repo, root, paths);
        anyhow::bail!("selected file-local actual-name certification unavailable on this host")
    }
}
