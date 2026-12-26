//! Held, root-scoped authority for literal CFML application mappings.
//! This is additive: unavailable or exhausted certificates do not affect ordinary resolution.
use super::held_names::{self, Kind, Observation, State};
use cap_std::fs::{Dir, Metadata};
use std::collections::BTreeMap;
use std::path::Path;

const MAX_DIRS: usize = 512;
const MAX_NAMES: usize = 16_384;
const MAX_SOURCES: usize = 256;
const MAX_SOURCE_BYTES: u64 = 65_536;
const ROOT_MAPPER: &str = "Application.cfc";

struct Walk {
    names: BTreeMap<String, Option<String>>,
    stamp: Observation,
    ascii_names: bool,
    ignore: Observation,
    gitignore: Observation,
}
struct Source {
    stamp: Observation,
    text: Option<String>,
}
pub(crate) struct Authority {
    enabled: bool,
    initial_mapper: Observation,
    policy: Observation,
    walks: BTreeMap<String, Walk>,
    sources: BTreeMap<String, Source>,
    names: usize,
    source_count: usize,
}
fn leaf(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}
impl Authority {
    pub fn new(dir: &Dir, enabled: bool) -> Self {
        let initial_mapper = held_names::observe(dir, ROOT_MAPPER, Kind::CfmlSource);
        let policy = held_names::observe(dir, "spannercg.json", Kind::Policy);
        Self {
            enabled: enabled
                && initial_mapper.state == State::Regular
                && policy.state != State::Unsafe,
            initial_mapper,
            policy,
            walks: BTreeMap::new(),
            sources: BTreeMap::new(),
            names: 0,
            source_count: 0,
        }
    }
    pub fn visit(&mut self, dir: &Dir, rel: &Path) {
        if !self.enabled {
            return;
        }
        let Some(path) = rel.to_str() else {
            self.enabled = false;
            return;
        };
        if self.walks.len() >= MAX_DIRS || self.walks.contains_key(path) {
            self.enabled = false;
            return;
        }
        let Some((names, stamp)) = held_names::directory_names(dir, path, MAX_NAMES - self.names)
        else {
            self.enabled = false;
            return;
        };
        self.names += names.len();
        let ignore = held_names::observe(dir, &leaf(path, ".ignore"), Kind::Policy);
        let gitignore = held_names::observe(dir, &leaf(path, ".gitignore"), Kind::Policy);
        if ignore.state == State::Unsafe || gitignore.state == State::Unsafe {
            self.enabled = false;
            return;
        }
        let ascii_names = names.iter().all(|n| n.is_ascii());
        let mut folded = BTreeMap::new();
        for n in names {
            folded
                .entry(n.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(n));
        }
        self.walks.insert(
            path.into(),
            Walk {
                names: folded,
                stamp,
                ascii_names,
                ignore,
                gitignore,
            },
        );
    }
    pub fn admit(&mut self, dir: &Dir, path: &str, meta: &Metadata) {
        if !self.enabled || !path.to_ascii_lowercase().ends_with(".cfc") {
            return;
        }
        self.source_count += 1;
        if self.source_count > MAX_SOURCES {
            self.enabled = false;
            return;
        }
        if meta.len() > MAX_SOURCE_BYTES {
            return;
        }
        let stamp = held_names::observe(dir, path, Kind::CfmlSource);
        if !stamp.matches_entry(meta) || (path == ROOT_MAPPER && stamp != self.initial_mapper) {
            return;
        }
        self.sources
            .insert(path.into(), Source { stamp, text: None });
    }
    /// Reuse precisely the certified bytes for ordinary extraction too.
    pub fn read(&mut self, dir: &Dir, path: &str) -> Option<Vec<u8>> {
        if !self.enabled {
            return None;
        }
        let source = self.sources.get_mut(path)?;
        if held_names::observe(dir, path, Kind::CfmlSource) != source.stamp {
            return None;
        }
        let bytes = held_names::read_cfml(dir, path, &source.stamp, MAX_SOURCE_BYTES)?;
        source.text = std::str::from_utf8(&bytes)
            .ok()
            .filter(|s| !s.contains('\0'))
            .map(str::to_owned);
        Some(bytes)
    }
    fn named(&self, dir: &str, name: &str) -> Option<Option<&str>> {
        let walk = self.walks.get(dir)?;
        if !walk.ascii_names {
            return None;
        }
        let entries = &walk.names;
        match entries.get(&name.to_ascii_lowercase()) {
            None => Some(None),
            Some(Some(actual)) => Some(Some(actual)),
            Some(None) => None,
        }
    }
    /// None means unknown/ambiguous, not absent. True means an existing
    /// case-folded physical spelling, even if omitted from admission.
    pub fn exists(&self, path: &str) -> Option<bool> {
        let mut directory = String::new();
        let mut parts = path.split('/').peekable();
        while let Some(p) = parts.next() {
            let Some(actual) = self.named(&directory, p)? else {
                return Some(false);
            };
            if parts.peek().is_none() {
                return Some(true);
            }
            directory = leaf(&directory, actual);
        }
        None
    }
    pub fn scoped(&self, path: &str) -> bool {
        if !self.enabled
            || self.named("", ROOT_MAPPER) != Some(Some(ROOT_MAPPER))
            || self.named("", "Application.cfm") != Some(None)
        {
            return false;
        }
        let mut directory = String::new();
        let mut parts = path.split('/').peekable();
        while let Some(p) = parts.next() {
            if self.named(&directory, p) != Some(Some(p)) {
                return false;
            }
            if parts.peek().is_none() {
                return true;
            }
            directory = leaf(&directory, p);
            // Metadata-only nearest-application and nested-checkout proof.
            if ["Application.cfc", "Application.cfm", ".git"]
                .iter()
                .any(|n| self.named(&directory, n) != Some(None))
            {
                return false;
            }
        }
        false
    }
    pub fn ready(&self) -> bool {
        self.enabled
            && self
                .sources
                .get(ROOT_MAPPER)
                .is_some_and(|s| s.text.is_some())
            && self.scoped(ROOT_MAPPER)
    }
    pub fn text(&self, path: &str, hash: &str) -> Option<&str> {
        let s = self.sources.get(path)?.text.as_deref()?;
        if !self.scoped(path) {
            return None;
        }
        (crate::changes::digest(s) == hash).then_some(s)
    }
    pub fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.enabled && held_names::observe(dir, "spannercg.json", Kind::Policy) == self.policy,
            "CFML mapping policy changed before publication; retry"
        );
        for (path, walk) in &self.walks {
            anyhow::ensure!(
                held_names::observe(dir, path, Kind::Directory) == walk.stamp
                    && held_names::observe(dir, &leaf(path, ".ignore"), Kind::Policy)
                        == walk.ignore
                    && held_names::observe(dir, &leaf(path, ".gitignore"), Kind::Policy)
                        == walk.gitignore,
                "CFML mapping directory authority changed before publication; retry"
            );
        }
        for (path, source) in &self.sources {
            if source.text.is_some() {
                anyhow::ensure!(
                    held_names::observe(dir, path, Kind::CfmlSource) == source.stamp,
                    "CFML mapping source changed before publication; retry"
                );
            }
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use cap_std::ambient_authority;
    #[test]
    fn held_mapper_and_marker_changes_reject_stale_certificate() {
        let d = tempfile::tempdir().unwrap();
        let mapper = d.path().join(ROOT_MAPPER);
        std::fs::write(&mapper, "component {}").unwrap();
        let dir = Dir::open_ambient_dir(d.path(), ambient_authority()).unwrap();
        let mut a = Authority::new(&dir, true);
        a.visit(&dir, Path::new(""));
        a.admit(
            &dir,
            ROOT_MAPPER,
            &dir.symlink_metadata(ROOT_MAPPER).unwrap(),
        );
        assert_eq!(a.read(&dir, ROOT_MAPPER).unwrap(), b"component {}");
        assert!(a.ready());
        a.recheck(&dir).unwrap();
        std::fs::write(&mapper, "component { }").unwrap();
        assert!(a.recheck(&dir).is_err());
        assert!(a.read(&dir, ROOT_MAPPER).is_none());
        let mut a = Authority::new(&dir, true);
        a.visit(&dir, Path::new(""));
        a.admit(
            &dir,
            ROOT_MAPPER,
            &dir.symlink_metadata(ROOT_MAPPER).unwrap(),
        );
        assert!(a.read(&dir, ROOT_MAPPER).is_some());
        a.recheck(&dir).unwrap();
        std::fs::write(d.path().join("Application.cfm"), "").unwrap();
        assert!(a.recheck(&dir).is_err());
    }
}
