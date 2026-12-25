//! Hold the selected directory; open the leaf and its cooperative lock relative to it.
use super::{
    super::{
        discovery::{confined_directory, LEGACY, UNIFIED},
        json_edit,
        profile::Report,
        read_regular, Client, Edit,
    },
    Plan,
};
use anyhow::{bail, ensure, Context, Result};
use rustix::fs::{linkat, openat, renameat, statat, unlinkat, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::{
    ffi::{OsStr, OsString},
    fs::{File, Permissions},
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone)]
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
    // Holding the created descriptor prevents inode reuse while this guard exists.
    file: File,
    dev: u64,
    ino: u64,
    live: bool,
}
impl Staged<'_> {
    fn still_owned(&self) -> bool {
        statat(self.dir, &self.name, AtFlags::SYMLINK_NOFOLLOW).is_ok_and(|md| {
            FileType::from_raw_mode(md.st_mode) == FileType::RegularFile
                && md.st_dev as u64 == self.dev
                && md.st_ino as u64 == self.ino
        })
    }
}
impl Drop for Staged<'_> {
    fn drop(&mut self) {
        // Do not unlink a replacement we detected at the temporary pathname.
        // Like publication, this is a final observation, not an atomic CAS.
        if self.live && self.still_owned() {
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
        let identity = f.metadata()?;
        let mut staged = Staged {
            dir,
            name,
            file: f,
            dev: identity.dev(),
            ino: identity.ino(),
            live: true,
        };
        let f = &mut staged.file;
        if let Some(owner) = owner {
            ensure!(
                owner.gid == f.metadata()?.gid(),
                "replacement would change config group; unmodified"
            );
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        ensure!(
            rustix::fs::flistxattr_query(&*f)? == 0,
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
    ensure!(staged.still_owned(), "staged archive ignore changed");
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
    ensure!(staged.still_owned(), "staged config changed; retry");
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
// The Antigravity pair is deliberately fixed, not a generic transaction API.
// Its two config leaves retain the same one-file publication discipline above.
const CONFIG_NAME: &str = "mcp_config.json";
const MARKER_NAME: &str = ".migrated";

fn held_profile_parent(root: &File, relative: &str) -> Result<Option<File>> {
    directory_id(root)?;
    let mut at = root.try_clone()?;
    for component in Path::new(relative)
        .parent()
        .context("missing profile parent")?
        .iter()
    {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        at = match openat(&at, component, flags, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(Errno::NOENT) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        directory_id(&at)?;
    }
    Ok(Some(at))
}

fn directory_id(file: &File) -> Result<(u64, u64)> {
    let md = file.metadata()?;
    ensure!(
        md.is_dir() && md.uid() == unsafe { libc::geteuid() } && md.mode() & 0o7022 == 0,
        "invalid profile directory ownership or permissions"
    );
    Ok((md.dev(), md.ino()))
}

#[derive(PartialEq, Eq)]
struct Marker {
    dev: u64,
    ino: u64,
    mode: u32,
    gid: u32,
    len: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}
fn marker(parent: Option<&File>) -> Result<Option<Marker>> {
    let Some(parent) = parent else {
        return Ok(None);
    };
    let fd = match openat(
        parent,
        MARKER_NAME,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let file = File::from(fd);
    let md = file.metadata()?;
    ensure!(
        md.is_file()
            && md.nlink() == 1
            && md.uid() == unsafe { libc::geteuid() }
            && md.mode() & 0o7022 == 0
            && md.len() <= 1024 * 1024,
        "invalid profile marker"
    );
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    ensure!(
        rustix::fs::flistxattr_query(&file)? == 0,
        "invalid profile marker attributes"
    );
    Ok(Some(Marker {
        dev: md.dev(),
        ino: md.ino(),
        mode: md.mode(),
        gid: md.gid(),
        len: md.len(),
        mtime: (md.mtime(), md.mtime_nsec()),
        ctime: (md.ctime(), md.ctime_nsec()),
    }))
}

fn observe_profile(dir: &File, name: &OsStr) -> Result<Option<Observed>> {
    let observed = observe(dir, name)?;
    ensure!(
        observed.as_ref().is_none_or(|v| v.mode.mode() & 0o022 == 0),
        "profile config is writable by other users"
    );
    Ok(observed)
}

struct ProfileSnapshot {
    root: File,
    parents: [Option<File>; 2],
    files: [Option<Observed>; 2],
    marker: Option<Marker>,
}
impl ProfileSnapshot {
    fn capture(path: &Path) -> Result<Self> {
        let root = confined_directory(path)?;
        let parents = [
            held_profile_parent(&root, LEGACY)?,
            held_profile_parent(&root, UNIFIED)?,
        ];
        if let [Some(a), Some(b)] = &parents {
            ensure!(
                directory_id(a)? != directory_id(b)?,
                "aliased profile directories"
            );
        }
        let name = OsStr::new(CONFIG_NAME);
        let file = |i: usize| {
            parents[i]
                .as_ref()
                .map(|p| observe_profile(p, name))
                .transpose()
                .map(Option::flatten)
        };
        let files = [file(0)?, file(1)?];
        if let [Some(a), Some(b)] = &files {
            ensure!((a.dev, a.ino) != (b.dev, b.ino), "aliased profiles");
        }
        let marker = marker(parents[1].as_ref())?;
        Ok(Self {
            root,
            parents,
            files,
            marker,
        })
    }
    fn preferred(&self) -> usize {
        if self.marker.is_some() || self.files[1].is_some() {
            1
        } else {
            0
        }
    }
    fn recheck(&self, path: &Path, expected: &[Option<Observed>; 2]) -> Result<()> {
        let current = Self::capture(path)?;
        ensure!(
            directory_id(&self.root)? == directory_id(&current.root)?
                && self.marker == current.marker,
            "profile root or marker changed"
        );
        for i in 0..2 {
            let parent_id = |p: &Option<File>| p.as_ref().map(directory_id).transpose();
            ensure!(
                parent_id(&self.parents[i])? == parent_id(&current.parents[i])?,
                "profile parent changed"
            );
            ensure!(
                match (&expected[i], &current.files[i]) {
                    (Some(a), Some(b)) => same(a, b),
                    (None, None) => true,
                    _ => false,
                },
                "profile config changed"
            );
        }
        Ok(())
    }
    fn confirm_written(&self, path: &Path, i: usize, expected: &Observed) -> Result<()> {
        let current_root = confined_directory(path)?;
        ensure!(
            directory_id(&self.root)? == directory_id(&current_root)?,
            "profile root changed"
        );
        let relative = [LEGACY, UNIFIED][i];
        let parent =
            held_profile_parent(&current_root, relative)?.context("profile parent missing")?;
        let held = self.parents[i].as_ref().context("missing held parent")?;
        ensure!(
            directory_id(held)? == directory_id(&parent)?,
            "profile parent changed"
        );
        let actual = observe_profile(&parent, OsStr::new(CONFIG_NAME))?
            .context("published profile missing")?;
        ensure!(same(expected, &actual), "published profile changed");
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProfilePhase {
    AfterLocks,
    BeforeWrite(usize),
    AfterPublish(usize),
}

pub(in crate::lifecycle::config) fn reconcile_antigravity(
    root: &Path,
    exe: &str,
    args: &[String],
    install: bool,
    apply: bool,
    report: &mut Report,
) {
    reconcile_profile(root, exe, args, install, apply, report, |_| Ok(()));
}

fn reconcile_profile(
    root: &Path,
    exe: &str,
    args: &[String],
    install: bool,
    apply: bool,
    report: &mut Report,
    mut fault: impl FnMut(ProfilePhase) -> Result<()>,
) {
    let Ok(snapshot) = ProfileSnapshot::capture(root) else {
        return;
    };
    let preferred = snapshot.preferred();
    report.preferred = Some(preferred);
    let mut bodies: [Option<String>; 2] = [None, None];
    for (i, body) in bodies.iter_mut().enumerate() {
        let add = install && i == preferred;
        let Some(text) = snapshot.files[i]
            .as_ref()
            .map(|f| f.text.as_str())
            .or(add.then_some("{}"))
        else {
            report.locations[i].status = "missing";
            continue;
        };
        match json_edit(text, Client::Antigravity, exe, args, add) {
            Ok(Edit::Same) => report.locations[i].status = "unchanged",
            Ok(Edit::Changed(next)) if next.len() <= 1024 * 1024 => {
                *body = Some(next);
                report.change_needed = true;
                report.locations[i].action = if add { "install" } else { "remove" };
                report.locations[i].status = if apply {
                    "notAttempted"
                } else if add {
                    "wouldInstall"
                } else {
                    "wouldRemove"
                };
            }
            _ => {
                report.fail(i, "ownershipConflictOrInvalid", false);
                return;
            }
        }
    }
    if install && snapshot.parents[preferred].is_none() {
        report.status = "needsPrepare";
        report.reason = Some("preferredParentMissing");
        return;
    }
    if !apply || !report.change_needed {
        report.complete();
        return;
    }

    // Both extant parents participate even if one leaf is missing or unchanged.
    // Legacy precedes unified lexically; publication order is independent.
    let name = OsStr::new(CONFIG_NAME);
    let mut locks = Vec::new();
    for (i, parent) in snapshot.parents.iter().enumerate() {
        if let Some(parent) = parent {
            match lock(parent, name) {
                Ok(held) => locks.push(held),
                Err(_) => {
                    report.fail(i, "writerLockUnavailable", false);
                    return;
                }
            }
        }
    }
    let mut expected = snapshot.files.clone();
    if fault(ProfilePhase::AfterLocks).is_err() || snapshot.recheck(root, &expected).is_err() {
        report.fail(preferred, "preflightChanged", false);
        return;
    }
    let mut staged = [None, None];
    let mut replacement: [Option<Observed>; 2] = [None, None];
    for i in 0..2 {
        let Some(body) = &bodies[i] else { continue };
        let Some(parent) = snapshot.parents[i].as_ref() else {
            report.fail(i, "parentMissing", false);
            return;
        };
        let Ok(next) = stage(parent, expected[i].as_ref(), body) else {
            report.fail(i, "stagingFailed", false);
            return;
        };
        let Ok(Some(observation)) = observe_profile(parent, &next.name) else {
            report.fail(i, "stagingFailed", false);
            return;
        };
        if observation.text != *body || (observation.dev, observation.ino) != (next.dev, next.ino) {
            report.fail(i, "stagingChanged", false);
            return;
        }
        replacement[i] = Some(observation);
        staged[i] = Some(next);
    }
    let order = if install {
        [preferred, 1 - preferred]
    } else {
        [0, 1]
    };
    for i in order {
        let Some(next) = staged[i].as_mut() else {
            continue;
        };
        if fault(ProfilePhase::BeforeWrite(i)).is_err()
            || snapshot.recheck(root, &expected).is_err()
        {
            report.fail(i, "preflightChanged", false);
            return;
        }
        // Validate the held staged inode/content immediately before publication.
        if !next.still_owned()
            || !matches!(observe_profile(next.dir, &next.name), Ok(Some(now)) if replacement[i].as_ref().is_some_and(|r| same(r, &now)))
        {
            report.fail(i, "stagingChanged", false);
            return;
        }
        if expected[i].is_some() {
            if renameat(next.dir, &next.name, next.dir, name).is_err() {
                report.fail(i, "publicationFailed", false);
                return;
            }
            next.live = false;
            report.locations[i].written = true;
        } else {
            if linkat(next.dir, &next.name, next.dir, name, AtFlags::empty()).is_err() {
                report.fail(i, "publicationFailed", false);
                return;
            }
            report.locations[i].written = true;
            if unlinkat(next.dir, &next.name, AtFlags::empty()).is_err() {
                report.fail(i, "publicationCleanupFailed", true);
                return;
            }
            next.live = false;
        }
        if fault(ProfilePhase::AfterPublish(i)).is_err() || next.dir.sync_all().is_err() {
            report.fail(i, "durabilityUncertain", true);
            return;
        }
        let Some(published) = replacement[i].take() else {
            report.fail(i, "publicationObservationUncertain", true);
            return;
        };
        if snapshot.confirm_written(root, i, &published).is_err() {
            report.fail(i, "publicationObservationUncertain", true);
            return;
        }
        expected[i] = Some(published);
        report.locations[i].status = "succeeded";
    }
    report.complete();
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
    const PROFILE_EXE: &str = "/owned/codeweave";
    fn profile_args() -> Vec<String> {
        [
            "--db",
            "/owned/graph.sqlite3",
            "--repo",
            "r",
            "serve",
            "--mcp",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    }
    fn profile_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
        let (temp, root) = dir();
        for rel in [LEGACY, UNIFIED] {
            fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        }
        (temp, root)
    }
    fn matching_profile() -> String {
        serde_json::json!({"mcpServers":{
            "codeweave":{"command":PROFILE_EXE,"args":profile_args()},
            "other":{"disabled":true,"env":{"secret":"NOT_REPORTED"}}
        }})
        .to_string()
    }
    fn migration_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
        let (temp, root) = profile_fixture();
        fs::write(root.join(LEGACY), matching_profile()).unwrap();
        fs::write(root.join(".gemini/config/.migrated"), "").unwrap();
        (temp, root)
    }
    fn profile_run(
        root: &Path,
        install: bool,
        fault: impl FnMut(ProfilePhase) -> Result<()>,
    ) -> Report {
        let mut report = Report::new(install, true);
        reconcile_profile(
            root,
            PROFILE_EXE,
            &profile_args(),
            install,
            true,
            &mut report,
            fault,
        );
        report
    }
    fn has_owned(path: &Path) -> bool {
        let value: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        value["mcpServers"].get("codeweave").is_some()
    }

    #[test]
    fn profile_pair_conflict_blocks_every_publication() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        fs::write(
            &new,
            r#"{"mcpServers":{"codeweave":{"env":{"secret":"CONFLICT_SENTINEL"}}}}"#,
        )
        .unwrap();
        let before = fs::read(&old).unwrap();
        let ino = fs::metadata(&old).unwrap().ino();
        let new_before = fs::read(&new).unwrap();
        let report = profile_run(&root, true, |_| {
            panic!("initial conflict must not acquire locks")
        });
        assert_eq!(report.status, "blocked");
        assert_eq!(report.reason, Some("ownershipConflictOrInvalid"));
        assert_eq!(fs::read(&old).unwrap(), before);
        assert_eq!(fs::metadata(&old).unwrap().ino(), ino);
        assert_eq!(fs::read(&new).unwrap(), new_before);
        for path in [old, new] {
            assert!(!path
                .parent()
                .unwrap()
                .join("mcp_config.json.codeweave.lock")
                .exists());
        }
    }

    #[test]
    fn profile_pair_rechecks_marker_and_leaf_identity_before_publish() {
        for marker_change in [true, false] {
            let (_temp, root) = migration_fixture();
            let old = root.join(LEGACY);
            let new = root.join(UNIFIED);
            let old_bytes = fs::read(&old).unwrap();
            let marker = root.join(".gemini/config/.migrated");
            let report = profile_run(&root, true, |phase| {
                if phase == ProfilePhase::BeforeWrite(1) {
                    let target = if marker_change { &marker } else { &old };
                    let bytes = fs::read(target).unwrap();
                    fs::rename(target, target.with_extension("former")).unwrap();
                    fs::write(target, bytes).unwrap();
                }
                Ok(())
            });
            assert_eq!(report.status, "blocked");
            assert!(!new.exists());
            assert_eq!(fs::read(&old).unwrap(), old_bytes);
        }
    }

    #[test]
    fn profile_pair_second_publish_failure_reports_partial_and_reconcile() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        let old_bytes = fs::read(&old).unwrap();
        let report = profile_run(&root, true, |phase| {
            if phase == ProfilePhase::BeforeWrite(0) {
                bail!("synthetic second-write refusal")
            }
            Ok(())
        });
        assert_eq!(report.status, "partial");
        assert_eq!(report.locations[1].status, "succeeded");
        assert_eq!(report.locations[0].status, "failed");
        assert!(has_owned(&new));
        assert_eq!(fs::read(&old).unwrap(), old_bytes);
        let report = profile_run(&root, true, |_| Ok(()));
        assert_eq!(report.status, "complete");
        assert!(has_owned(&new));
        assert!(!has_owned(&old));
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&old).unwrap()).unwrap();
        assert_eq!(value["mcpServers"]["other"]["disabled"], true);
        assert_eq!(
            value["mcpServers"]["other"]["env"]["secret"],
            "NOT_REPORTED"
        );
    }

    #[test]
    fn profile_pair_sync_failure_reports_write_uncertain() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        let report = profile_run(&root, true, |phase| {
            if phase == ProfilePhase::AfterPublish(1) {
                bail!("synthetic sync failure")
            }
            Ok(())
        });
        assert_eq!(report.status, "writeUncertain");
        assert!(report.locations[1].written);
        assert_eq!(report.locations[1].status, "writeUncertain");
        assert_eq!(report.locations[0].status, "notAttempted");
        assert!(has_owned(&old) && has_owned(&new));
    }

    #[test]
    fn profile_pair_replaced_parent_or_aliased_leaf_fails_closed() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        let old_bytes = fs::read(&old).unwrap();
        let parent = new.parent().unwrap();
        let other = root.join("other");
        let moved = root.join("moved");
        fs::create_dir(&other).unwrap();
        let report = profile_run(&root, true, |phase| {
            if phase == ProfilePhase::AfterLocks {
                fs::rename(parent, &moved).unwrap();
                symlink(&other, parent).unwrap();
            }
            Ok(())
        });
        assert_eq!(report.status, "blocked");
        assert!(!other.join(CONFIG_NAME).exists());
        assert_eq!(fs::read(&old).unwrap(), old_bytes);
        fs::remove_file(parent).unwrap();
        fs::rename(moved, parent).unwrap();
        fs::hard_link(&old, &new).unwrap();
        let report = profile_run(&root, false, |_| {
            panic!("linked leaves must not obtain locks")
        });
        assert_eq!(report.status, "blocked");
        assert_eq!(fs::read(&old).unwrap(), old_bytes);
        assert_eq!(fs::read(&new).unwrap(), old_bytes);
    }

    #[test]
    fn profile_pair_unsafe_directories_are_blocked_before_locks() {
        for (relative, mode) in [
            ("", 0o777),
            (".gemini", 0o775),
            (".gemini/antigravity", 0o777),
            (".gemini/config", 0o775),
        ] {
            let (_temp, root) = migration_fixture();
            let old = root.join(LEGACY);
            let new = root.join(UNIFIED);
            let before = fs::read(&old).unwrap();
            let target = root.join(relative);
            let permissions = fs::metadata(&target).unwrap().permissions();
            fs::set_permissions(&target, fs::Permissions::from_mode(mode)).unwrap();
            let report = profile_run(&root, true, |_| {
                panic!("unsafe directory must not acquire locks")
            });
            fs::set_permissions(&target, permissions).unwrap();
            assert_eq!(report.status, "blocked", "{relative}");
            assert_eq!(fs::read(&old).unwrap(), before);
            assert!(!new.exists());
            for path in [old, new] {
                assert!(!path
                    .parent()
                    .unwrap()
                    .join("mcp_config.json.codeweave.lock")
                    .exists());
            }
        }
    }

    #[test]
    fn profile_pair_unsafe_config_and_marker_modes_block_before_locks() {
        for (relative, mode) in [
            (LEGACY, 0o666),
            (UNIFIED, 0o664),
            (".gemini/config/.migrated", 0o666),
        ] {
            let (_temp, root) = migration_fixture();
            let old = root.join(LEGACY);
            let new = root.join(UNIFIED);
            fs::write(&new, "{}").unwrap();
            let before = [fs::read(&old).unwrap(), fs::read(&new).unwrap()];
            fs::set_permissions(root.join(relative), fs::Permissions::from_mode(mode)).unwrap();
            let report = profile_run(&root, true, |_| {
                panic!("unsafe file must not acquire locks")
            });
            assert_eq!(report.status, "blocked", "{relative}");
            assert_eq!([fs::read(&old).unwrap(), fs::read(&new).unwrap()], before);
            for path in [old, new] {
                assert!(!path
                    .parent()
                    .unwrap()
                    .join("mcp_config.json.codeweave.lock")
                    .exists());
            }
        }
    }

    #[test]
    fn profile_pair_rechecks_directory_permissions_before_publish() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        let before = fs::read(&old).unwrap();
        let gemini = root.join(".gemini");
        let permissions = fs::metadata(&gemini).unwrap().permissions();
        let report = profile_run(&root, true, |phase| {
            if phase == ProfilePhase::BeforeWrite(1) {
                fs::set_permissions(&gemini, fs::Permissions::from_mode(0o777)).unwrap();
            }
            Ok(())
        });
        fs::set_permissions(&gemini, permissions).unwrap();
        assert_eq!(report.status, "blocked");
        assert!(!new.exists());
        assert_eq!(fs::read(&old).unwrap(), before);
    }

    #[test]
    fn profile_pair_replaced_stage_path_preserves_foreign_file() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        let before = fs::read(&old).unwrap();
        let mut foreign = None;
        let report = profile_run(&root, true, |phase| {
            if phase == ProfilePhase::BeforeWrite(1) {
                let mut entries = fs::read_dir(new.parent().unwrap())
                    .unwrap()
                    .flatten()
                    .filter(|e| {
                        e.file_name()
                            .to_string_lossy()
                            .starts_with(".codeweave-refresh-")
                    });
                let entry = entries.next().unwrap();
                assert!(entries.next().is_none());
                let path = entry.path();
                fs::rename(&path, path.with_extension("former")).unwrap();
                fs::write(&path, "FOREIGN_FILE_DO_NOT_REMOVE").unwrap();
                foreign = Some(path);
            }
            Ok(())
        });
        assert_eq!(report.status, "blocked");
        assert_eq!(report.reason, Some("stagingChanged"));
        assert_eq!(
            fs::read_to_string(foreign.unwrap()).unwrap(),
            "FOREIGN_FILE_DO_NOT_REMOVE"
        );
        assert!(!new.exists());
        assert_eq!(fs::read(&old).unwrap(), before);
    }

    #[test]
    fn profile_pair_competing_lock_refuses_all_config_writes() {
        let (_temp, root) = migration_fixture();
        let old = root.join(LEGACY);
        let new = root.join(UNIFIED);
        let before = fs::read(&old).unwrap();
        let parent = File::open(old.parent().unwrap()).unwrap();
        let _lock = lock(&parent, OsStr::new(CONFIG_NAME)).unwrap();
        let report = profile_run(&root, true, |_| panic!("held lock must fail first"));
        assert_eq!(report.status, "blocked");
        assert_eq!(report.reason, Some("writerLockUnavailable"));
        assert_eq!(fs::read(&old).unwrap(), before);
        assert!(!new.exists());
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
