//! Bounded descriptor-relative observations and cooperative atomic hook edits.
use anyhow::{bail, ensure, Context, Result};
use rustix::fs::{linkat, openat, renameat, statat, unlinkat, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, Metadata, Permissions},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    sync::atomic::{AtomicU64, Ordering},
};

pub(super) const MAX: usize = 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Identity(u64, u64);
impl Identity {
    pub(super) fn of(m: &Metadata) -> Self {
        Self(m.dev(), m.ino())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    identity: Identity,
    mode: u32,
    uid: u32,
    gid: u32,
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}
impl Stamp {
    fn of(m: &Metadata) -> Result<Self> {
        ensure!(
            m.is_file() && m.nlink() == 1 && m.uid() == uid() && m.mode() & 0o7022 == 0,
            "hook/config must be an ordinary same-owner, singly linked regular file"
        );
        Ok(Self {
            identity: Identity::of(m),
            mode: m.mode() & 0o777,
            uid: m.uid(),
            gid: m.gid(),
            size: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        })
    }
}
fn uid() -> u32 {
    // SAFETY: geteuid has no inputs or preconditions.
    unsafe { libc::geteuid() }
}
pub(super) fn directory(at: &File, name: &str) -> Result<File> {
    let dir = File::from(openat(
        at,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    ordinary_directory(&dir)?;
    Ok(dir)
}
pub(super) fn ordinary_directory(dir: &File) -> Result<()> {
    let m = dir.metadata()?;
    ensure!(
        m.is_dir() && m.uid() == uid() && m.mode() & 0o022 == 0,
        "checkout and Git administrative directories must be ordinary same-owner directories"
    );
    Ok(())
}
pub(super) fn ordinary_leaf(at: &File, name: &str) -> Result<()> {
    let m = statat(at, name, AtFlags::SYMLINK_NOFOLLOW)?;
    ensure!(
        rustix::fs::FileType::from_raw_mode(m.st_mode) == rustix::fs::FileType::RegularFile
            && m.st_nlink == 1
            && m.st_uid == uid(),
        "expected ordinary Git administrative leaf"
    );
    Ok(())
}
pub(super) fn absent(at: &File, name: &str) -> Result<bool> {
    match statat(at, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(false),
        Err(Errno::NOENT) => Ok(true),
        Err(e) => Err(e.into()),
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Observed {
    stamp: Stamp,
    pub(super) bytes: String,
}
impl Observed {
    pub(super) fn executable(&self) -> bool {
        self.stamp.mode & 0o100 != 0
    }
}
fn leaf(at: &File, name: &str) -> Result<Option<File>> {
    match openat(
        at,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => Ok(Some(File::from(fd))),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(e).context("linked or inaccessible Git hook/config"),
    }
}
pub(super) fn observe(at: &File, name: &str, cap: usize) -> Result<Option<Observed>> {
    let Some(f) = leaf(at, name)? else {
        return Ok(None);
    };
    let stamp = Stamp::of(&f.metadata()?)?;
    ensure!(stamp.size <= cap as u64, "Git hook/config exceeds read cap");
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    ensure!(
        rustix::fs::flistxattr_query(&f)? == 0,
        "Git hook/config has unsupported file attributes"
    );
    let mut bytes = String::new();
    (&f).take(cap as u64 + 1)
        .read_to_string(&mut bytes)
        .context("Git hook/config is not UTF-8")?;
    ensure!(
        bytes.len() <= cap
            && Stamp::of(&f.metadata()?)? == stamp
            && Stamp::of(
                &leaf(at, name)?
                    .context("Git leaf disappeared during read")?
                    .metadata()?
            )? == stamp,
        "Git hook/config changed during read"
    );
    Ok(Some(Observed { stamp, bytes }))
}
pub(super) struct Lock<'a>(&'a File, File);
impl<'a> Lock<'a> {
    const NAME: &'static str = ".codeweave-git-hooks.lock";
    pub(super) fn acquire(dir: &'a File) -> Result<Self> {
        let f = File::from(openat(
            dir,
            Self::NAME,
            OFlags::RDWR | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::CREATE,
            Mode::RUSR | Mode::WUSR,
        )?);
        Stamp::of(&f.metadata()?)?;
        f.try_lock().context("Git hook edit already active")?;
        let lock = Self(dir, f);
        lock.verify()?;
        Ok(lock)
    }
    pub(super) fn verify(&self) -> Result<()> {
        let held = Stamp::of(&self.1.metadata()?)?;
        let current = leaf(self.0, Self::NAME)?.context("Git hook edit lock disappeared")?;
        ensure!(
            Stamp::of(&current.metadata()?)? == held,
            "Git hook edit lock changed"
        );
        Ok(())
    }
}
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Staged<'a> {
    dir: &'a File,
    file: File,
    name: String,
    live: bool,
}
impl Drop for Staged<'_> {
    fn drop(&mut self) {
        if self.live && self.same_named_inode() {
            let _ = unlinkat(self.dir, self.name.as_str(), AtFlags::empty());
        }
    }
}
impl Staged<'_> {
    /// Cleanup is allowed only for the still-owned name, even during the
    /// deliberate temporary two-link publication of a newly created hook.
    fn same_named_inode(&self) -> bool {
        let Ok(held) = self.file.metadata() else {
            return false;
        };
        let Ok(named) = statat(self.dir, self.name.as_str(), AtFlags::SYMLINK_NOFOLLOW) else {
            return false;
        };
        held.is_file()
            && FileType::from_raw_mode(named.st_mode) == FileType::RegularFile
            && named.st_dev as u64 == held.dev()
            && named.st_ino as u64 == held.ino()
    }
    fn verify(&self, name: &str, bytes: &str) -> Result<()> {
        let named = observe(self.dir, name, MAX)?.context("prepared Git hook disappeared")?;
        ensure!(
            named.stamp == Stamp::of(&self.file.metadata()?)? && named.bytes == bytes,
            "prepared Git hook identity/content changed; inspect status"
        );
        Ok(())
    }
}
fn stage<'a>(dir: &'a File, before: Option<&Observed>, bytes: &str) -> Result<Staged<'a>> {
    ensure!(bytes.len() <= MAX, "managed hook exceeds file budget");
    for _ in 0..16 {
        let name = format!(
            ".codeweave-git-hook-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let fd = match openat(
            dir,
            name.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        ) {
            Err(Errno::EXIST) => continue,
            r => r?,
        };
        let mut staged = Staged {
            dir,
            file: File::from(fd),
            name,
            live: true,
        };
        let m = staged.file.metadata()?;
        if let Some(old) = before {
            ensure!(
                m.gid() == old.stamp.gid && m.uid() == old.stamp.uid,
                "hook owner/group would change"
            );
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        ensure!(
            rustix::fs::flistxattr_query(&staged.file)? == 0,
            "temporary hook inherited unsupported attributes"
        );
        staged.file.write_all(bytes.as_bytes())?;
        staged.file.set_permissions(Permissions::from_mode(
            before.map_or(0o700, |old| old.stamp.mode),
        ))?;
        staged.file.sync_all()?;
        return Ok(staged);
    }
    bail!("cannot allocate private temporary Git hook")
}
/// Verify the old exact named observation only after staging and guard checks.
/// Creation cannot overwrite a concurrent creator. Rename/delete are cooperative
/// CAS; POSIX has no inode-conditional rename against arbitrary external writers.
pub(super) fn change(
    dir: &File,
    name: &str,
    before: Option<&Observed>,
    after: Option<&str>,
    verify: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let mut staged = after.map(|body| stage(dir, before, body)).transpose()?;
    verify()?;
    ensure!(
        observe(dir, name, MAX)?.as_ref() == before,
        "Git hook changed while preparing edit; retry"
    );
    if let (Some(s), Some(body)) = (staged.as_ref(), after) {
        s.verify(&s.name, body)?;
    }
    match (before, staged.as_mut()) {
        (Some(_), Some(s)) => {
            renameat(dir, s.name.as_str(), dir, name)?;
            s.live = false;
        }
        (None, Some(s)) => {
            linkat(dir, s.name.as_str(), dir, name, AtFlags::empty())?;
            // Once linked, the change has occurred. Remove only our own stage.
            ensure!(
                s.same_named_inode(),
                "Git hook stage changed after publication; inspect status"
            );
            unlinkat(dir, s.name.as_str(), AtFlags::empty())?;
            s.live = false;
        }
        (Some(_), None) => unlinkat(dir, name, AtFlags::empty())?,
        (None, None) => bail!("invalid empty hook edit"),
    }
    // A durability error can occur after the visible edit. The caller reports
    // the already completed prefix and that this last edit may have occurred.
    dir.sync_all()?;
    if let (Some(s), Some(body)) = (staged.as_ref(), after) {
        s.verify(name, body)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};
    #[test]
    fn exact_named_cas_refuses_identical_replacement_inode() -> Result<()> {
        let t = tempfile::tempdir()?;
        let dir = File::open(t.path())?;
        let path = t.path().join("post-commit");
        let body = "#!/bin/sh\n# original\n";
        fs::write(&path, body)?;
        fs::set_permissions(&path, Permissions::from_mode(0o700))?;
        let before = observe(&dir, "post-commit", MAX)?.unwrap();
        let err = change(
            &dir,
            "post-commit",
            Some(&before),
            Some("#!/bin/sh\n# edited\n"),
            || {
                fs::rename(&path, t.path().join("old"))?;
                fs::write(&path, body)?;
                fs::set_permissions(&path, Permissions::from_mode(0o700))?;
                Ok(())
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("changed"));
        assert_eq!(fs::read_to_string(&path)?, body);
        assert_eq!(fs::read_to_string(t.path().join("old"))?, body);
        assert!(!fs::read_dir(t.path())?.flatten().any(|e| e
            .file_name()
            .to_string_lossy()
            .starts_with(".codeweave-git-hook-")));
        Ok(())
    }
    #[test]
    fn absence_cannot_overwrite_a_concurrent_creator() -> Result<()> {
        let t = tempfile::tempdir()?;
        let dir = File::open(t.path())?;
        let path = t.path().join("post-commit");
        assert!(change(&dir, "post-commit", None, Some("created"), || {
            fs::write(&path, "external creation")?;
            Ok(())
        })
        .is_err());
        assert_eq!(fs::read_to_string(path)?, "external creation");
        Ok(())
    }
    #[test]
    fn lock_identity_rejects_replaced_and_relinked_name() -> Result<()> {
        let t = tempfile::tempdir()?;
        let dir = File::open(t.path())?;
        let lock = Lock::acquire(&dir)?;
        assert!(Lock::acquire(&dir).is_err());
        let name = t.path().join(Lock::NAME);
        let old = t.path().join("old");
        fs::rename(&name, &old)?;
        fs::write(&name, "foreign")?;
        assert!(lock.verify().is_err());
        fs::remove_file(&name)?;
        fs::hard_link(&old, &name)?;
        assert!(lock.verify().is_err());
        fs::remove_file(&old)?;
        lock.verify()?;
        Ok(())
    }
    #[test]
    fn linked_input_is_refused_and_regular_input_still_observed() -> Result<()> {
        let t = tempfile::tempdir()?;
        let root = t.path().join("checkout");
        fs::create_dir(&root)?;
        let dir = File::open(&root)?;
        let foreign = t.path().join("outside");
        fs::write(&foreign, "temporary outside sentinel")?;
        let name = root.join("post-commit");
        fs::hard_link(&foreign, &name)?;
        assert!(observe(&dir, "post-commit", MAX).is_err());
        assert_eq!(fs::read_to_string(&foreign)?, "temporary outside sentinel");
        fs::remove_file(&name)?;
        fs::write(&name, "#!/bin/sh\n# ordinary\n")?;
        assert_eq!(
            observe(&dir, "post-commit", MAX)?.unwrap().bytes,
            "#!/bin/sh\n# ordinary\n"
        );
        Ok(())
    }
    #[test]
    fn substituted_git_hook_stage_is_neither_published_nor_deleted() -> Result<()> {
        for refuse in [false, true] {
            let temp = tempfile::tempdir()?;
            let dir = File::open(temp.path())?;
            let name = temp.path().join("post-commit");
            let body = "#!/bin/sh\n# original\n";
            let update = "#!/bin/sh\n# prepared\n";
            fs::write(&name, body)?;
            fs::set_permissions(&name, Permissions::from_mode(0o700))?;
            let before = observe(&dir, "post-commit", MAX)?.unwrap();
            let mut foreign = None;
            let result = change(&dir, "post-commit", Some(&before), Some(update), || {
                let mut candidates =
                    fs::read_dir(temp.path())?
                        .filter_map(|e| e.ok())
                        .filter(|e| {
                            e.file_name()
                                .to_string_lossy()
                                .starts_with(".codeweave-git-hook-")
                        });
                let stage = candidates.next().context("missing prepared stage")?.path();
                ensure!(candidates.next().is_none(), "unexpected extra stage");
                fs::rename(&stage, temp.path().join("saved-stage"))?;
                fs::write(&stage, "foreign sentinel")?;
                fs::set_permissions(&stage, Permissions::from_mode(0o700))?;
                foreign = Some(stage);
                if refuse {
                    bail!("controlled authorization refusal")
                }
                Ok(())
            });
            assert!(result.is_err());
            assert_eq!(fs::read_to_string(&name)?, body);
            assert_eq!(fs::read_to_string(foreign.unwrap())?, "foreign sentinel");
            assert_eq!(fs::read_to_string(temp.path().join("saved-stage"))?, update);
        }
        Ok(())
    }
}
