//! Held-source identity and literal module-name proof for the strict lifetime profile.
//! Omitted competing module spellings are metadata-only, never source reads.
use super::{parent, Addr, Bridge, Map};
use cap_std::fs::Dir;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
enum State {
    Missing,
    Regular,
    Unsafe,
}
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp {
    data: (u64, u64, u32, u64, u64, i64, i64, i64, i64),
    mount: u64,
}
#[cfg(not(target_os = "linux"))]
#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Observation {
    state: State,
    transient: Vec<Stamp>,
}
pub(crate) type SourceStamp = Observation;
impl Observation {
    fn unsafe_path() -> Self {
        Self {
            state: State::Unsafe,
            transient: vec![],
        }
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
        let mut ids = text.lines().filter_map(|l| l.strip_prefix("mnt_id:"));
        let id = ids.next()?.trim().parse().ok()?;
        ids.next().is_none().then_some(id)
    }

    fn actual(f: &File) -> Option<Stamp> {
        let m = f.metadata().ok()?;
        Some(Stamp {
            data: (
                m.dev(),
                m.ino(),
                m.mode(),
                m.nlink(),
                m.len(),
                m.ctime(),
                m.ctime_nsec(),
                m.mtime(),
                m.mtime_nsec(),
            ),
            mount: mount_id(f)?,
        })
    }

    fn named(m: Stat) -> (u64, u64, u32, u64, u64, i64, i64, i64, i64) {
        (
            m.st_dev as u64,
            m.st_ino as u64,
            m.st_mode as u32,
            m.st_nlink as u64,
            m.st_size as u64,
            m.st_ctime as i64,
            m.st_ctime_nsec as i64,
            m.st_mtime as i64,
            m.st_mtime_nsec as i64,
        )
    }

    fn admitted_path(path: &str) -> bool {
        path.len() <= 4096
            && !path.is_empty()
            && path.split('/').count() <= 16
            && path.split('/').all(|c| {
                !c.is_empty()
                    && !c.starts_with('.')
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            })
            && path.ends_with(".rs")
    }

    // Only the initial already-admitted file is opened for reading. A later
    // competitor probe opens at most O_PATH handles; no listing or source read.
    fn inspect(dir: &Dir, path: &str, readable: bool) -> Option<(Observation, Option<File>)> {
        if !admitted_path(path) {
            return None;
        }
        let mut parent = dir.try_clone().ok()?.into_std_file();
        let root = actual(&parent)?;
        let mut transient = vec![root.clone()];
        let mut parts = path.split('/').peekable();
        while let Some(p) = parts.next() {
            let last = parts.peek().is_none();
            let before = actual(&parent)?;
            let info = match statat(&parent, p, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(m) => m,
                Err(rustix::io::Errno::NOENT) => {
                    if actual(&parent)? != before {
                        return None;
                    }
                    return Some((
                        Observation {
                            state: State::Missing,
                            transient,
                        },
                        None,
                    ));
                }
                Err(_) => return None,
            };
            let typ = FileType::from_raw_mode(info.st_mode);
            if (!last && typ != FileType::Directory)
                || (last && (typ != FileType::RegularFile || info.st_nlink != 1))
            {
                return None;
            }
            let mut flags = OFlags::CLOEXEC | OFlags::NOFOLLOW;
            if last && readable {
                flags |= OFlags::RDONLY | OFlags::NONBLOCK;
            } else {
                flags |= OFlags::PATH;
            }
            if !last {
                flags |= OFlags::DIRECTORY;
            }
            let child: File = openat(&parent, p, flags, Mode::empty()).ok()?.into();
            let stamp = actual(&child)?;
            if stamp.data != named(info)
                || stamp.mount != root.mount
                || stamp.data.0 != root.data.0
                || actual(&parent)? != before
            {
                return None;
            }
            transient.push(stamp);
            parent = child;
        }
        Some((
            Observation {
                state: State::Regular,
                transient,
            },
            Some(parent),
        ))
    }

