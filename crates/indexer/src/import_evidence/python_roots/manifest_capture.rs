//! Fixed configuration capture under the ordinary admitted graph domain.
//! Selected direct module files are read once through a portable no-follow
//! descriptor and compared to their ordinary admission metadata. This is
//! not a mount-bound proof or installed environment/search-order model.
use super::{Manifest, MAX_MANIFEST, MAX_SOURCE};
use crate::corpus::{read_project_leaf, ProjectLeaf};
use anyhow::{ensure, Result};
#[cfg(unix)]
use cap_std::fs::MetadataExt;
use cap_std::fs::{Dir, Metadata};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const LIMIT: u64 = MAX_MANIFEST as u64;
const NAME: &str = "pyproject.toml";
const MAX_ADMITTED: usize = 1024;
#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp {
    dev: u64,
    ino: u64,
    mode: u32,
    links: u64,
    bytes: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}
impl Stamp {
    #[cfg(unix)]
    fn stamp(m: &Metadata) -> Self {
        Self {
            dev: m.dev(),
            ino: m.ino(),
            mode: m.mode(),
            links: m.nlink(),
            bytes: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        }
    }
    #[cfg(unix)]
    fn regular(m: &Metadata, limit: u64) -> Option<Self> {
        (m.is_file() && m.nlink() == 1 && m.len() <= limit).then(|| Self::stamp(m))
    }
    #[cfg(not(unix))]
    fn regular(_: &Metadata, _: u64) -> Option<Self> {
        None
    }
}
fn named(dir: &Dir) -> Option<Stamp> {
    Stamp::regular(&dir.symlink_metadata(NAME).ok()?, LIMIT)
}
// Exact ordinary directory and a few fixed conflicting project markers.
// This is not a census of ambient import hooks or hidden search candidates.
#[cfg(unix)]
fn scope(dir: &Dir, manifest: &Manifest) -> Option<Stamp> {
    let root = manifest.root();
    let named_dir = || {
        let meta = dir.symlink_metadata(root).ok()?;
        meta.is_dir().then(|| Stamp::stamp(&meta))
    };
    let initial = named_dir()?;
    for path in [
        "setup.py".to_owned(),
        "setup.cfg".to_owned(),
        format!("{root}/setup.py"),
        format!("{root}/setup.cfg"),
        format!("{root}/pyproject.toml"),
        format!("{root}/__init__.py"),
        format!("{root}/.git"),
    ] {
        if !matches!(dir.symlink_metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            return None;
        }
    }
    // .pyi is not a native ordinary source language by default. A literal
    // declared module's same-directory stub is a known source-layout rival,
    // even when not admitted. Probe only these <=64 exact names, no body read.
    for module in manifest.modules() {
        let stub = format!("{root}/{module}.pyi");
        if !matches!(dir.symlink_metadata(stub), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            return None;
        }
    }
    (named_dir()? == initial).then_some(initial)
}
#[cfg(not(unix))]
fn scope(_: &Dir, _: &Manifest) -> Option<Stamp> {
    None
}

