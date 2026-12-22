//! Hold the selected directory; open the leaf and its cooperative lock relative to it.
use super::{
    super::{discovery::confined_directory, read_regular},
    Plan,
};
use anyhow::{bail, ensure, Context, Result};
use rustix::fs::{openat, renameat, unlinkat, AtFlags, Mode, OFlags};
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
        "refresh accepts only ordinary, same-user config files"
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
    ensure!(m.is_file() && m.nlink() == 1, "invalid config writer lock");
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
fn stage<'a>(dir: &'a File, owner: &Observed, body: &str) -> Result<Staged<'a>> {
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
        ensure!(
            f.metadata()?.gid() == owner.gid,
            "replacement would change config group; unmodified"
        );
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        ensure!(
            rustix::fs::flistxattr_query(&f)? == 0,
            "temporary file inherited unsupported attributes; unmodified"
        );
        f.write_all(body.as_bytes())?;
        f.set_permissions(owner.mode.clone())?;
        f.sync_all()?;
        return Ok(staged);
    }
    bail!("cannot allocate private temporary config")
}
pub(super) fn refresh(
    path: &Path,
    apply: bool,
    plan: impl FnOnce(&str) -> Result<Plan>,
) -> Result<&'static str> {
    let parent = path.parent().context("missing config directory")?;
    let name = path.file_name().context("missing config name")?;
    let dir = match confined_directory(parent) {
        Ok(f) => f,
        Err(e) if e.downcast_ref::<Errno>() == Some(&Errno::NOENT) => return Ok("notConfigured"),
        Err(e) => return Err(e),
    };
    let Some(before) = observe(&dir, name)? else {
        return Ok("notConfigured");
    };
    let body = match plan(&before.text)? {
        Plan::Missing => return Ok("notConfigured"),
        Plan::Current => return Ok("unchanged"),
        Plan::Change(_) if !apply => return Ok("wouldRefresh"),
        Plan::Change(s) => s,
    };
    ensure!(
        body.len() <= 1024 * 1024,
        "updated config would exceed size limit"
    );
    let _hold = lock(&dir, name)?;
    let mut staged = stage(&dir, &before, &body)?;
    let pinned = dir.metadata()?;
    let now = confined_directory(parent)?.metadata()?;
    ensure!(
        pinned.dev() == now.dev() && pinned.ino() == now.ino(),
        "config directory changed; retry"
    );
    let final_read = observe(&dir, name)?.context("config disappeared; retry")?;
    ensure!(
        same(&before, &final_read),
        "config changed while preparing edit; retry"
    );
    renameat(&dir, &staged.name, &dir, name)?;
    staged.live = false;
    dir.sync_all()?;
    Ok("refreshed")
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