    pub(super) fn observe(dir: &Dir, path: &str) -> Observation {
        inspect(dir, path, false)
            .map(|(o, _)| o)
            .unwrap_or_else(Observation::unsafe_path)
    }
    pub(super) fn read(dir: &Dir, path: &str) -> Option<(Vec<u8>, SourceStamp)> {
        let (before, file) = inspect(dir, path, true)?;
        let file = file?;
        let mut bytes = Vec::new();
        if file.metadata().ok()?.len() > crate::corpus::SOURCE_LIMIT {
            return None;
        }
        (&file)
            .take(crate::corpus::SOURCE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        let after = actual(&file)?;
        if bytes.len() as u64 > crate::corpus::SOURCE_LIMIT
            || bytes.len() as u64 != after.data.4
            || before.transient.last() != Some(&after)
            || observe(dir, path) != before
        {
            return None;
        }
        Some((bytes, before))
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
fn observe(dir: &Dir, path: &str) -> Observation {
    #[cfg(target_os = "linux")]
    {
        sys::observe(dir, path)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path);
        Observation::unsafe_path()
    }
}

#[derive(Default)]
pub(super) struct Scope {
    active: bool,
    exhausted: bool,
    queries: BTreeMap<String, Observation>,
    accepted: BTreeMap<Addr, String>,
    manifest_files: Vec<String>,
    manifest_hashes: BTreeMap<String, String>,
}

impl Scope {
    pub fn plan(bridge: &Bridge, dir: &Dir) -> anyhow::Result<Self> {
        let mut scope = Self::default();
        if !bridge.units.values().any(|u| !u.lifetime_sites.is_empty())
            || bridge.projects.manifests.is_empty()
        {
            return Ok(scope);
        }
        let covered = BTreeSet::new();
        let map = Map::new(bridge, &covered, false);
        let mut needed = BTreeSet::new();
        let admit = |needed: &mut BTreeSet<Addr>, address: Addr| {
            if address.1.len() > 16 || (needed.len() >= 128 && !needed.contains(&address)) {
                return false;
            }
            needed.insert(address);
            true
        };
        'collect: for (file, u) in &bridge.units {
            if u.lifetime_sites.is_empty() {
                continue;
            }
            let Some([a]) = map.addresses.get(file).map(Vec::as_slice) else {
                continue;
            };
            for i in 0..=a.1.len() {
                if !admit(&mut needed, (a.0.clone(), a.1[..i].to_vec())) {
                    scope.exhausted = true;
                    break 'collect;
                }
            }
            for site in &u.lifetime_sites {
                let modules = &site.path[1..site.path.len() - 1];
                for i in 0..=modules.len() {
                    if !admit(&mut needed, (a.0.clone(), modules[..i].to_vec())) {
                        scope.exhausted = true;
                        break 'collect;
                    }
                }
            }
        }
        if needed.is_empty() && !scope.exhausted {
            return Ok(scope);
        }
        scope.active = true;
        if scope.exhausted {
            return Ok(scope);
        }
        scope.manifest_files = needed
            .iter()
            .filter_map(|a| map.at.get(a).map(|p| p.to_string()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let dirs: BTreeSet<_> = scope
            .manifest_files
            .iter()
            .flat_map(|f| {
                std::path::Path::new(f)
                    .ancestors()
                    .skip(1)
                    .filter_map(|p| p.to_str().map(str::to_owned))
            })
            .collect();
        scope.manifest_hashes = bridge
            .projects
            .hashes
            .iter()
            .filter(|(p, _)| dirs.contains(*p))
            .map(|(p, h)| (p.clone(), h.clone()))
            .collect();
        anyhow::ensure!(
            super::Projects::read(dir, scope.manifest_files.clone().into_iter())?.hashes
                == scope.manifest_hashes,
            "Rust lifetime manifest authority changed during ingestion; retry"
        );
        for a in needed {
            let Some(expected) = map.at.get(&a).copied() else {
                continue;
            };
            let winner = if a.1.is_empty() {
                scope.sample(dir, &a.0);
                (scope.queries[&a.0].state == State::Regular).then_some(a.0.clone())
            } else {
                let base = format!("{}/{}", parent(&a.0), a.1.join("/"));
                let base = base.trim_start_matches('/');
                let flat = format!("{base}.rs");
                let nested = format!("{base}/mod.rs");
                scope.sample(dir, &flat);
                scope.sample(dir, &nested);
                match (scope.queries[&flat].state, scope.queries[&nested].state) {
                    (State::Regular, State::Missing) => Some(flat),
                    (State::Missing, State::Regular) => Some(nested),
                    _ => None,
                }
            };
            if scope.queries.len() > 256 {
                scope.exhausted = true;
                scope.accepted.clear();
                break;
            }
            let (Some(initial), Some(observed)) = (
                bridge.source_stamps.get(expected),
                scope.queries.get(expected),
            ) else {
                continue;
            };
            anyhow::ensure!(
                observed == initial,
                "Rust lifetime source authority changed after ingestion; retry"
            );
            if winner.as_deref() == Some(expected) {
                scope.accepted.insert(a, expected.into());
            }
        }
        Ok(scope)
    }
    fn sample(&mut self, dir: &Dir, path: &str) {
        self.queries
            .entry(path.into())
            .or_insert_with(|| observe(dir, path));
    }
    pub fn signature(&self) -> Option<String> {
        self.active.then(|| {
            serde_json::to_string(&(
                self.exhausted,
                self.queries
                    .iter()
                    .map(|(p, o)| (p, o.state))
                    .collect::<Vec<_>>(),
                self.accepted.iter().collect::<Vec<_>>(),
            ))
            .expect("portable module dispositions serialize")
        })
    }
    pub fn admits(&self, addr: &Addr, path: &str) -> bool {
        !self.exhausted && self.accepted.get(addr).is_some_and(|p| p == path)
    }
    pub fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        if !self.active {
            return Ok(());
        }
        for (p, old) in &self.queries {
            anyhow::ensure!(
                &observe(dir, p) == old,
                "Rust lifetime module authority changed before publication; retry"
            );
        }
        anyhow::ensure!(
            super::Projects::read(dir, self.manifest_files.clone().into_iter())?.hashes
                == self.manifest_hashes,
            "Rust lifetime manifest authority changed before publication; retry"
        );
        Ok(())
    }
}
