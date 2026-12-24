//! Local private control leaves. No pathname-derived PID or graph authorization.
use anyhow::{bail, ensure, Context, Result};
use rustix::fs::{
    linkat, open, openat, renameat, statat, unlinkat, AtFlags, FileType, Mode, OFlags,
};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, Metadata, Permissions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const MAX: usize = 16 * 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Identity(u64, u64);
impl Identity {
    pub(super) fn of(m: &Metadata) -> Self {
        Self(m.dev(), m.ino())
    }
}
fn uid() -> u32 {
    // SAFETY: geteuid has no inputs or preconditions.
    unsafe { libc::geteuid() }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp {
    identity: Identity,
    gid: u32,
    bytes: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}
impl Stamp {
    fn of(m: &Metadata) -> Result<Self> {
        ensure!(
            m.is_file() && m.nlink() == 1 && m.uid() == uid() && m.mode() & 0o7777 == 0o600,
            "owner control leaf must be a same-owner private regular file without links"
        );
        ensure!(
            m.len() <= MAX as u64,
            "owner control leaf exceeds byte budget"
        );
        Ok(Self {
            identity: Identity::of(m),
            gid: m.gid(),
            bytes: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        })
    }
}
#[derive(Debug)]
pub(super) struct Changed;
impl std::fmt::Display for Changed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("owner control changed during observation; retry")
    }
}
impl std::error::Error for Changed {}
pub(super) struct Observed {
    stamp: Stamp,
    pub(super) bytes: Vec<u8>,
    pub(super) file: File,
}
impl Observed {
    pub(super) fn identity(&self) -> Identity {
        self.stamp.identity
    }
    pub(super) fn same(&self, other: &Self) -> bool {
        self.stamp == other.stamp && self.bytes == other.bytes
    }
    /// A read-only local lock probe; never changes the file's contents.
    pub(super) fn busy(&self) -> Result<bool> {
        match self.file.try_lock() {
            Ok(()) => {
                self.file.unlock()?;
                Ok(false)
            }
            Err(std::fs::TryLockError::WouldBlock) => Ok(true),
            Err(e) => Err(e.into()),
        }
    }
}
pub(super) struct PrivateDir {
    pub(super) path: PathBuf,
    dir: File,
    pub(super) identity: Identity,
}
fn directory(m: &Metadata) -> Result<Identity> {
    ensure!(
        m.is_dir() && m.uid() == uid() && m.mode() & 0o7777 == 0o700,
        "owner control directory must be same-owner with mode 0700"
    );
    Ok(Identity::of(m))
}
fn name_check(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name.len() <= 120
            && name != "."
            && name != ".."
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')),
        "invalid private control leaf"
    );
    Ok(())
}
impl PrivateDir {
    pub(super) fn open(path: &Path) -> Result<Self> {
        ensure!(
            path.is_absolute() && path.parent().is_some(),
            "select an absolute private control directory"
        );
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let mut dir = File::from(open("/", flags, Mode::empty())?);
        for c in path.components() {
            match c {
                Component::RootDir => (),
                Component::Normal(name) => {
                    dir = File::from(
                        openat(&dir, name, flags, Mode::empty())
                            .context("control path components must be real directories")?,
                    );
                }
                _ => bail!("control directory may not contain parent traversal"),
            }
        }
        let identity = directory(&dir.metadata()?)?;
        let d = Self {
            path: path.into(),
            dir,
            identity,
        };
        d.verify()?;
        Ok(d)
    }
    pub(super) fn verify(&self) -> Result<()> {
        ensure!(
            self.path.canonicalize()? == self.path
                && directory(&self.dir.metadata()?)? == self.identity
                && directory(&self.path.symlink_metadata()?)? == self.identity,
            "owner control directory identity changed"
        );
        Ok(())
    }
    fn leaf(&self, name: &str) -> Result<Option<File>> {
        name_check(name)?;
        match openat(
            &self.dir,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(f) => Ok(Some(File::from(f))),
            Err(Errno::NOENT) => Ok(None),
            Err(e) => Err(e).context("linked or inaccessible owner control leaf"),
        }
    }
    pub(super) fn observe(&self, name: &str) -> Result<Option<Observed>> {
        self.verify()?;
        let Some(file) = self.leaf(name)? else {
            return Ok(None);
        };
        let stamp = Stamp::of(&file.metadata()?)?;
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        ensure!(
            rustix::fs::flistxattr_query(&file)? == 0,
            "unsupported owner control attributes"
        );
        let mut bytes = Vec::new();
        (&file).take(MAX as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > MAX
            || Stamp::of(&file.metadata()?)? != stamp
            || self
                .leaf(name)?
                .map(|f| Stamp::of(&f.metadata()?))
                .transpose()?
                .as_ref()
                != Some(&stamp)
        {
            return Err(Changed.into());
        }
        self.verify()?;
        Ok(Some(Observed { stamp, bytes, file }))
    }
    pub(super) fn check(&self, name: &str, before: Option<&Observed>) -> Result<()> {
        let now = self.observe(name)?;
        let same = match (&now, before) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same(b),
            _ => false,
        };
        if !same {
            return Err(Changed.into());
        }
        Ok(())
    }
    pub(super) fn verify_locked(&self, name: &str, lock: &Locked) -> Result<()> {
        let n = self
            .observe(name)?
            .context("held owner control lock disappeared")?;
        ensure!(
            n.identity() == lock.identity
                && Stamp::of(&lock.file.metadata()?)?.identity == lock.identity
                && n.bytes == lock.bytes,
            "held owner control lock identity or record changed"
        );
        Ok(())
    }
    /// Acquire an existing known lock. The descriptor, not a PID, owns it.
    pub(super) fn hold(&self, name: &str, observed: Observed) -> Result<Locked> {
        observed
            .file
            .try_lock()
            .context("owner control already held; retry")?;
        self.check(name, Some(&observed))?;
        Ok(Locked {
            identity: observed.identity(),
            bytes: observed.bytes,
            file: observed.file,
        })
    }
    /// Publish a fully written leaf. Old identities/bytes are compared after
    /// preparation, then only this fixed known name is replaced. Creation is
    /// no-replace. This is a cooperative CAS, not an inode-conditional syscall.
    pub(super) fn change(
        &self,
        name: &str,
        old: Option<&Observed>,
        bytes: &[u8],
        lock: bool,
        authorize: impl FnOnce() -> Result<()>,
    ) -> Result<Published> {
        name_check(name)?;
        let mut staged = Stage::write(self, bytes)?;
        if lock {
            staged
                .file
                .try_lock()
                .context("could not hold staged owner generation")?;
        }
        authorize()?;
        self.check(name, old)?;
        staged.verify(bytes)?;
        self.verify()?;
        if old.is_some() {
            renameat(&self.dir, staged.name.as_str(), &self.dir, name)?;
            staged.live = false;
        } else {
            linkat(
                &self.dir,
                staged.name.as_str(),
                &self.dir,
                name,
                AtFlags::empty(),
            )?;
            // The new name is visible; remove only our original stage link.
            ensure!(
                staged.same_named_inode(),
                "owner control stage changed after publication; inspect status"
            );
            unlinkat(&self.dir, staged.name.as_str(), AtFlags::empty())?;
            staged.live = false;
        }
        self.dir.sync_all()?;
        self.verify()?;
        let observed = self
            .observe(name)?
            .context("published owner control leaf disappeared")?;
        ensure!(
            observed.identity() == Identity::of(&staged.file.metadata()?)
                && observed.bytes == bytes,
            "published owner control leaf changed"
        );
        let held = if lock {
            Some(Locked {
                identity: observed.identity(),
                bytes: bytes.to_vec(),
                file: staged.file.try_clone()?,
            })
        } else {
            None
        };
        Ok(Published { observed, held })
    }
    pub(super) fn remove_known(
        &self,
        name: &str,
        old: &Observed,
        authorize: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        authorize()?;
        self.check(name, Some(old))?;
        self.verify()?;
        unlinkat(&self.dir, name, AtFlags::empty())?;
        self.dir.sync_all()?;
        Ok(())
    }
}
pub(super) struct Locked {
    pub(super) identity: Identity,
    bytes: Vec<u8>,
    file: File,
}
pub(super) struct Published {
    pub(super) observed: Observed,
    pub(super) held: Option<Locked>,
}
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Stage<'a> {
    root: &'a PrivateDir,
    file: File,
    name: String,
    live: bool,
}
impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if self.live && self.same_named_inode() {
            let _ = unlinkat(&self.root.dir, self.name.as_str(), AtFlags::empty());
        }
    }
}
impl<'a> Stage<'a> {
    /// Relative nofollow identity only; cleanup never deletes a substituted name.
    /// This also works for our own transient two-link creation after linkat.
    fn same_named_inode(&self) -> bool {
        let Ok(held) = self.file.metadata() else {
            return false;
        };
        let Ok(named) = statat(
            &self.root.dir,
            self.name.as_str(),
            AtFlags::SYMLINK_NOFOLLOW,
        ) else {
            return false;
        };
        held.is_file()
            && FileType::from_raw_mode(named.st_mode) == FileType::RegularFile
            && named.st_dev as u64 == held.dev()
            && named.st_ino as u64 == held.ino()
    }
    fn verify(&self, bytes: &[u8]) -> Result<()> {
        let named = self
            .root
            .observe(&self.name)?
            .context("owner control stage disappeared")?;
        ensure!(
            named.stamp == Stamp::of(&self.file.metadata()?)? && named.bytes == bytes,
            "owner control stage changed while preparing edit"
        );
        Ok(())
    }
    fn write(root: &'a PrivateDir, bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX, "owner control record exceeds budget");
        root.verify()?;
        for _ in 0..16 {
            let name = format!(
                ".codeweave-control-stage-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let fd = match openat(
                &root.dir,
                name.as_str(),
                OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR,
            ) {
                Err(Errno::EXIST) => continue,
                other => other?,
            };
            let mut s = Self {
                root,
                file: File::from(fd),
                name,
                live: true,
            };
            s.file.write_all(bytes)?;
            s.file.set_permissions(Permissions::from_mode(0o600))?;
            Stamp::of(&s.file.metadata()?)?;
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            ensure!(
                rustix::fs::flistxattr_query(&s.file)? == 0,
                "unsupported temporary control attributes"
            );
            s.file.sync_all()?;
            return Ok(s);
        }
        bail!("cannot allocate private temporary control leaf")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn fixture() -> Result<(tempfile::TempDir, PrivateDir)> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().canonicalize()?;
        fs::set_permissions(&path, Permissions::from_mode(0o700))?;
        let dir = PrivateDir::open(&path)?;
        Ok((temp, dir))
    }
    #[test]
    fn exact_old_named_inode_compare_rejects_replacement() -> Result<()> {
        let (_temp, dir) = fixture()?;
        let old = dir
            .change("record", None, b"known", false, || Ok(()))?
            .observed;
        let path = dir.path.join("record");
        let saved = dir.path.join("saved");
        let e = dir.change("record", Some(&old), b"new", false, || {
            fs::rename(&path, &saved)?;
            fs::write(&path, b"known")?;
            fs::set_permissions(&path, Permissions::from_mode(0o600))?;
            Ok(())
        });
        assert!(e.is_err());
        assert_eq!(fs::read(&path)?, b"known");
        assert_eq!(fs::read(&saved)?, b"known");
        Ok(())
    }
    #[test]
    fn linked_private_leaf_refused_with_regular_positive() -> Result<()> {
        let (_temp, dir) = fixture()?;
        let file = dir.path.join("record");
        let other = dir.path.join("other");
        fs::write(&other, b"sentinel")?;
        fs::set_permissions(&other, Permissions::from_mode(0o600))?;
        fs::hard_link(&other, &file)?;
        assert!(dir.observe("record").is_err());
        assert_eq!(fs::read(&other)?, b"sentinel");
        fs::remove_file(&file)?;
        let regular = dir.change("record", None, b"regular", false, || Ok(()))?;
        assert_eq!(regular.observed.bytes, b"regular");
        Ok(())
    }
    #[test]
    fn substituted_stage_is_neither_published_nor_deleted_by_cleanup() -> Result<()> {
        for refuse in [false, true] {
            let (temp, dir) = fixture()?;
            let old = dir
                .change("record", None, b"known", false, || Ok(()))?
                .observed;
            let mut foreign = None;
            let result = dir.change("record", Some(&old), b"new", false, || {
                let mut candidates =
                    fs::read_dir(temp.path())?
                        .filter_map(Result::ok)
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .starts_with(".codeweave-control-stage-")
                        });
                let stage = candidates.next().context("missing private stage")?.path();
                ensure!(candidates.next().is_none(), "unexpected extra stage");
                fs::rename(&stage, dir.path.join("saved-stage"))?;
                fs::write(&stage, b"foreign sentinel")?;
                fs::set_permissions(&stage, Permissions::from_mode(0o600))?;
                foreign = Some(stage);
                if refuse {
                    bail!("controlled authorization refusal")
                }
                Ok(())
            });
            assert!(result.is_err());
            assert_eq!(fs::read(dir.path.join("record"))?, b"known");
            assert_eq!(fs::read(foreign.unwrap())?, b"foreign sentinel");
            assert_eq!(fs::read(dir.path.join("saved-stage"))?, b"new");
        }
        Ok(())
    }
}
