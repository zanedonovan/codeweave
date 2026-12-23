//! An auditable first scoped profile: no private ignore or resolver policy to replay.
//! Opens are relative to the already-authorized checkout descriptor; never enumerate a directory.
use anyhow::{ensure, Context, Result};
use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;

pub(super) fn path(s: &str) -> Result<()> {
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
#[cfg(unix)]
mod sys {
    use super::*;
    use rustix::fs::{openat, statat, AtFlags, Mode, OFlags};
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
                    "oh-package.json5",
                    "pnpm-workspace.yaml",
                ][..]
            } else {
                &[
                    ".ignore",
                    ".gitignore",
                    ".git",
                    "package.json",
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
