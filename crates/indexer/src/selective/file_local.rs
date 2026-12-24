//! The manual file-local profile has no scanner or resolver access. Every
//! selected body is read through the already-held, individually proved leaves.
use super::policy;
use crate::{changes, corpus};
use anyhow::{ensure, Context, Result};
use cg_core::GraphFile;
use rustix::fs::{openat, statat, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::{
    collections::BTreeMap,
    fs::{File, Metadata},
    io::{Read, Seek, SeekFrom},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
};

// A bounded FD budget retains every admitted leaf and ancestor through the
// publication fence. Errors (including the host FD limit) never broaden scope.
const MAX_FILES: usize = 256;
const MAX_DIRS: usize = 256;
const MAX_COMPONENTS: usize = 16_384;
const MAX_NAMES: usize = 4 * 1024 * 1024;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_GRAPH_BYTES: usize = 32 * 1024 * 1024;
const MAX_NODES: usize = 262_144;
// Exact known policy anchors. The initial selected profile has no authority
// to interpret Git metadata, manifest resolver rules or project config.
const POLICY: &[&str] = &[
    ".git",
    ".ignore",
    ".gitignore",
    "spannercg.json",
    "tsconfig.json",
    "jsconfig.json",
    "package.json",
    "go.mod",
    "go.work",
    "oh-package.json5",
    "pnpm-workspace.yaml",
    "Cargo.toml",
    "compile_commands.json",
    "build.sbt",
    "composer.json",
    "pyproject.toml",
    "settings.gradle",
    "settings.gradle.kts",
    "gradle.properties",
    "pom.xml",
    ".gitmodules",
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Access {
    Open(String),
    Read(String),
    #[allow(dead_code)]
    List(String),
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    dev: u64,
    ino: u64,
    ctime: (i64, i64),
    mtime: (i64, i64),
    length: u64,
    links: u64,
    directory: bool,
}
impl Stamp {
    fn metadata(m: &Metadata, directory: bool) -> Result<Self> {
        ensure!(
            if directory {
                m.is_dir()
            } else {
                m.is_file() && m.nlink() == 1 && m.len() <= corpus::SOURCE_LIMIT
            },
            "unsafe or over-budget selected source or ancestor"
        );
        Ok(Self {
            dev: m.dev(),
            ino: m.ino(),
            ctime: (m.ctime(), m.ctime_nsec()),
            mtime: (m.mtime(), m.mtime_nsec()),
            length: m.len(),
            links: m.nlink(),
            directory,
        })
    }
    fn read(f: &File, directory: bool) -> Result<Self> {
        Self::metadata(&f.metadata()?, directory)
    }
    fn key(&self) -> (u64, u64) {
        (self.dev, self.ino)
    }
}
struct Held {
    fd: File,
    stamp: Stamp,
    mount: u64,
}
fn mount_id(fd: &File) -> Result<u64> {
    // Linux's own fdinfo is a bounded metadata observation, not unselected
    // source. Require an actual uniquely reported mount ID; no cross-mount
    // or bind-mounted paths acquire implicit external source authority.
    let mut text = String::new();
    File::open(format!("/proc/self/fdinfo/{}", fd.as_raw_fd()))?
        .take(4097)
        .read_to_string(&mut text)?;
    ensure!(text.len() <= 4096, "selected mount identity exceeds budget");
    let mut lines = text.lines().filter_map(|s| s.strip_prefix("mnt_id:"));
    let id = lines
        .next()
        .context("selected mount identity unavailable")?
        .trim()
        .parse::<u64>()?;
    ensure!(lines.next().is_none(), "ambiguous selected mount identity");
    Ok(id)
}
fn linux_case_sensitive(dir: &File) -> Result<()> {
    // FS_IOC_GETFLAGS is Linux _IOR('f',1,long) on x86_64/aarch64. Require
    // both supported filesystem and the actual per-directory casefold flag
    // proved off, including on tmpfs. Never infer case sensitivity from
    // filesystem type or absence of differently-cased fixture names alone.
    let fd = dir.as_raw_fd();
    let mut info = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: held directory FD and owned initialized statfs output on success.
    ensure!(
        unsafe { libc::fstatfs(fd, info.as_mut_ptr()) } == 0,
        "cannot certify selected filesystem"
    );
    let magic = unsafe { info.assume_init() }.f_type as u64;
    ensure!(
        matches!(magic, 0x0102_1994 | 0xef53),
        "selected filesystem name certification unavailable"
    );
    let request = (0x8000_0000u64
        | ((std::mem::size_of::<libc::c_long>() as u64) << 16)
        | (b'f' as u64) << 8
        | 1u64) as libc::c_ulong;
    let mut flags: libc::c_long = 0;
    // SAFETY: Linux ioctl contract above; owned writable flags buffer for the held fd.
    ensure!(
        unsafe { libc::ioctl(fd, request as _, &mut flags) } == 0
            && (flags as u64 & 0x4000_0000) == 0,
        "selected directory case sensitivity unavailable"
    );
    Ok(())
}
fn spelling(held: &Held, expected: &Path) -> Result<()> {
    ensure!(
        std::fs::read_link(format!("/proc/self/fd/{}", held.fd.as_raw_fd()))? == expected,
        "selected actual entry spelling changed or unavailable"
    );
    ensure!(
        Stamp::read(&held.fd, held.stamp.directory)? == held.stamp
            && mount_id(&held.fd)? == held.mount,
        "selected held identity changed"
    );
    if held.stamp.directory {
        linux_case_sensitive(&held.fd)?;
    }
    Ok(())
}
fn visible(parent: &Held, name: &str, held: &Held) -> Result<()> {
    let m = statat(&parent.fd, name, AtFlags::SYMLINK_NOFOLLOW)?;
    ensure!(
        m.st_dev as u64 == held.stamp.dev
            && m.st_ino as u64 == held.stamp.ino
            && FileType::from_raw_mode(m.st_mode)
                == if held.stamp.directory {
                    FileType::Directory
                } else {
                    FileType::RegularFile
                },
        "selected visible entry changed"
    );
    Ok(())
}
fn root_visible(root: &Held, name: &Path) -> Result<()> {
    ensure!(
        name.is_absolute()
            && name.canonicalize()? == name
            && Stamp::metadata(&std::fs::symlink_metadata(name)?, true)? == root.stamp,
        "selected checkout changed"
    );
    spelling(root, name)
}
fn child(
    parent: &Held,
    name: &str,
    rel: &str,
    absolute: &Path,
    directory: bool,
    observe: &mut impl FnMut(Access),
) -> Result<Held> {
    // Metadata first, nofollow/nonblocking actual open, then held and named
    // type/identity checks before any body read. No traversal of unknown entries.
    let pre = statat(&parent.fd, name, AtFlags::SYMLINK_NOFOLLOW)?;
    ensure!(
        FileType::from_raw_mode(pre.st_mode)
            == if directory {
                FileType::Directory
            } else {
                FileType::RegularFile
            },
        "unsafe selected entry type"
    );
    let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    if directory {
        flags |= OFlags::DIRECTORY;
    }
    let fd: File = openat(&parent.fd, name, flags, Mode::empty())?.into();
    observe(Access::Open(rel.into()));
    let stamp = Stamp::read(&fd, directory)?;
    let mount = mount_id(&fd)?;
    ensure!(
        stamp.dev == parent.stamp.dev
            && mount == parent.mount
            && stamp.dev == pre.st_dev as u64
            && stamp.ino == pre.st_ino as u64,
        "selected entry crosses an unproved inode or mount"
    );
    let h = Held { fd, stamp, mount };
    spelling(&h, absolute)?;
    visible(parent, name, &h)?;
    Ok(h)
}
fn absent_policy(dir: &Held) -> Result<()> {
    for key in POLICY {
        match statat(&dir.fd, *key, AtFlags::SYMLINK_NOFOLLOW) {
            Err(Errno::NOENT) => (),
            Ok(_) => anyhow::bail!("selected checkout contains unsupported policy or manifest"),
            Err(e) => return Err(e).context("cannot check selected checkout policy"),
        }
    }
    Ok(())
}
fn path_policy(s: &str) -> Result<&'static str> {
    policy::canonical_components(s)?;
    let mode = cg_extract::file_local_language(s)
        .context("unsupported selected file-local detector pair")?;
    let mut actual = PathBuf::new();
    let mut lower = PathBuf::new();
    for piece in s.split('/').take(s.split('/').count() - 1) {
        let lc = piece.to_ascii_lowercase();
        ensure!(
            !corpus::hard_scope_dir(&actual, piece) && !corpus::hard_scope_dir(&lower, &lc),
            "excluded directory is not selected file-local source"
        );
        actual.push(piece);
        lower.push(lc);
    }
    // Exclude hard-policy registered names even when they happen to have a
    // file-local suffix (e.g. workspace policy YAML).
    ensure!(
        !POLICY.iter().any(|k| s
            .rsplit('/')
            .next()
            .is_some_and(|p| p.eq_ignore_ascii_case(k))),
        "selected policy manifest is unsupported"
    );
    Ok(mode)
}
fn leaf_parts(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}
fn insert_identity(seen: &mut BTreeMap<(u64, u64), String>, path: &str, h: &Held) -> Result<()> {
    ensure!(
        seen.insert(h.stamp.key(), path.into()).is_none(),
        "distinct selected names designate one inode"
    );
    Ok(())
}
struct Count {
    remaining: usize,
}
impl std::io::Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.remaining = self
            .remaining
            .checked_sub(bytes.len())
            .ok_or_else(|| std::io::Error::other("selected fact byte budget exceeded"))?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Held checkout and source proof, never a scanner or inferred repository binding.
pub struct PreparedFileLocal {
    name: PathBuf,
    dirs: BTreeMap<String, Held>,
    leaves: BTreeMap<String, Held>,
    files: Vec<GraphFile>,
    binding: String,
}
impl PreparedFileLocal {
    pub fn files(&self) -> &[GraphFile] {
        &self.files
    }
    pub fn binding(&self) -> &str {
        &self.binding
    }
    pub fn verify(&self) -> Result<()> {
        self.verify_observed(&mut |_| {})
    }
    fn verify_dirs(&self) -> Result<()> {
        root_visible(&self.dirs[""], &self.name)?;
        for (rel, h) in &self.dirs {
            if !rel.is_empty() {
                let (parent, name) = leaf_parts(rel);
                let p = &self.dirs[parent];
                visible(p, name, h)?;
                spelling(h, &self.name.join(rel))?;
            }
            absent_policy(h)?;
        }
        Ok(())
    }
    fn verify_leaf(&self, path: &str) -> Result<()> {
        let (parent, name) = leaf_parts(path);
        let h = &self.leaves[path];
        visible(&self.dirs[parent], name, h)?;
        spelling(h, &self.name.join(path))
    }
    fn read(&self, path: &str, observe: &mut impl FnMut(Access)) -> Result<String> {
        self.verify_leaf(path)?;
        let leaf = &self.leaves[path];
        let mut f = leaf.fd.try_clone()?;
        f.seek(SeekFrom::Start(0))?;
        let mut data = Vec::new();
        observe(Access::Read(path.into()));
        f.take(corpus::SOURCE_LIMIT + 1).read_to_end(&mut data)?;
        self.verify_leaf(path)?;
        ensure!(
            data.len() as u64 == leaf.stamp.length,
            "selected file size changed"
        );
        changes::accepted_text(data).context("selected file is not bounded UTF-8 text")
    }
    fn verify_observed(&self, observe: &mut impl FnMut(Access)) -> Result<()> {
        self.verify_dirs()?;
        for f in &self.files {
            let body = self.read(&f.path, observe)?;
            ensure!(
                changes::digest(&body) == f.content_hash,
                "selected body changed before publication"
            );
        }
        self.verify_dirs()?;
        for f in &self.files {
            self.verify_leaf(&f.path)?;
        }
        ensure!(
            super::checkout_identity(&self.name, &self.dirs[""].fd)? == self.binding,
            "selected checkout binding changed"
        );
        Ok(())
    }
}
/// Real explicit selection only. This function accepts an already-authorized
/// held checkout descriptor; callers must separately bind archive/lease/repo.
pub fn prepare_file_local(root: File, name: &Path, paths: &[String]) -> Result<PreparedFileLocal> {
    prepare_observed(root, name, paths, &mut |_| {})
}
fn prepare_observed(
    root: File,
    name: &Path,
    paths: &[String],
    observe: &mut impl FnMut(Access),
) -> Result<PreparedFileLocal> {
    ensure!(
        !paths.is_empty() && paths.len() <= MAX_FILES,
        "selected file-local path count exceeds budget"
    );
    let mut chosen = BTreeMap::new();
    let mut bytes = 0usize;
    let mut components = 0usize;
    for p in paths {
        let mode = path_policy(p)?;
        bytes = bytes
            .checked_add(p.len())
            .context("selected name budget overflow")?;
        components = components
            .checked_add(p.split('/').count())
            .context("selected component budget overflow")?;
        ensure!(
            bytes <= MAX_NAMES
                && components <= MAX_COMPONENTS
                && chosen.insert(p.clone(), mode).is_none(),
            "duplicate or over-budget selected names"
        );
    }
    let stamp = Stamp::read(&root, true)?;
    let mount = mount_id(&root)?;
    let binding = super::checkout_identity(name, &root)?;
    let top = Held {
        fd: root,
        stamp,
        mount,
    };
    root_visible(&top, name)?;
    absent_policy(&top)?;
    let mut seen = BTreeMap::new();
    insert_identity(&mut seen, "", &top)?;
    let mut prepared = PreparedFileLocal {
        name: name.to_owned(),
        dirs: BTreeMap::from([(String::new(), top)]),
        leaves: BTreeMap::new(),
        files: vec![],
        binding,
    };
    let mut source_bytes = 0u64;
    // Check ALL names, stamps, policy, sizes and unique inode ownership before
    // reading even the first selected body. Hold each admitted FD until commit.
    for path in chosen.keys() {
        let mut rel = String::new();
        let mut parts = path.split('/').peekable();
        while let Some(piece) = parts.next() {
            let next = if rel.is_empty() {
                piece.to_owned()
            } else {
                format!("{rel}/{piece}")
            };
            let parent = &prepared.dirs[&rel];
            if parts.peek().is_some() {
                if let Some(h) = prepared.dirs.get(&next) {
                    visible(parent, piece, h)?;
                    spelling(h, &name.join(&next))?;
                    absent_policy(h)?;
                } else {
                    ensure!(
                        prepared.dirs.len() < MAX_DIRS,
                        "selected ancestor descriptor budget exceeded"
                    );
                    let h = child(parent, piece, &next, &name.join(&next), true, observe)?;
                    absent_policy(&h)?;
                    insert_identity(&mut seen, &next, &h)?;
                    prepared.dirs.insert(next.clone(), h);
                }
            } else {
                let h = child(parent, piece, &next, &name.join(&next), false, observe)?;
                insert_identity(&mut seen, &next, &h)?;
                source_bytes = source_bytes
                    .checked_add(h.stamp.length)
                    .context("selected source budget overflow")?;
                ensure!(
                    source_bytes <= MAX_BYTES,
                    "selected source byte budget exceeded"
                );
                prepared.leaves.insert(next.clone(), h);
            }
            rel = next;
        }
    }
    prepared.verify_dirs()?;
    for path in chosen.keys() {
        prepared.verify_leaf(path)?;
    }
    let mut count = Count {
        remaining: MAX_GRAPH_BYTES,
    };
    let mut nodes = 0usize;
    for (path, mode) in chosen {
        let body = prepared.read(&path, observe)?;
        let mut graph = cg_extract::certified_file_local(&path, &body, mode)?;
        graph.content_hash = changes::digest(&body);
        nodes = nodes
            .checked_add(graph.nodes.len())
            .context("selected graph count overflow")?;
        ensure!(nodes <= MAX_NODES, "selected graph count exceeded");
        serde_json::to_writer(&mut count, &graph)?;
        prepared.files.push(graph);
    }
    prepared.verify_dirs()?;
    for f in &prepared.files {
        prepared.verify_leaf(&f.path)?;
    }
    Ok(prepared)
}

#[cfg(test)]
mod tests;
