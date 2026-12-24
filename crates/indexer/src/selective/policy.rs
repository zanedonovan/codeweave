//! An auditable first scoped profile: no private ignore or resolver policy to replay.
//! Opens are relative to the already-authorized checkout descriptor; never enumerate a directory.
use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;

pub(super) fn canonical_components(s: &str) -> Result<()> {
    ensure!(
        s.len() <= 4096
            && !s.is_empty()
            && s.split('/').count() <= 64
            && s.split('/').all(|c| !c.is_empty()
                && !c.starts_with('.')
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))),
        "noncanonical or unsupported scoped file path"
    );
    Ok(())
}
pub(super) fn path(s: &str) -> Result<()> {
    canonical_components(s)?;
    ensure!(
        (s.ends_with(".ts") && !s.ends_with(".d.ts")) || s.ends_with(".js"),
        "scope supports plain .ts and .js source only"
    );
    let mut parent = std::path::PathBuf::new();
    for piece in s.split('/').take(s.split('/').count() - 1) {
        ensure!(
            !crate::corpus::hard_scope_dir(&parent, piece),
            "excluded directory is not a scoped source"
        );
        parent.push(piece)
    }
    Ok(())
}
// These additional metadata samples are only for automatic watcher batches.
// Exceeding any budget requests an ordinary full reconciliation.
const MAX_WATCH_NAMES: usize = 16_384;
const MAX_WATCH_NAME_BYTES: usize = 4 * 1024 * 1024;
const MAX_WATCH_COMPONENTS: usize = 65_536;
fn watch_names<'a>(
    observed: &'a BTreeSet<String>,
    selected: &BTreeSet<String>,
) -> Result<Vec<&'a str>> {
    let (mut bytes, mut components) = (0usize, 0usize);
    let mut names = Vec::new();
    for p in observed.iter().filter(|p| !selected.contains(*p)) {
        path(p)?;
        bytes += p.len();
        components += p.split('/').count();
        ensure!(
            names.len() < MAX_WATCH_NAMES
                && bytes <= MAX_WATCH_NAME_BYTES
                && components <= MAX_WATCH_COMPONENTS,
            super::FullScopeRequired("watcher source metadata budget exceeded")
        );
        names.push(p.as_str());
    }
    Ok(names)
}
#[cfg(unix)]
mod sys {
    use super::*;
    use rustix::fs::{openat, statat, AtFlags, FileType, Mode, OFlags};
    use rustix::io::Errno;
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    fn component(dir: &File, name: &str, directory: bool) -> Result<Option<File>> {
        let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        if directory {
            flags |= OFlags::DIRECTORY
        }
        match openat(dir, name, flags, Mode::empty()) {
            Ok(fd) => Ok(Some(fd.into())),
            Err(Errno::NOENT) => Ok(None),
            Err(e) => {
                Err(e).with_context(|| format!("unsafe or unreadable scoped component: {name}"))
            }
        }
    }
    fn parent(root: &File, name: &str) -> Result<Option<File>> {
        let mut dir = root.try_clone()?;
        for part in name.split('/').filter(|p| !p.is_empty()) {
            let Some(child) = component(&dir, part, true)? else {
                return Ok(None);
            };
            dir = child;
        }
        Ok(Some(dir))
    }
    fn absent(dir: &File, name: &str) -> Result<bool> {
        match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(false),
            Err(Errno::NOENT) => Ok(true),
            Err(e) => Err(e.into()),
        }
    }
    pub(super) fn verify_watch_root(root: &File, name: &Path) -> Result<()> {
        let held = root.metadata()?;
        let visible = std::fs::symlink_metadata(name)?;
        ensure!(
            held.is_dir()
                && visible.is_dir()
                && (held.dev(), held.ino()) == (visible.dev(), visible.ino())
                && name.canonicalize()? == name,
            "watcher checkout identity changed during metadata sample"
        );
        Ok(())
    }
    pub(super) fn watch_ready(root: &File, names: &[&str]) -> Result<()> {
        // A safe reason to reconcile must not mask a later unsafe metadata error.
        let mut needs_full = None;
        for name in names {
            let (p, file) = name.rsplit_once('/').unwrap_or(("", name));
            let Some(dir) = parent(root, p)? else {
                needs_full.get_or_insert("previously indexed watcher source parent is absent");
                continue;
            };
            let m = match statat(&dir, file, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(m) => m,
                Err(Errno::NOENT) => {
                    needs_full.get_or_insert("previously indexed watcher source is absent");
                    continue;
                }
                Err(e) => return Err(e).context("cannot sample published watcher source metadata"),
            };
            ensure!(
                FileType::from_raw_mode(m.st_mode) == FileType::RegularFile && m.st_nlink > 0,
                "unsafe published watcher source metadata"
            );
            if m.st_nlink != 1 {
                needs_full.get_or_insert("aliased previously indexed watcher source");
            }
        }
        if let Some(reason) = needs_full {
            return Err(super::super::FullScopeRequired(reason).into());
        }
        Ok(())
    }
    pub(super) fn ready(root: &File, files: &BTreeSet<String>) -> Result<bool> {
        // Selection/routing policy is explicitly out-of-scope rather than guessing what changed.
        let mut dirs = BTreeSet::from([String::new()]);
        for p in files {
            if path(p).is_err() {
                return Ok(false);
            }
            for d in Path::new(p).ancestors().skip(1) {
                dirs.insert(d.to_str().context("non-UTF8 directory")?.into());
            }
        }
        for d in dirs {
            let Some(handle) = parent(root, &d)? else {
                continue;
            };
            let names = if d.is_empty() {
                &[
                    ".ignore",
                    ".gitignore",
                    "spannercg.json",
                    "tsconfig.json",
                    "jsconfig.json",
                    "package.json",
                    "go.mod",
                    "oh-package.json5",
                    "pnpm-workspace.yaml",
                ][..]
            } else {
                &[
                    ".ignore",
                    ".gitignore",
                    ".git",
                    "package.json",
                    "go.mod",
                    "oh-package.json5",
                    "jsconfig.json",
                    "tsconfig.json",
                ][..]
            };
            for c in names {
                if !absent(&handle, c)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    pub(super) fn read(root: &File, name: &str) -> Result<Option<String>> {
        path(name)?;
        let (p, file) = name.rsplit_once('/').unwrap_or(("", name));
        let Some(dir) = parent(root, p)? else {
            return Ok(None);
        };
        let Some(f) = component(&dir, file, false)? else {
            return Ok(None);
        };
        let meta = f.metadata()?;
        ensure!(
            meta.is_file() && meta.nlink() == 1 && meta.len() <= crate::corpus::SOURCE_LIMIT,
            "scoped source not a bounded regular file"
        );
        let mut b = vec![];
        f.take(crate::corpus::SOURCE_LIMIT + 1)
            .read_to_end(&mut b)?;
        ensure!(
            b.len() as u64 <= crate::corpus::SOURCE_LIMIT,
            "scoped source grew above size limit"
        );
        Ok(Some(
            crate::changes::accepted_text(b).context("binary source requires full sync")?,
        ))
    }
}
/// No file body is opened; the ordinary held-directory source policy is unchanged.
pub(super) fn watch_ready(
    root: &File,
    checkout_name: &Path,
    observed: &BTreeSet<String>,
    selected: &BTreeSet<String>,
) -> Result<()> {
    let names = watch_names(observed, selected)?;
    #[cfg(unix)]
    {
        sys::verify_watch_root(root, checkout_name)?;
        let result = sys::watch_ready(root, &names);
        // Even a typed full requirement is not authority to use a replaced root.
        sys::verify_watch_root(root, checkout_name)?;
        result
    }
    #[cfg(not(unix))]
    {
        let _ = (root, checkout_name, names);
        Err(super::FullScopeRequired("watcher metadata inspection unavailable").into())
    }
}
pub(super) fn ready(root: &File, paths: &BTreeSet<String>) -> Result<bool> {
    #[cfg(unix)]
    {
        sys::ready(root, paths)
    }
    #[cfg(not(unix))]
    {
        let _ = (root, paths);
        Ok(false)
    }
}
pub(super) fn read(root: &File, path: &str) -> Result<Option<String>> {
    #[cfg(unix)]
    {
        sys::read(root, path)
    }
    #[cfg(not(unix))]
    {
        let _ = (root, path);
        anyhow::bail!("verified scoped checkout unsupported on this platform")
    }
}

#[cfg(test)]
mod watch_tests {
    use super::*;
    use crate::FullScopeRequired;

    #[test]
    fn watch_metadata_budget_is_preflighted_for_each_bounded_dimension() -> Result<()> {
        let mut count: BTreeSet<_> = (0..MAX_WATCH_NAMES)
            .map(|i| format!("p{i:05}.ts"))
            .collect();
        let none = BTreeSet::new();
        assert_eq!(watch_names(&count, &none)?.len(), MAX_WATCH_NAMES);
        count.insert("zz.ts".into());
        let err = watch_names(&count, &none).unwrap_err();
        assert!(err.is::<FullScopeRequired>() && err.to_string().contains("budget"));
        assert_eq!(
            watch_names(&count, &BTreeSet::from(["zz.ts".into()]))?.len(),
            MAX_WATCH_NAMES
        );
        // Legal ordinary names, with each component below the native name limit.
        let long_parent = format!("{}/", "a".repeat(200)).repeat(9);
        let bytes: BTreeSet<_> = (0..2400)
            .map(|i| format!("{long_parent}p{i:05}.ts"))
            .collect();
        assert!(bytes.len() < MAX_WATCH_NAMES);
        assert!(bytes.iter().map(|p| p.split('/').count()).sum::<usize>() < MAX_WATCH_COMPONENTS);
        assert!(bytes.iter().map(String::len).sum::<usize>() > MAX_WATCH_NAME_BYTES);
        assert!(watch_names(&bytes, &none)
            .unwrap_err()
            .is::<FullScopeRequired>());
        let deep_parent = "a/".repeat(63);
        let components: BTreeSet<_> = (0..1025)
            .map(|i| format!("{deep_parent}p{i:05}.ts"))
            .collect();
        assert!(components.iter().map(String::len).sum::<usize>() < MAX_WATCH_NAME_BYTES);
        assert_eq!(
            watch_names(
                &components,
                &BTreeSet::from([format!("{deep_parent}p01024.ts")])
            )?
            .len(),
            1024
        );
        assert!(watch_names(&components, &none)
            .unwrap_err()
            .is::<FullScopeRequired>());
        assert!(
            !watch_names(&BTreeSet::from(["../outside.ts".into()]), &none)
                .unwrap_err()
                .is::<FullScopeRequired>()
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn aliased_or_absent_name_never_masks_an_unsafe_leaf_in_either_order() -> Result<()> {
        use std::{fs, os::unix::fs::symlink};
        let t = tempfile::tempdir()?;
        let root = t.path().join("checkout");
        fs::create_dir(&root)?;
        let root = root.canonicalize()?;
        let fd = File::open(&root)?;
        let a = root.join("a.ts");
        let z = root.join("z.ts");
        let other = t.path().join("outside.ts");
        let link = t.path().join("alias.ts");
        fs::write(&other, "outside")?;
        let names = BTreeSet::from(["a.ts".into(), "z.ts".into()]);
        let none = BTreeSet::new();
        for (aliased, unsafe_name) in [(&a, &z), (&z, &a)] {
            fs::write(aliased, "export const x=1")?;
            fs::hard_link(aliased, &link)?;
            symlink(&other, unsafe_name)?;
            let err = watch_ready(&fd, &root, &names, &none).unwrap_err();
            assert!(!err.is::<FullScopeRequired>() && err.to_string().contains("unsafe"));
            fs::remove_file(aliased)?;
            fs::remove_file(&link)?;
            let err = watch_ready(&fd, &root, &names, &none).unwrap_err();
            assert!(!err.is::<FullScopeRequired>() && err.to_string().contains("unsafe"));
            fs::remove_file(unsafe_name)?;
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn sampled_metadata_distinguishes_alias_missing_unsafe_and_replaced_root() -> Result<()> {
        use std::{fs, os::unix::fs::symlink};
        let t = tempfile::tempdir()?;
        let root = t.path().join("checkout");
        fs::create_dir(&root)?;
        let root = root.canonicalize()?;
        let fd = File::open(&root)?;
        let other = t.path().join("alias.ts");
        fs::create_dir(root.join("src"))?;
        let leaf = root.join("src/api.ts");
        fs::write(&leaf, "export function api(){return 1}")?;
        let names = BTreeSet::from(["src/api.ts".into()]);
        let none = BTreeSet::new();
        let sample = || watch_ready(&fd, &root, &names, &none);
        sample()?;
        fs::hard_link(&leaf, &other)?;
        let err = sample().unwrap_err();
        assert!(
            err.is::<FullScopeRequired>() && err.to_string().contains("aliased previously indexed")
        );
        watch_ready(&fd, &root, &names, &names)?;
        fs::remove_file(&other)?;
        sample()?;
        fs::remove_file(&leaf)?;
        let err = sample().unwrap_err();
        assert!(err.is::<FullScopeRequired>() && err.to_string().contains("source is absent"));
        fs::remove_dir(root.join("src"))?;
        let err = sample().unwrap_err();
        assert!(err.is::<FullScopeRequired>() && err.to_string().contains("parent is absent"));
        fs::create_dir(root.join("src"))?;
        fs::write(&other, "never read this outside file")?;
        symlink(&other, &leaf)?;
        let err = sample().unwrap_err();
        assert!(!err.is::<FullScopeRequired>() && err.to_string().contains("unsafe"));
        fs::remove_file(&leaf)?;
        fs::create_dir(&leaf)?;
        assert!(!sample().unwrap_err().is::<FullScopeRequired>());
        fs::remove_dir(&leaf)?;
        fs::remove_dir(root.join("src"))?;
        symlink(t.path(), root.join("src"))?;
        assert!(!sample().unwrap_err().is::<FullScopeRequired>());
        fs::remove_file(root.join("src"))?;
        fs::create_dir(root.join("src"))?;
        fs::write(&leaf, "export const n=1")?;
        sample()?;
        fs::rename(&root, t.path().join("prior"))?;
        fs::create_dir(&root)?;
        let err = sample().unwrap_err();
        assert!(!err.is::<FullScopeRequired>() && err.to_string().contains("identity changed"));
        Ok(())
    }
}
