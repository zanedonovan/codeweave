//! Hold the selected directory; open the leaf and its cooperative lock relative to it.
use super::{
    super::{discovery::confined_directory, read_regular},
    Plan,
};
use anyhow::{bail, ensure, Context, Result};
use rustix::fs::{linkat, openat, renameat, unlinkat, AtFlags, Mode, OFlags};
use rustix::io::Errno;
use std::{
    ffi::{OsStr, OsString},
    fs::{File, Permissions},
    io::Write,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

struct Observed {
    text: String,
    mode: Permissions,
    dev: u64,
    ino: u64,
    gid: u32,
}
fn observe(dir: &File, name: &OsStr) -> Result<Option<Observed>> {
    let fd = match openat(
        dir,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Err(Errno::NOENT) => return Ok(None),
        r => r.context("selected config is inaccessible or not a real file")?,
    };
    let f = File::from(fd);
    let md = f.metadata()?;
    // SAFETY: geteuid has no inputs or preconditions.
    ensure!(
        md.uid() == unsafe { libc::geteuid() } && md.mode() & 0o7000 == 0,
        "edits accept only ordinary, same-user config files"
    );
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    ensure!(
        rustix::fs::flistxattr_query(&f)? == 0,
        "extended attributes on config; unmodified"
    );
    let (text, mode) = read_regular(f)?;
    Ok(Some(Observed {
        text,
        mode,
        dev: md.dev(),
        ino: md.ino(),
        gid: md.gid(),
    }))
}
fn same(a: &Observed, b: &Observed) -> bool {
    a.dev == b.dev && a.ino == b.ino && a.gid == b.gid && a.mode == b.mode && a.text == b.text
}
fn lock(dir: &File, name: &OsStr) -> Result<File> {
    let mut n = name.to_owned();
    n.push(".codeweave.lock");
    let fd = openat(
        dir,
        &n,
        OFlags::RDWR | OFlags::CREATE | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::RUSR | Mode::WUSR,
    )?;
    let f = File::from(fd);
    let m = f.metadata()?;
    // This descriptor is a private cooperation primitive, never project content.
    ensure!(
        m.is_file()
            && m.nlink() == 1
            && m.uid() == unsafe { libc::geteuid() }
            && m.mode() & 0o7022 == 0,
        "invalid config writer lock"
    );
    f.try_lock().context("config edit already active")?;
    Ok(f)
}
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Staged<'a> {
    dir: &'a File,
    name: OsString,
    live: bool,
}
impl Drop for Staged<'_> {
    fn drop(&mut self) {
        if self.live {
            let _ = unlinkat(self.dir, &self.name, AtFlags::empty());
        }
    }
}
fn stage<'a>(dir: &'a File, owner: Option<&Observed>, body: &str) -> Result<Staged<'a>> {
    for _ in 0..16 {
        let name = OsString::from(format!(
            ".codeweave-refresh-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let f = match openat(
            dir,
            &name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
            Mode::RUSR | Mode::WUSR,
        ) {
            Err(Errno::EXIST) => continue,
            r => File::from(r?),
        };
        let staged = Staged {
            dir,
            name,
            live: true,
        };
        let mut f = f;
        if let Some(owner) = owner {
            ensure!(
                owner.gid == f.metadata()?.gid(),
                "replacement would change config group; unmodified"
            );
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        ensure!(
            rustix::fs::flistxattr_query(&f)? == 0,
            "temporary file inherited unsupported attributes; unmodified"
        );
        f.write_all(body.as_bytes())?;
        if let Some(owner) = owner {
            f.set_permissions(owner.mode.clone())?;
        }
        f.sync_all()?;
        return Ok(staged);
    }
    bail!("cannot allocate private temporary config")
}
/// Git entries name only the SQLite and lease leaves this CLI actually owns.
/// The staging descriptor is in the already-held private runtime directory.
pub(crate) fn install_archive_ignore(dir: &File) -> Result<()> {
    const NAME: &str = ".gitignore";
    const RULES: &str = "/index.sqlite3\n/index.sqlite3-wal\n/index.sqlite3-shm\n/index.sqlite3-journal\n/index.sqlite3.writer.lock\n";
    match rustix::fs::statat(dir, NAME, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => return Ok(()), // Preserve any existing entry, including custom/linked files.
        Err(Errno::NOENT) => (),
        Err(e) => return Err(e.into()),
    }
    let staged = stage(dir, None, RULES)?;
    match linkat(dir, &staged.name, dir, NAME, AtFlags::empty()) {
        Ok(()) => (),
        Err(Errno::EXIST) => return Ok(()),
        Err(e) => return Err(e.into()),
    }
    drop(staged);
    dir.sync_all()?;
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::lifecycle::config) enum Outcome {
    Missing,
    Unchanged,
    Proposed,
    Applied,
}
impl Outcome {
    pub(in crate::lifecycle::config) fn changed(self) -> bool {
        matches!(self, Self::Proposed | Self::Applied)
    }
}
pub(super) fn refresh(
    path: &Path,
    apply: bool,
    plan: impl FnOnce(&str) -> Result<Plan>,
) -> Result<&'static str> {
    Ok(match transaction(path, apply, None, plan)? {
        Outcome::Missing => "notConfigured",
        Outcome::Unchanged => "unchanged",
        Outcome::Proposed => "wouldRefresh",
        Outcome::Applied => "refreshed",
    })
}

