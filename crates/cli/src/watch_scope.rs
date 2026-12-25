//! Metadata-only hints. No path supplied by a watcher authorizes reading source.
use anyhow::Result;
use std::fs::File;
use std::path::{Component, Path};

#[derive(Debug, PartialEq, Eq)]
pub enum Hint {
    Ignore,
    Full,
    Named,
}
/// These runtime-only components cannot contribute source; unknown paths still invalidate.
pub(super) fn ignored_component(name: &std::ffi::OsStr) -> bool {
    matches!(name.to_str(), Some("target" | "node_modules"))
        || cg_indexer::corpus_analysis::is_runtime_directory(name)
}
pub struct HeldRoot {
    fd: File,
    may_ignore_docs: bool,
}
impl HeldRoot {
    pub fn open(path: &Path, may_ignore_docs: bool) -> Result<Self> {
        #[cfg(unix)]
        {
            use rustix::fs::{open, Mode, OFlags};
            let fd = open(
                path,
                OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW,
                Mode::empty(),
            )?
            .into();
            Ok(Self {
                fd,
                may_ignore_docs,
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (path, may_ignore_docs);
            anyhow::bail!("verified watcher rooting requires Unix")
        }
    }
    pub fn duplicate(&self) -> Result<File> {
        Ok(self.fd.try_clone()?)
    }
    /// Confirm both the descriptor and the current visible name still refer to the
    /// validated checkout. The indexer consumes only the held descriptor.
    #[cfg(unix)]
    pub(crate) fn verify(&self, name: &Path, expected: (u64, u64)) -> Result<()> {
        use std::os::unix::fs::MetadataExt;
        let fd = self.fd.metadata()?;
        let visible = std::fs::symlink_metadata(name)?;
        anyhow::ensure!(
            visible.is_dir()
                && (visible.dev(), visible.ino()) == expected
                && (fd.dev(), fd.ino()) == expected
                && name.canonicalize()? == name,
            "checkout directory identity changed; restart after verifying the new checkout"
        );
        Ok(())
    }
    #[cfg(not(unix))]
    pub(crate) fn verify(&self, _: &Path, _: (u64, u64)) -> Result<()> {
        anyhow::bail!("verified watcher rooting requires Unix")
    }
    pub fn classify(&self, rel: &Path) -> Hint {
        let text = rel.to_str().unwrap_or("");
        if text.is_empty()
            || text.len() > 1024
            || rel.components().count() > 64
            || !rel.components().all(|c| matches!(c, Component::Normal(_)))
        {
            return Hint::Full;
        }
        if rel.components().any(|c| ignored_component(c.as_os_str())) {
            return Hint::Ignore;
        }
        #[cfg(unix)]
        {
            use rustix::fs::{openat, statat, AtFlags, FileType, Mode, OFlags};
            let Ok(mut parent) = self.fd.try_clone() else {
                return Hint::Full;
            };
            let mut pieces = rel.components().peekable();
            while let Some(piece) = pieces.next() {
                let name = piece.as_os_str();
                if pieces.peek().is_some() {
                    let Ok(fd) = openat(
                        &parent,
                        name,
                        OFlags::RDONLY
                            | OFlags::CLOEXEC
                            | OFlags::NOFOLLOW
                            | OFlags::NONBLOCK
                            | OFlags::DIRECTORY,
                        Mode::empty(),
                    ) else {
                        return Hint::Full;
                    };
                    parent = fd.into();
                    continue;
                }
                let Ok(m) = statat(&parent, name, AtFlags::SYMLINK_NOFOLLOW) else {
                    return Hint::Full;
                };
                if FileType::from_raw_mode(m.st_mode) != FileType::RegularFile || m.st_nlink != 1 {
                    return Hint::Full;
                }
                // The built-in indexer doesn't read Markdown; a project extension mapping
                // or an explicit foreign overlay may change that. Unknown files are NOT skipped.
                if self.may_ignore_docs
                    && rel
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
                    && matches!(
                        statat(&self.fd, "spannercg.json", AtFlags::SYMLINK_NOFOLLOW),
                        Err(rustix::io::Errno::NOENT)
                    )
                {
                    return Hint::Ignore;
                }
                if cg_indexer::is_scoped_source_path(text) {
                    return Hint::Named;
                }
            }
        }
        Hint::Full
    }
}
/// Own exactly one backend subscription. Dropping/stopping it is idempotent.
pub struct Subscription<T>(Option<T>);
impl<T> Default for Subscription<T> {
    fn default() -> Self {
        Self(None)
    }
}
impl<T> Subscription<T> {
    pub fn start(&mut self, f: impl FnOnce() -> Result<T>) -> Result<bool> {
        if self.0.is_none() {
            self.0 = Some(f()?)
        }
        Ok(true)
    }
    #[cfg(any(test, feature = "verification-probes"))]
    pub fn get(&self) -> Option<&T> {
        self.0.as_ref()
    }
    pub fn active(&self) -> bool {
        self.0.is_some()
    }
    pub fn stop(&mut self) {
        self.0.take();
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{symlink, MetadataExt},
    };
    #[test]
    fn hints_use_held_directory_metadata_and_only_unconditional_exclusions() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("repo");
        fs::create_dir(&root).unwrap();
        let other = t.path().join("other");
        fs::create_dir(&other).unwrap();
        for p in [
            "source.js",
            "README.md",
            "unknown",
            "type.d.ts",
            "space name.ts",
        ] {
            fs::write(root.join(p), "").unwrap();
        }
        let held = HeldRoot::open(&root, true).unwrap();
        for name in [".spannercg-win", ".spannercg-wsl"] {
            assert_eq!(
                held.classify(&Path::new(name).join("unopened.ts")),
                Hint::Ignore
            );
        }
        fs::create_dir(root.join(".spannercg-notes")).unwrap();
        fs::write(root.join(".spannercg-notes/user.ts"), "").unwrap();
        assert_ne!(
            held.classify(Path::new(".spannercg-notes/user.ts")),
            Hint::Ignore
        );
        assert_eq!(held.classify(Path::new("source.js")), Hint::Named);
        assert_eq!(held.classify(Path::new("README.md")), Hint::Ignore);
        assert_eq!(
            HeldRoot::open(&root, false)
                .unwrap()
                .classify(Path::new("README.md")),
            Hint::Full
        );
        fs::write(root.join("spannercg.json"), "{}").unwrap();
        assert_eq!(held.classify(Path::new("README.md")), Hint::Full);
        fs::create_dir(root.join("dir.ts")).unwrap();
        fs::write(other.join("outside.js"), "").unwrap();
        symlink(&other, root.join("link")).unwrap();
        symlink(other.join("outside.js"), root.join("link.js")).unwrap();
        fs::hard_link(other.join("outside.js"), root.join("hard.js")).unwrap();
        for p in [
            "unknown",
            "type.d.ts",
            "space name.ts",
            "missing.js",
            "dir.ts",
            "link/outside.js",
            "link.js",
            "hard.js",
            "../outside.js",
            "/etc/passwd",
            "",
        ] {
            assert_eq!(held.classify(Path::new(p)), Hint::Full, "{p}");
        }
        assert_eq!(
            held.classify(Path::new("target/irrelevant.ts")),
            Hint::Ignore
        );
    }
    #[test]
    fn old_descriptor_and_new_descriptor_cannot_certify_a_replaced_or_symlinked_checkout() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        let original = root.metadata().unwrap();
        let expected = (original.dev(), original.ino());
        let held = HeldRoot::open(&root, true).unwrap();
        held.verify(&root, expected).unwrap();
        let saved = t.path().join("saved");
        fs::rename(&root, &saved).unwrap();
        fs::create_dir(&root).unwrap();
        let replacement = HeldRoot::open(&root, true).unwrap();
        assert!(held.verify(&root, expected).is_err());
        assert!(replacement.verify(&root, expected).is_err());
        fs::write(root.join("new.js"), "").unwrap();
        assert_eq!(held.classify(Path::new("new.js")), Hint::Full);
        fs::remove_dir_all(&root).unwrap();
        symlink(&saved, &root).unwrap();
        assert!(held.verify(&root, expected).is_err());
        assert!(HeldRoot::open(&root, true).is_err());
    }
    #[test]
    fn subscription_owns_exactly_one_successfully_created_resource() {
        use std::{cell::Cell, rc::Rc};
        struct Resource(Rc<Cell<usize>>);
        impl Drop for Resource {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let drops = Rc::new(Cell::new(0));
        let mut s = Subscription::<Resource>::default();
        assert!(s.start(|| anyhow::bail!("unavailable")).is_err());
        assert!(!s.active());
        s.start(|| Ok(Resource(drops.clone()))).unwrap();
        s.start(|| panic!("double allocation")).unwrap();
        assert!(s.get().is_some());
        s.stop();
        s.stop();
        assert_eq!(drops.get(), 1);
        s.start(|| Ok(Resource(drops.clone()))).unwrap();
        drop(s);
        assert_eq!(drops.get(), 2);
    }
}
