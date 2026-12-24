//! Transient authority for the new C# explicit-slot profile. The existing
//! scanner is the only source-discovery walk; this module samples held names
//! at that walk and at publication, without opening omitted source bodies.
use super::held_names::{self, Kind, Observation, State};
use cap_std::fs::{Dir, Metadata};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAX_DIRS: usize = 2048;
const MAX_SOURCES: usize = 8192;

struct Walk {
    directory: Observation,
    gitignore: Observation,
    ignore: Observation,
}
impl Walk {
    fn sample(dir: &Dir, path: &str) -> Self {
        let leaf = |name: &str| {
            if path.is_empty() {
                name.to_owned()
            } else {
                format!("{path}/{name}")
            }
        };
        Self {
            directory: held_names::observe(dir, path, Kind::Directory),
            gitignore: held_names::observe(dir, &leaf(".gitignore"), Kind::Policy),
            ignore: held_names::observe(dir, &leaf(".ignore"), Kind::Policy),
        }
    }
    fn trusted(&self) -> bool {
        self.directory.state == State::Regular
            && self.gitignore.state != State::Unsafe
            && self.ignore.state != State::Unsafe
    }
    fn same(&self, other: &Self) -> bool {
        self.directory == other.directory
            && self.gitignore == other.gitignore
            && self.ignore == other.ignore
    }
}

pub(crate) struct Authority {
    fixed_policy: Option<Observation>,
    walks: BTreeMap<String, Walk>,
    git_markers: BTreeMap<String, Observation>,
    initial: BTreeMap<String, Observation>,
    bound: BTreeSet<String>,
    exhausted: bool,
}

impl Authority {
    pub fn new(dir: &Dir, enabled: bool) -> Self {
        let enabled = enabled && cfg!(target_os = "linux");
        Self {
            fixed_policy: enabled.then(|| held_names::observe(dir, "spannercg.json", Kind::Policy)),
            walks: BTreeMap::new(),
            git_markers: BTreeMap::new(),
            initial: BTreeMap::new(),
            bound: BTreeSet::new(),
            exhausted: !enabled,
        }
    }

    /// Called only when the ordinary scanner already visits this directory.
    /// The fixed ignore names are metadata-only here; their reads stay in the
    /// existing scanner and are never duplicated by this proof.
    pub fn visit(&mut self, dir: &Dir, path: &Path) {
        if self.exhausted {
            return;
        }
        let Some(path) = path.to_str() else {
            self.exhausted = true;
            return;
        };
        if path.len() > 4096 || self.walks.len() >= MAX_DIRS {
            self.exhausted = true;
            return;
        }
        let path = path.replace(std::path::MAIN_SEPARATOR, "/");
        let observed = Walk::sample(dir, &path);
        if let Some(prior) = self.walks.get(&path) {
            if !prior.same(&observed) {
                self.exhausted = true;
            }
        } else {
            self.walks.insert(path, observed);
        }
    }

    /// Sample the exact nested marker *before* the scanner classifies a
    /// directory. A regular .git pointer can change in place without changing
    /// the enclosing directory's names or timestamps.
    pub fn classify(&mut self, dir: &Dir, path: &Path) {
        if self.exhausted {
            return;
        }
        let Some(path) = path.to_str() else {
            self.exhausted = true;
            return;
        };
        if path.is_empty() || path.len() > 4096 || self.git_markers.len() >= MAX_DIRS {
            self.exhausted = true;
            return;
        }
        let path = path.replace(std::path::MAIN_SEPARATOR, "/");
        let observed = held_names::observe(dir, &format!("{path}/.git"), Kind::GitMarker);
        if let Some(prior) = self.git_markers.get(&path) {
            if prior != &observed {
                self.exhausted = true;
            }
        } else {
            self.git_markers.insert(path, observed);
        }
    }

    /// Only actual admitted C# entries reach here. Require their existing
    /// directory-entry metadata to match the held leaf before source ingestion.
    pub fn admit(&mut self, dir: &Dir, path: &str, meta: &Metadata) {
        if self.exhausted {
            return;
        }
        if self.initial.len() >= MAX_SOURCES {
            self.exhausted = true;
            return;
        }
        let stamp = held_names::observe(dir, path, Kind::Csharp);
        if stamp.matches_entry(meta) {
            if self.initial.insert(path.into(), stamp).is_some() {
                self.exhausted = true;
            }
        }
    }

    /// Use the same bytes from the held regular file, not a second source
    /// read for the proof. If unavailable, the caller retains ordinary scanner
    /// behavior but this path cannot contribute a new source certificate.
    pub fn read(&mut self, dir: &Dir, path: &str) -> Option<Vec<u8>> {
        if self.exhausted {
            return None;
        }
        let initial = self.initial.get(path)?;
        let bytes = held_names::read_csharp(dir, path, initial)?;
        self.bound.insert(path.into());
        Some(bytes)
    }

