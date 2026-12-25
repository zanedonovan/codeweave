//! Metadata-only named authority for the full-index nominal receiver proof.
//! No configuration or alternate module body is opened. Identity stamps are
//! transient; portable dispositions, not inode/device/timestamps, enter revision.
use cap_std::fs::Dir;
use serde::Serialize;
use std::collections::BTreeMap;

const MAX_QUERIES: usize = 96;
const MAX_COMPONENTS: usize = 16;
const MAX_NAMES: usize = 4096;
const MARKERS: &[&str] = &[
    "package.json",
    "tsconfig.json",
    "jsconfig.json",
    "oh-package.json5",
    "pnpm-workspace.yaml",
];
const ALTERNATES: &[&str] = &[
    "", ".ts", ".d.ts", ".tsx", ".js", ".jsx", ".mts", ".cts", ".d.mts", ".d.cts", ".mjs", ".cjs",
    ".ets", ".json",
];

fn path_ok(path: &str) -> bool {
    crate::is_scoped_source_path(path)
        && path.ends_with(".ts")
        && !path.ends_with(".d.ts")
        && path.split('/').count() <= MAX_COMPONENTS
}
/// A direct relative extensionless module spelling. No re-export, package
/// config, ambient path or alternate extension is an authority here.
pub(super) fn module_path(from: &str, spelling: &str) -> Option<String> {
    if !(spelling.starts_with("./") || spelling.starts_with("../"))
        || spelling.len() > 1024
        || !path_ok(from)
    {
        return None;
    }
    let mut parts: Vec<_> = from.split('/').collect();
    parts.pop();
    let mut tail = spelling
        .strip_prefix("./")
        .unwrap_or(spelling)
        .split('/')
        .peekable();
    while tail.peek() == Some(&"..") {
        parts.pop()?;
        tail.next();
    }
    let rest: Vec<_> = tail.collect();
    if rest.is_empty()
        || rest.iter().any(|p| {
            p.is_empty()
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
    {
        return None;
    }
    parts.extend(rest);
    let path = format!("{}.ts", parts.join("/"));
    path_ok(&path).then_some(path)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Stamp {
    #[cfg(target_os = "linux")]
    data: (u64, u64, u64, u64, u32, i64, i64, i64, i64),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceStamp(Vec<Stamp>, u64);
impl SourceStamp {
    pub(crate) fn matches_express(&self, expected: &crate::corpus::held_names::Observation) -> bool {
        #[cfg(target_os = "linux")]
        {
            let [root, source] = self.0.as_slice() else {
                return false;
            };
            // Same actual descriptor fields as held_names, in its field order.
            let held = |s: &Stamp| {
                let (dev, ino, links, len, mode, ctime, ctime_ns, mtime, mtime_ns) = s.data;
                (dev, ino, mode, links, len, ctime, ctime_ns, mtime, mtime_ns)
            };
            expected.matches_root_source([held(root), held(source)], self.1)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = expected;
            false
        }
    }
}
#[derive(Debug, Eq, PartialEq)]
struct Inspection {
    disposition: Vec<String>,
    stamps: Vec<Stamp>,
    accepted: Option<SourceStamp>,
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
struct Query {
    path: String,
    module: bool,
}
#[derive(Default)]
pub(super) struct Checks {
    queried: BTreeMap<Query, Option<Inspection>>,
    matched_source: BTreeMap<Query, bool>,
    exhausted: bool,
    race: bool,
}
impl Checks {
    pub(super) fn requires(
        &mut self,
        dir: &Dir,
        path: &str,
        module: bool,
        source: Option<&SourceStamp>,
    ) -> bool {
        let q = Query {
            path: path.into(),
            module,
        };
        if !self.queried.contains_key(&q) {
            if self.queried.len() >= MAX_QUERIES {
                self.exhausted = true;
                return false;
            }
            self.queried.insert(q.clone(), inspect(dir, &q));
        }
        let sampled = self
            .queried
            .get(&q)
            .and_then(Option::as_ref)
            .and_then(|i| i.accepted.as_ref());
        if source.is_some() && sampled.is_some() && source != sampled {
            self.race = true;
        }
        let matches = source.is_some() && sampled == source;
        self.matched_source.insert(q, matches);
        matches
    }
    pub(super) fn exhausted(&self) -> bool {
        self.exhausted
    }
    pub(super) fn frame(&self, h: &mut sha2::Sha256) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.race,
            "TypeScript nominal source identity changed after ingestion; retry"
        );
        crate::frame(h, b"ts-nominal-module-dispositions-v1");
        crate::frame(h, &[u8::from(self.exhausted)]);
        for (q, i) in &self.queried {
            crate::frame(h, &serde_json::to_vec(q)?);
            let portable = i.as_ref().map(|x| (&x.disposition, x.accepted.is_some()));
            crate::frame(h, &serde_json::to_vec(&portable)?);
            crate::frame(
                h,
                &[u8::from(
                    self.matched_source.get(q).copied().unwrap_or(false),
                )],
            );
        }
        Ok(())
    }
    pub(super) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        for (q, prior) in &self.queried {
            anyhow::ensure!(
                &inspect(dir, q) == prior,
                "TypeScript nominal module authority changed before publication; retry"
            );
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use super::*;
    use rustix::fs::{openat, statat, AtFlags, FileType, Mode, OFlags, Stat};
    use std::{
        fs::File,
        io::Read,
        os::{fd::AsRawFd, unix::fs::MetadataExt},
    };
    // Linux's own fdinfo is bounded metadata on an open descriptor. Device
    // equality alone cannot disprove a same-filesystem bind mount. Do not claim
    // new authority when a unique mount identity is unavailable.
    fn mount_id(fd: &File) -> Option<u64> {
        let mut text = String::new();
        File::open(format!("/proc/self/fdinfo/{}", fd.as_raw_fd()))
            .ok()?
            .take(4097)
            .read_to_string(&mut text)
            .ok()?;
        if text.len() > 4096 {
            return None;
        }
        let mut ids = text.lines().filter_map(|line| line.strip_prefix("mnt_id:"));
        let id = ids.next()?.trim().parse::<u64>().ok()?;
        ids.next().is_none().then_some(id)
    }
    fn stamp(m: &std::fs::Metadata) -> Stamp {
        Stamp {
            data: (
                m.dev(),
                m.ino(),
                m.nlink(),
                m.len(),
                m.mode(),
                m.ctime(),
                m.ctime_nsec(),
                m.mtime(),
                m.mtime_nsec(),
            ),
        }
    }
    fn observed(m: Stat) -> Stamp {
        Stamp {
            data: (
                m.st_dev as u64,
                m.st_ino as u64,
                m.st_nlink as u64,
                m.st_size as u64,
                m.st_mode as u32,
                m.st_ctime as i64,
                m.st_ctime_nsec as i64,
                m.st_mtime as i64,
                m.st_mtime_nsec as i64,
            ),
        }
    }
    fn open(parent: &File, name: &str, directory: bool) -> Option<File> {
        let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW;
        if directory {
            flags |= OFlags::DIRECTORY;
        }
        let named = statat(parent, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
        let typ = FileType::from_raw_mode(named.st_mode);
        if (directory && typ != FileType::Directory)
            || (!directory && (typ != FileType::RegularFile || named.st_nlink != 1))
        {
            return None;
        }
        let f: File = openat(parent, name, flags, Mode::empty()).ok()?.into();
        (stamp(&f.metadata().ok()?) == observed(named)).then_some(f)
    }
    fn open_source(dir: &Dir, path: &str) -> Option<(File, SourceStamp)> {
        if !path_ok(path) {
            return None;
        }
        let mut parent = dir.try_clone().ok()?.into_std_file();
        let mut stamps = vec![stamp(&parent.metadata().ok()?)];
        let device = stamps.first()?.data.0;
        let mount = mount_id(&parent)?;
        let mut parts = path.split('/').peekable();
        while let Some(p) = parts.next() {
            let last = parts.peek().is_none();
            let child = open(&parent, p, !last)?;
            let m = child.metadata().ok()?;
            if m.dev() != device
                || mount_id(&child)? != mount
                || (last && m.len() > crate::corpus::SOURCE_LIMIT)
            {
                return None;
            }
            stamps.push(stamp(&m));
            parent = child;
        }
        Some((parent, SourceStamp(stamps, mount)))
    }
    pub(super) fn read(dir: &Dir, path: &str) -> Option<(Vec<u8>, SourceStamp)> {
        let (file, before) = open_source(dir, path)?;
        let mut data = Vec::new();
        (&file)
            .take(crate::corpus::SOURCE_LIMIT + 1)
            .read_to_end(&mut data)
            .ok()?;
        let m = file.metadata().ok()?;
        if data.len() as u64 != m.len()
            || m.len() > crate::corpus::SOURCE_LIMIT
            || before.0.last() != Some(&stamp(&m))
        {
            return None;
        }
        let (_, after) = open_source(dir, path)?;
        (before == after).then_some((data, before))
    }
    // Only names in the already held ancestor directory are surveyed; no
    // subdirectory discovery. Nonportable or over-budget name census abstains.
    fn census(
        parent: &File,
        interest: &[String],
        remaining: &mut usize,
    ) -> Option<Vec<(String, Stamp)>> {
        let held = Dir::from_std_file(parent.try_clone().ok()?);
        let mut rows = Vec::new();
        for entry in held.entries().ok()? {
            *remaining = remaining.checked_sub(1)?;
            let name = entry.ok()?.file_name().into_string().ok()?;
            if !name.is_ascii() {
                return None;
            }
            if interest.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                let m = statat(parent, name.as_str(), AtFlags::SYMLINK_NOFOLLOW).ok()?;
                rows.push((name, observed(m)));
            }
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        Some(rows)
    }
    fn marker(s: &str, nested: bool) -> bool {
        MARKERS.iter().any(|m| m.eq_ignore_ascii_case(s))
            || (nested && s.eq_ignore_ascii_case(".git"))
    }
    fn kind(st: &Stamp) -> &'static str {
        match FileType::from_raw_mode(st.data.4 as _) {
            FileType::RegularFile => "file",
            FileType::Directory => "directory",
            FileType::Symlink => "symlink",
            _ => "opaque",
        }
    }
    pub(super) fn inspect(dir: &Dir, q: &Query) -> Option<Inspection> {
        if !path_ok(&q.path) {
            return None;
        }
        let mut parent = dir.try_clone().ok()?.into_std_file();
        let mut remaining = MAX_NAMES;
        let mut ancestors = vec![stamp(&parent.metadata().ok()?)];
        let mount = mount_id(&parent)?;
        let mut proof = Inspection {
            disposition: vec![],
            stamps: vec![],
            accepted: None,
        };
        let mut prefixes = String::new();
        let mut parts = q.path.split('/').peekable();
        let mut safe = true;
        while let Some(p) = parts.next() {
            let before = stamp(&parent.metadata().ok()?);
            let last = parts.peek().is_none();
            let mut interest: Vec<String> = MARKERS.iter().map(|x| (*x).into()).collect();
            let nested = !prefixes.is_empty();
            if nested {
                interest.push(".git".into());
            }
            if last && q.module {
                let stem = p.strip_suffix(".ts")?;
                interest.extend(ALTERNATES.iter().map(|x| format!("{stem}{x}")));
            } else {
                interest.push(p.into());
            }
            let rows = census(&parent, &interest, &mut remaining)?;
            if stamp(&parent.metadata().ok()?) != before {
                return None;
            }
            proof.stamps.push(before);
            for (name, st) in &rows {
                proof
                    .disposition
                    .push(format!("{prefixes}{name}:{}", kind(st)));
                proof.stamps.push(st.clone());
            }
            if rows.iter().any(|(n, _)| marker(n, nested)) {
                safe = false;
            }
            let candidates: Vec<_> = rows.iter().filter(|(n, _)| !marker(n, nested)).collect();
            let [(name, stat)] = candidates.as_slice() else {
                proof
                    .disposition
                    .push(format!("{prefixes}{p}:ambiguous-or-absent"));
                return Some(proof);
            };
            if name != p {
                proof
                    .disposition
                    .push(format!("{prefixes}{p}:case-mismatch"));
                return Some(proof);
            }
            let Some(child) = open(&parent, p, !last) else {
                proof.disposition.push(format!("{prefixes}{p}:not-checked"));
                return Some(proof);
            };
            let metadata = child.metadata().ok()?;
            let now = stamp(&metadata);
            if now.data.0 != ancestors[0].data.0 || mount_id(&child)? != mount || &now != stat {
                return None;
            }
            ancestors.push(now);
            parent = child;
            prefixes.push_str(p);
            prefixes.push('/');
            if last && metadata.len() > crate::corpus::SOURCE_LIMIT {
                safe = false;
            }
        }
        // Re-open the exact chain (including held root) to detect replacement
        // between a successful absence census and the final leaf open.
        let (_, checked) = open_source(dir, &q.path)?;
        if checked.0 != ancestors || checked.1 != mount {
            return None;
        }
        if safe {
            proof.accepted = Some(checked);
        }
        Some(proof)
    }
}

pub(super) fn read(dir: &Dir, path: &str) -> Option<(Vec<u8>, SourceStamp)> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, path)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path);
        None
    }
}
fn inspect(dir: &Dir, q: &Query) -> Option<Inspection> {
    #[cfg(target_os = "linux")]
    {
        sys::inspect(dir, q)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, q);
        None
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::fs;
    fn held(t: &tempfile::TempDir) -> Dir {
        Dir::open_ambient_dir(t.path(), cap_std::ambient_authority()).unwrap()
    }
    fn hash(c: &Checks) -> Vec<u8> {
        let mut h = Sha256::new();
        c.frame(&mut h).unwrap();
        h.finalize().to_vec()
    }
    #[test]
    fn same_source_absence_and_inode_replacement_cannot_reuse_positive_revision() {
        let t = tempfile::tempdir().unwrap();
        let d = held(&t);
        let p = t.path().join("a.ts");
        fs::write(&p, b"export class A {}\n").unwrap();
        let (_, old) = read(&d, "a.ts").unwrap();
        let mut yes = Checks::default();
        assert!(yes.requires(&d, "a.ts", true, Some(&old)));
        yes.recheck(&d).unwrap();
        let mut no = Checks::default();
        assert!(!no.requires(&d, "a.ts", true, None));
        assert_ne!(hash(&yes), hash(&no));
        no.recheck(&d).unwrap();
        let mut retry = Checks::default();
        assert!(retry.requires(&d, "a.ts", true, Some(&old)));
        assert_eq!(hash(&yes), hash(&retry));
        let new = t.path().join("new.ts");
        fs::write(&new, b"export class A {}\n").unwrap();
        fs::rename(new, &p).unwrap();
        assert!(yes.recheck(&d).is_err());
        let mut raced = Checks::default();
        assert!(!raced.requires(&d, "a.ts", true, Some(&old)));
        assert!(raced.frame(&mut Sha256::new()).is_err());
        let (_, now) = read(&d, "a.ts").unwrap();
        let mut restored = Checks::default();
        assert!(restored.requires(&d, "a.ts", true, Some(&now)));
        assert_eq!(hash(&yes), hash(&restored));
    }
    #[test]
    fn exact_scope_checks_case_competitors_and_nested_checkout_markers() {
        let t = tempfile::tempdir().unwrap();
        let d = held(&t);
        let sub = t.path().join("src");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("a.ts"), b"export class A {}\n").unwrap();
        let prove = |check: &mut Checks| {
            let (_, s) = read(&d, "src/a.ts").unwrap();
            check.requires(&d, "src/a.ts", true, Some(&s))
        };
        let mut yes = Checks::default();
        assert!(prove(&mut yes));
        for p in ["A.ts", "a.d.ts", "a.js", "package.json", ".git"] {
            // Case-insensitive hosts cannot create a distinct same-fold peer.
            // Rename the real file to the alternate spelling instead.
            let renamed = p == "A.ts" && sub.join(p).exists();
            if renamed {
                fs::rename(sub.join("a.ts"), sub.join("rename-temp")).unwrap();
                fs::rename(sub.join("rename-temp"), sub.join(p)).unwrap();
            } else {
                fs::write(sub.join(p), b"opaque").unwrap();
            }
            let mut no = Checks::default();
            assert!(!prove(&mut no), "{p}");
            assert_ne!(hash(&yes), hash(&no));
            no.recheck(&d).unwrap();
            if renamed {
                fs::rename(sub.join(p), sub.join("rename-temp")).unwrap();
                fs::rename(sub.join("rename-temp"), sub.join("a.ts")).unwrap();
            } else {
                fs::remove_file(sub.join(p)).unwrap();
            }
        }
        let mut restored = Checks::default();
        assert!(prove(&mut restored));
        assert_eq!(hash(&yes), hash(&restored));
        assert_eq!(module_path("src/u.ts", "../a"), Some("a.ts".into()));
        assert!(module_path("src/u.ts", "../../a").is_none());
        assert!(module_path("src/u.ts", "./a.ts").is_none());
    }
}