pub(in crate::lifecycle::config) fn transaction(
    path: &Path,
    apply: bool,
    initial: Option<&str>,
    plan: impl FnOnce(&str) -> Result<Plan>,
) -> Result<Outcome> {
    let parent = path.parent().context("missing config directory")?;
    let name = path.file_name().context("missing config name")?;
    let dir = match confined_directory(parent) {
        Ok(f) => f,
        Err(e) if initial.is_none() && e.downcast_ref::<Errno>() == Some(&Errno::NOENT) => {
            return Ok(Outcome::Missing)
        }
        Err(e) => return Err(e),
    };
    transaction_in(dir, parent, name, apply, initial, plan)
}

/// Reuse an already-authorized parent handle; never reopen the leaf from a pathname.
pub(in crate::lifecycle::config) fn transaction_in(
    dir: File,
    parent: &Path,
    name: &OsStr,
    apply: bool,
    initial: Option<&str>,
    plan: impl FnOnce(&str) -> Result<Plan>,
) -> Result<Outcome> {
    let before = observe(&dir, name)?;
    let Some(text) = before.as_ref().map(|v| v.text.as_str()).or(initial) else {
        return Ok(Outcome::Missing);
    };
    let body = match plan(text)? {
        Plan::Missing => return Ok(Outcome::Missing),
        Plan::Current => return Ok(Outcome::Unchanged),
        Plan::Change(_) if !apply => return Ok(Outcome::Proposed),
        Plan::Change(s) => s,
    };
    ensure!(
        body.len() <= 1024 * 1024,
        "updated config would exceed size limit"
    );
    let _hold = lock(&dir, name)?;
    let mut staged = stage(&dir, before.as_ref(), &body)?;
    let pinned = dir.metadata()?;
    let now = confined_directory(parent)?.metadata()?;
    ensure!(
        pinned.dev() == now.dev() && pinned.ino() == now.ino(),
        "config directory changed; retry"
    );
    match (before, observe(&dir, name)?) {
        (Some(old), Some(now)) if same(&old, &now) => {
            renameat(&dir, &staged.name, &dir, name)?;
            staged.live = false;
        }
        (None, None) => {
            // Publish the private, fully written file without replacing a concurrent creator.
            linkat(&dir, &staged.name, &dir, name, AtFlags::empty())?;
            unlinkat(&dir, &staged.name, AtFlags::empty())?;
            staged.live = false;
        }
        _ => bail!("config changed while preparing edit; retry"),
    }
    dir.sync_all()?;
    Ok(Outcome::Applied)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
    };
    fn dir() -> (tempfile::TempDir, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().canonicalize().unwrap();
        (t, p)
    }
    #[test]
    fn refuses_replaced_inode_even_if_identical_bytes() {
        let (_d, p) = dir();
        let f = p.join("config.toml");
        fs::write(&f, "old").unwrap();
        let err = refresh(&f, true, |_| {
            fs::rename(&f, p.join("former")).unwrap();
            fs::write(&f, "old").unwrap();
            Ok(Plan::Change("new".into()))
        })
        .unwrap_err();
        assert!(err.to_string().contains("changed"));
        assert_eq!(fs::read_to_string(&f).unwrap(), "old");
        assert!(!fs::read_dir(p).unwrap().flatten().any(|e| e
            .file_name()
            .to_string_lossy()
            .starts_with(".codeweave-refresh-")));
    }
    #[test]
    fn refuses_replaced_directory_and_does_not_follow_new_symlink() {
        let (_d, p) = dir();
        let own = p.join("own");
        let moved = p.join("moved");
        let other = p.join("other");
        fs::create_dir(&own).unwrap();
        fs::create_dir(&other).unwrap();
        let f = own.join("config.toml");
        fs::write(&f, "old").unwrap();
        fs::write(other.join("config.toml"), "untouched").unwrap();
        assert!(refresh(&f, true, |_| {
            fs::rename(&own, &moved).unwrap();
            symlink(&other, &own).unwrap();
            Ok(Plan::Change("new".into()))
        })
        .is_err());
        assert_eq!(
            fs::read_to_string(other.join("config.toml")).unwrap(),
            "untouched"
        );
        assert_eq!(
            fs::read_to_string(moved.join("config.toml")).unwrap(),
            "old"
        );
    }
    #[test]
    fn rejects_special_mode_and_does_not_create_lock_on_noop() {
        let (_d, p) = dir();
        let f = p.join("config.toml");
        fs::write(&f, "old").unwrap();
        assert_eq!(
            refresh(&f, true, |_| Ok(Plan::Missing)).unwrap(),
            "notConfigured"
        );
        assert!(!p.join("config.toml.codeweave.lock").exists());
        fs::set_permissions(&f, Permissions::from_mode(0o4600)).unwrap();
        assert!(refresh(&f, true, |_| panic!("must not read or plan special file")).is_err());
    }
}