/// Capture initial metadata before the existing walk; mark only after the
/// existing scanner has admitted the exact regular root name (no case alias).
/// An omitted, unsafe, oversized or changed manifest grants no new proof.
pub(crate) struct Admission {
    initial: Option<Stamp>,
    admitted: bool,
    sources: BTreeMap<String, Stamp>,
    exhausted: bool,
}
impl Admission {
    pub(crate) fn before_walk(dir: &Dir, enabled: bool) -> Self {
        Self {
            initial: enabled.then(|| named(dir)).flatten(),
            admitted: false,
            sources: BTreeMap::new(),
            exhausted: false,
        }
    }
    pub(crate) fn observe_admitted(&mut self, actual_name: &str, metadata: &Metadata) {
        if actual_name == NAME {
            self.admitted =
                self.initial.is_some() && self.initial == Stamp::regular(metadata, LIMIT);
        }
    }
    /// Reuse only already visited, ordinarily admitted direct Python leaves.
    /// No source bytes or names in omitted subtrees are read here.
    pub(crate) fn observe_source(&mut self, path: &str, metadata: &Metadata) {
        if self.initial.is_none()
            || self.exhausted
            || path.split('/').count() != 2
            || !path.ends_with(".py")
        {
            return;
        }
        if self.sources.len() >= MAX_ADMITTED {
            self.exhausted = true;
            self.sources.clear();
            return;
        }
        if let Some(stamp) = Stamp::regular(metadata, MAX_SOURCE as u64) {
            self.sources.insert(path.to_owned(), stamp);
        }
    }
    pub(crate) fn capture(self, dir: &Dir) -> Option<Capture> {
        let expected = self.initial?;
        if self.exhausted || !self.admitted || named(dir).as_ref() != Some(&expected) {
            return None;
        }
        // Existing Unix ProjectLeaf reader: fixed relative name, O_NOFOLLOW,
        // O_NONBLOCK, regular nlink=1, bounded bytes, same opened + named stamps.
        let bytes = read_project_leaf(dir, ProjectLeaf::PyProject, LIMIT, || {}).ok()??;
        if named(dir).as_ref() != Some(&expected) || bytes.len() as u64 != expected.bytes {
            return None;
        }
        let manifest = Manifest::parse(&bytes)?;
        let source_root = scope(dir, &manifest)?;
        let mut sources = BTreeMap::new();
        for name in manifest.modules() {
            let path = manifest.path(name)?;
            sources.insert(path.clone(), self.sources.get(&path)?.clone());
        }
        let capture = Capture {
            expected,
            source_root,
            sources,
            sha256: Sha256::digest(&bytes).into(),
            manifest,
        };
        capture.sources_unchanged(dir).then_some(capture)
    }
}
pub(crate) struct Capture {
    expected: Stamp,
    source_root: Stamp,
    sources: BTreeMap<String, Stamp>,
    sha256: [u8; 32],
    pub(crate) manifest: Manifest,
}
impl Capture {
    pub(crate) fn digest(&self) -> &[u8; 32] {
        &self.sha256
    }
    #[cfg(unix)]
    fn open_root(&self, dir: &Dir) -> Option<Dir> {
        use rustix::fs::{openat, Mode, OFlags};
        let held = Dir::from_std_file(
            openat(
                dir,
                self.manifest.root(),
                OFlags::RDONLY
                    | OFlags::DIRECTORY
                    | OFlags::NOFOLLOW
                    | OFlags::NONBLOCK
                    | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .ok()?
            .into(),
        );
        let actual = held.dir_metadata().ok()?;
        (actual.is_dir() && Stamp::stamp(&actual) == self.source_root).then_some(held)
    }
    #[cfg(unix)]
    fn sources_unchanged(&self, dir: &Dir) -> bool {
        let Some(held) = self.open_root(dir) else {
            return false;
        };
        self.sources.iter().all(|(path, expected)| {
            path.split_once('/')
                .and_then(|(_, leaf)| held.symlink_metadata(leaf).ok())
                .and_then(|m| Stamp::regular(&m, MAX_SOURCE as u64))
                .as_ref()
                == Some(expected)
        }) && scope(dir, &self.manifest).as_ref() == Some(&self.source_root)
    }
    #[cfg(not(unix))]
    fn sources_unchanged(&self, _: &Dir) -> bool {
        false
    }
    /// Same body read that supplies current ordinary extraction; no extra
    /// read on successful proof and no global/suffix fallback. No O_PATH,
    /// /proc or unverified mount-identity equivalence is required for this
    /// explicit packaging source relation within the held checkout.
    #[cfg(unix)]
    pub(crate) fn read(&self, dir: &Dir, path: &str) -> Option<Vec<u8>> {
        use rustix::fs::{openat, Mode, OFlags};
        use std::io::Read;
        let expected = self.sources.get(path)?;
        let (_, leaf) = path.split_once('/')?;
        let held = self.open_root(dir)?;
        let named = || Stamp::regular(&held.symlink_metadata(leaf).ok()?, MAX_SOURCE as u64);
        if named().as_ref() != Some(expected) {
            return None;
        }
        let fd = openat(
            &held,
            leaf,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
        let file = cap_std::fs::File::from_std(fd.into());
        let actual = || Stamp::regular(&file.metadata().ok()?, MAX_SOURCE as u64);
        if actual().as_ref() != Some(expected) {
            return None;
        }
        let mut bytes = Vec::new();
        (&file)
            .take(MAX_SOURCE as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes.len() as u64 == expected.bytes
            && actual().as_ref() == Some(expected)
            && named().as_ref() == Some(expected)
            && self.open_root(dir).is_some())
        .then_some(bytes)
    }
    #[cfg(not(unix))]
    pub(crate) fn read(&self, _: &Dir, _: &str) -> Option<Vec<u8>> {
        None
    }
    /// Existing rank capture pattern: same exact named identity, real bounded
    /// read+digest, and same name again before no-op/publication. No config body
    /// is retained in the product graph. Recheck only the exact selected names,
    /// not arbitrary or runtime search candidates.
    pub(crate) fn recheck(&self, dir: &Dir) -> Result<()> {
        ensure!(
            named(dir).as_ref() == Some(&self.expected),
            "Python packaging declaration identity changed; retry"
        );
        let bytes = read_project_leaf(dir, ProjectLeaf::PyProject, LIMIT, || {})?;
        let current = bytes
            .as_ref()
            .map(|b| -> [u8; 32] { Sha256::digest(b).into() });
        ensure!(
            current == Some(self.sha256)
                && named(dir).as_ref() == Some(&self.expected)
                && self.sources_unchanged(dir),
            "Python packaging declaration changed; retry"
        );
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    const DECL: &[u8] = b"[build-system]\nrequires=['setuptools>=61']\nbuild-backend='setuptools.build_meta'\n[project]\nname='fixture'\nversion='1.0'\n[tool.setuptools]\npackage-dir={''='pkg'}\npy-modules=['foo','bar']\n";
    #[test]
    fn declared_python_manifest_requires_admission_and_unchanged_named_identity() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(NAME);
        fs::write(&p, DECL).unwrap();
        fs::create_dir(t.path().join("pkg")).unwrap();
        fs::write(t.path().join("pkg/foo.py"), "widget=1\n").unwrap();
        fs::write(t.path().join("pkg/bar.py"), "from foo import widget\n").unwrap();
        let dir = Dir::open_ambient_dir(t.path(), cap_std::ambient_authority()).unwrap();
        assert!(Admission::before_walk(&dir, true).capture(&dir).is_none());
        let mut a = Admission::before_walk(&dir, true);
        a.observe_admitted(NAME, &dir.symlink_metadata(NAME).unwrap());
        for path in ["pkg/foo.py", "pkg/bar.py"] {
            a.observe_source(path, &dir.symlink_metadata(path).unwrap());
        }
        let cap = a.capture(&dir).unwrap();
        cap.recheck(&dir).unwrap();
        let replacement = t.path().join("replacement");
        fs::write(&replacement, DECL).unwrap();
        fs::rename(replacement, &p).unwrap();
        assert!(cap.recheck(&dir).is_err());
        let mut a = Admission::before_walk(&dir, true);
        a.observe_admitted(NAME, &dir.symlink_metadata(NAME).unwrap());
        for path in ["pkg/foo.py", "pkg/bar.py"] {
            a.observe_source(path, &dir.symlink_metadata(path).unwrap());
        }
        fs::write(
            &p,
            std::str::from_utf8(DECL).unwrap().replace("'pkg'", "'lib'"),
        )
        .unwrap();
        assert!(a.capture(&dir).is_none());
    }
}
