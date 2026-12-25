//! Only dereference Git pointers that normalize to a recognized admin directory
//! inside the .git of an explicitly selected root or one of its discoverable ancestors.
use super::{Check, Mismatch, Tree};
use anyhow::{ensure, Context, Result};
use rustix::fs::{open, openat, Mode, OFlags};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
const DEPTH: usize = 96;
fn flags(dir: bool) -> OFlags {
    OFlags::RDONLY
        | OFlags::CLOEXEC
        | OFlags::NOFOLLOW
        | OFlags::NONBLOCK
        | if dir {
            OFlags::DIRECTORY
        } else {
            OFlags::empty()
        }
}
fn id(f: &File) -> Option<(u64, u64)> {
    let m = f.metadata().ok()?;
    Some((m.dev(), m.ino()))
}
fn valid(p: &Path) -> bool {
    p.as_os_str().len() <= 4096
        && p.components().count() <= DEPTH
        && p.to_str().is_some_and(|s| !s.chars().any(char::is_control))
}
fn descend(f: &File, p: &Path) -> Option<File> {
    let mut at = f.try_clone().ok()?;
    for c in p.components() {
        let Component::Normal(n) = c else { return None };
        at = openat(&at, n, flags(true), Mode::empty()).ok()?.into();
    }
    Some(at)
}
struct Dir {
    path: PathBuf,
    fd: File,
}
impl Dir {
    /// Resolve explicit operator paths once; all following traversal from '/' refuses links.
    fn known(path: PathBuf) -> Option<Self> {
        if !valid(&path) || !path.is_absolute() {
            return None;
        }
        let base: File = open("/", flags(true), Mode::empty()).ok()?.into();
        Some(Self {
            fd: descend(&base, path.strip_prefix("/").ok()?)?,
            path,
        })
    }
    fn current(&self) -> bool {
        Self::known(self.path.clone()).is_some_and(|now| id(&now.fd) == id(&self.fd))
    }
}
// Not a realpath: a malicious symlink may never supply a component of a Git redirect.
fn joined(dir: &Path, reference: &str) -> Option<PathBuf> {
    let p = dir.join(reference);
    if !valid(&p) || reference.is_empty() {
        return None;
    }
    let mut out = PathBuf::new();
    let mut normal = false;
    for c in Path::new(reference).components() {
        match c {
            Component::Normal(_) => normal = true,
            Component::ParentDir if normal || Path::new(reference).is_absolute() => return None,
            _ => (),
        }
    }
    for c in p.components() {
        match c {
            Component::RootDir => out.push("/"),
            Component::Normal(n) => out.push(n),
            Component::CurDir => (),
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(out)
}
fn line(f: File) -> Option<String> {
    let m = f.metadata().ok()?;
    if !m.is_file() || m.nlink() != 1 || m.len() > 4096 {
        return None;
    }
    let mut s = String::new();
    f.take(4097).read_to_string(&mut s).ok()?;
    if s.len() > 4096 {
        return None;
    }
    let s = s.strip_suffix('\n').unwrap_or(&s);
    (!s.is_empty() && !s.chars().any(char::is_control)).then(|| s.to_owned())
}
fn field(dir: &File, name: &str) -> Option<String> {
    line(openat(dir, name, flags(false), Mode::empty()).ok()?.into())
}
fn head(dir: &File) -> Option<()> {
    let h = field(dir, "HEAD")?;
    let branch = h.strip_prefix("ref: refs/heads/").is_some_and(|p| {
        !p.is_empty()
            && p.split('/').all(|c| {
                !c.is_empty()
                    && !c.starts_with('.')
                    && !c.ends_with('.')
                    && !c.contains("..")
                    && !c.contains("@{")
                    && !c.ends_with(".lock")
                    && !c.contains([' ', '~', '^', ':', '?', '*', '[', '\\'])
            })
    });
    (branch || (matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit())))
        .then_some(())
}
fn common_layout(admin: &File) -> Option<()> {
    head(admin)?;
    descend(admin, Path::new("refs"))?;
    descend(admin, Path::new("objects"))?;
    Some(())
}
fn topology(root: &Dir, marker: File, anchors: &[&Path]) -> Option<Tree> {
    let dot = root.path.join(".git");
    let (path, common_fd) = if marker.metadata().ok()?.is_dir() {
        common_layout(&marker)?;
        (dot, marker)
    } else {
        let text = line(marker)?;
        let target = joined(&root.path, text.strip_prefix("gitdir: ")?)?;
        // Never open a metadata-controlled directory before identifying it within
        // one of these trusted .git namespaces, and never resolve symlinks inside it.
        let mut common = None;
        for anchor in anchors {
            for parent in anchor.ancestors().take(DEPTH) {
                if parent.parent().is_none() {
                    break;
                }
                let base = parent.join(".git");
                let Ok(rel) = target.strip_prefix(&base) else {
                    continue;
                };
                let mut tail = rel.components();
                match tail.next() {
                    Some(Component::Normal(n)) if n == "worktrees" && tail.count() == 1 => {
                        let cd = Dir::known(base.clone())?;
                        common_layout(&cd.fd)?;
                        let admin = descend(&cd.fd, rel)?;
                        head(&admin)?;
                        let shared = joined(&target, &field(&admin, "commondir")?)?;
                        let back = joined(&target, &field(&admin, "gitdir")?)?;
                        if shared != cd.path || back != dot {
                            return None;
                        }
                        common = Some((cd.path, cd.fd));
                        break;
                    }
                    Some(Component::Normal(n)) if n == "modules" => {
                        // Only the conventional layout matching this exact nested checkout.
                        let suffix = rel.strip_prefix(OsStr::new("modules")).ok()?;
                        if suffix.as_os_str().is_empty() || parent.join(suffix) != root.path {
                            continue;
                        }
                        let cd = Dir::known(base.clone())?;
                        common_layout(&cd.fd)?;
                        let admin = descend(&cd.fd, rel)?;
                        common_layout(&admin)?;
                        common = Some((target.clone(), admin));
                        break;
                    }
                    _ => continue,
                }
            }
            if common.is_some() {
                break;
            }
        }
        common?
    };
    Some(Tree {
        root: root.path.clone(),
        root_id: id(&root.fd)?,
        common_dir: path,
        common_id: id(&common_fd)?,
    })
}
fn tree(start: &Dir, anchors: &[&Path]) -> Option<Tree> {
    for path in start.path.ancestors().take(DEPTH) {
        if path.parent().is_none() {
            break;
        }
        let other;
        let dir = if path == start.path {
            start
        } else {
            other = Dir::known(path.to_owned())?;
            &other
        };
        match openat(&dir.fd, ".git", flags(false), Mode::empty()) {
            Ok(mark) => return topology(dir, mark.into(), anchors),
            Err(e) if io::Error::from(e).kind() == io::ErrorKind::NotFound => (),
            Err(_) => return None, // A broken/foreign nearest marker is not an invitation to walk up.
        }
    }
    None
}
fn explicit(p: &Path) -> Option<Dir> {
    if !valid(p) || p.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let canonical = p.canonicalize().ok()?;
    if canonical.parent().is_none() {
        return None;
    }
    Dir::known(canonical)
}
pub(in crate::worktree) struct LocalRoots {
    start: Dir,
    index: Dir,
}
impl LocalRoots {
    pub(in crate::worktree) fn new(start: &Path, index: &Path) -> Result<Self> {
        let start = explicit(start).context("configured working directory unavailable")?;
        let index = explicit(index).context("configured index directory unavailable")?;
        Ok(Self { start, index })
    }
    pub(in crate::worktree) fn check(&self) -> Result<Check> {
        ensure!(
            self.start.current() && self.index.current(),
            "configured checkout replaced; select it again"
        );
        inspect(Some(&self.start), Some(&self.index))
    }
}
pub(super) fn check(start: &Path, index: &Path) -> Result<Check> {
    ensure!(valid(start) && valid(index), "invalid checkout path");
    let s = explicit(start);
    let i = explicit(index);
    inspect(s.as_ref(), i.as_ref())
}
fn inspect(s: Option<&Dir>, i: Option<&Dir>) -> Result<Check> {
    let anchors: Vec<&Path> = [s, i]
        .into_iter()
        .flatten()
        .map(|d| d.path.as_path())
        .collect();
    let working = s.and_then(|d| tree(d, &anchors));
    let indexed = i.and_then(|d| tree(d, &anchors));
    ensure!(
        s.is_none_or(Dir::current) && i.is_none_or(Dir::current),
        "checkout moved during inspection"
    );
    let binding = i
        .as_ref()
        .and_then(|d| cg_indexer::checkout_identity(&d.path, &d.fd).ok());
    let mismatch = (|| {
        let a = working.as_ref()?;
        let b = indexed.as_ref()?;
        (b.root == i.as_ref()?.path && a.root_id != b.root_id && a.common_id == b.common_id).then(
            || Mismatch {
                worktree_root: a.root.clone(),
                index_root: b.root.clone(),
            },
        )
    })();
    Ok(Check {
        working,
        indexed,
        mismatch,
        binding,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};
    fn minimal(root: &Path) {
        let d = root.join(".git");
        fs::create_dir_all(d.join("refs")).unwrap();
        fs::create_dir_all(d.join("objects")).unwrap();
        fs::write(d.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    }
    #[test]
    fn topology_requires_corresponding_admin_backlink_regular_files_and_shared_identity() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().canonicalize().unwrap().join("main");
        minimal(&main);
        let wt = main.join("wt");
        fs::create_dir(&wt).unwrap();
        let admin = main.join(".git/worktrees/wt");
        fs::create_dir_all(&admin).unwrap();
        let pointer = format!("gitdir: {}\n", admin.display());
        fs::write(wt.join(".git"), &pointer).unwrap();
        fs::write(admin.join("commondir"), "../..\n").unwrap();
        fs::write(admin.join("HEAD"), "ref: refs/heads/feature\n").unwrap();
        fs::write(
            admin.join("gitdir"),
            format!("{}\n", wt.join(".git").display()),
        )
        .unwrap();
        assert!(check(&wt, &main).unwrap().mismatch.is_some());
        // A lexical '..' after an untrusted segment must never repair a wrong/symlinked admin path.
        fs::write(
            wt.join(".git"),
            format!(
                "gitdir: {}/bogus/../wt\n",
                admin.parent().unwrap().display()
            ),
        )
        .unwrap();
        assert!(check(&wt, &main).unwrap().working.is_none());
        fs::write(wt.join(".git"), pointer).unwrap();
        fs::write(admin.join("gitdir"), "/unrelated/.git\n").unwrap();
        assert!(check(&wt, &main).unwrap().working.is_none());
        fs::remove_file(admin.join("gitdir")).unwrap();
        symlink(wt.join(".git"), admin.join("gitdir")).unwrap();
        assert!(check(&wt, &main).unwrap().working.is_none());
        fs::remove_file(admin.join("gitdir")).unwrap();
        let alias = d.path().join("alias");
        fs::write(&alias, format!("{}\n", wt.join(".git").display())).unwrap();
        fs::hard_link(alias, admin.join("gitdir")).unwrap();
        assert!(check(&wt, &main).unwrap().working.is_none());
        let clone = main.join("independent");
        minimal(&clone);
        let result = check(&clone, &main).unwrap();
        assert!(result.working.is_some() && result.indexed.is_some() && result.mismatch.is_none());
    }
    #[test]
    fn held_selection_refuses_replaced_roots_and_never_opens_redirects_outside_known_admins() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a");
        let b = d.path().join("b");
        minimal(&a);
        minimal(&b);
        let selected = LocalRoots::new(&a, &b).unwrap();
        fs::rename(&b, d.path().join("old-b")).unwrap();
        minimal(&b);
        assert!(selected.check().is_err());
        let child = a.join("child");
        fs::create_dir(&child).unwrap();
        fs::write(
            child.join(".git"),
            format!("gitdir: {}/fake/worktrees/foo", d.path().display()),
        )
        .unwrap();
        assert!(check(&child, &a).unwrap().working.is_none());
        fs::write(child.join(".git"), "a".repeat(4097)).unwrap();
        assert!(check(&child, &a).unwrap().working.is_none());
        fs::write(a.join(".git/HEAD"), "ref: refs/heads/../../../target\n").unwrap();
        assert!(check(&a, &b).unwrap().working.is_none());
    }
}