    pub fn complete(&self, scope: &str, admitted: &BTreeSet<String>) -> bool {
        if self.exhausted
            || self
                .fixed_policy
                .as_ref()
                .is_none_or(|s| s.state == State::Unsafe)
        {
            return false;
        }
        let Some((root, project)) = scope_root(scope) else {
            return false;
        };
        // Every relevant directory from the original walk and its ancestors
        // must have an authenticated before-walk observation.
        if !root.ancestors().all(|p| {
            p.to_str()
                .is_some_and(|p| self.walks.get(p).is_some_and(Walk::trusted))
        }) {
            return false;
        }
        if self
            .walks
            .iter()
            .any(|(path, stamp)| relevant_dir(root, project, Path::new(path)) && !stamp.trusted())
        {
            return false;
        }
        if self
            .walks
            .keys()
            .filter(|p| !p.is_empty() && relevant_dir(root, project, Path::new(p)))
            .any(|p| {
                self.git_markers
                    .get(p)
                    .is_none_or(|m| m.state == State::Unsafe)
            })
        {
            return false;
        }
        admitted
            .iter()
            .filter(|p| relevant_source(root, project, Path::new(p)))
            .all(|p| {
                self.bound.contains(p)
                    && Path::new(p).ancestors().skip(1).all(|a| {
                        a.to_str()
                            .is_some_and(|a| self.walks.get(a).is_some_and(Walk::trusted))
                    })
            })
    }

    /// No new traversal. Any actual change in this finite admitted-name proof
    /// (including an ignored name added after scan) refuses publication/no-op.
    pub fn recheck(&self, dir: &Dir, scopes: &BTreeSet<&str>) -> anyhow::Result<()> {
        if scopes.is_empty() {
            return Ok(());
        }
        anyhow::ensure!(
            !self.exhausted
                && self.fixed_policy.as_ref()
                    == Some(&held_names::observe(dir, "spannercg.json", Kind::Policy)),
            "C# qualified admission policy changed before publication; retry"
        );
        let roots: Vec<_> = scopes.iter().filter_map(|s| scope_root(s)).collect();
        anyhow::ensure!(
            roots.len() == scopes.len(),
            "C# qualified source scope unavailable"
        );
        for (path, old) in &self.walks {
            if roots
                .iter()
                .any(|(root, project)| relevant_dir(root, *project, Path::new(path)))
            {
                anyhow::ensure!(
                    old.same(&Walk::sample(dir, path)),
                    "C# qualified directory authority changed before publication; retry"
                );
            }
        }
        for (path, old) in &self.git_markers {
            if roots
                .iter()
                .any(|(root, project)| relevant_dir(root, *project, Path::new(path)))
            {
                anyhow::ensure!(
                    &held_names::observe(dir, &format!("{path}/.git"), Kind::GitMarker) == old,
                    "C# qualified nested repository marker changed before publication; retry"
                );
            }
        }
        for path in &self.bound {
            if roots
                .iter()
                .any(|(root, project)| relevant_source(root, *project, Path::new(path)))
            {
                anyhow::ensure!(
                    self.initial.get(path) == Some(&held_names::observe(dir, path, Kind::Csharp)),
                    "C# qualified source authority changed before publication; retry"
                );
            }
        }
        Ok(())
    }
}

fn scope_root(scope: &str) -> Option<(&Path, bool)> {
    if let Some(marker) = scope.strip_prefix("project:") {
        Some((Path::new(marker).parent()?, true))
    } else {
        Some((Path::new(scope.strip_prefix("directory:")?), false))
    }
}
fn relevant_dir(root: &Path, project: bool, path: &Path) -> bool {
    root.starts_with(path) || (project && path.starts_with(root))
}
fn relevant_source(root: &Path, project: bool, path: &Path) -> bool {
    if project {
        path.starts_with(root)
    } else {
        path.parent() == Some(root)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn held_csharp_read_refuses_leaf_replacement_before_ingestion() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("repo");
        fs::create_dir(&p).unwrap();
        let outside = d.path().join("outside.cs");
        fs::write(&outside, b"namespace N; public class Fox {}").unwrap();
        let source = p.join("Type.cs");
        let body = b"namespace N; public class Box {}";
        for replacement in ["same-size-inode", "symlink", "hardlink"] {
            fs::write(&source, body).unwrap();
            let dir = Dir::open_ambient_dir(&p, ambient_authority()).unwrap();
            let mut proof = Authority::new(&dir, true);
            proof.visit(&dir, Path::new(""));
            proof.admit(&dir, "Type.cs", &dir.symlink_metadata("Type.cs").unwrap());
            assert!(proof.initial.contains_key("Type.cs"));
            match replacement {
                "same-size-inode" => {
                    let next = p.join("Next.cs");
                    fs::write(&next, b"namespace N; public class Fox {}").unwrap();
                    fs::rename(next, &source).unwrap();
                }
                "symlink" => {
                    fs::remove_file(&source).unwrap();
                    symlink(&outside, &source).unwrap();
                }
                _ => fs::hard_link(&source, d.path().join("linked.cs")).unwrap(),
            }
            assert!(proof.read(&dir, "Type.cs").is_none(), "{replacement}");
            let admitted = BTreeSet::from(["Type.cs".into()]);
            assert!(!proof.complete("directory:", &admitted));
            fs::remove_file(&source).unwrap();
            if replacement == "hardlink" {
                fs::remove_file(d.path().join("linked.cs")).unwrap();
            }
        }
        fs::write(&source, body).unwrap();
        let dir = Dir::open_ambient_dir(&p, ambient_authority()).unwrap();
        let mut proof = Authority::new(&dir, true);
        proof.visit(&dir, Path::new(""));
        proof.admit(&dir, "Type.cs", &dir.symlink_metadata("Type.cs").unwrap());
        assert_eq!(
            proof.read(&dir, "Type.cs").as_deref(),
            Some(body.as_slice())
        );
        assert!(proof.complete("directory:", &BTreeSet::from(["Type.cs".into()])));
    }
}
