//! Initial admitted names and fixed metadata-only witnesses for mixed Razor.
use super::held_names::{self, Kind, Observation, State};
use cap_std::fs::{Dir, Metadata};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const MAX_SOURCES: usize = 128;
const MAX_PROJECTS: usize = 128;
const MAX_DIRS: usize = 2048;
const SOURCE_BYTES: u64 = 256 * 1024;
const PROJECT_BYTES: u64 = 16 * 1024;
const BUILD_NAMES: [&str; 2] = ["Directory.Build.props", "Directory.Build.targets"];

pub(crate) struct Authority {
    exhausted: bool,
    sources: BTreeMap<String, Observation>,
    projects: BTreeMap<String, Observation>,
    build: BTreeMap<String, [Observation; 2]>,
    imports: BTreeMap<String, Observation>,
    bound: BTreeSet<String>,
}

fn build_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}
fn build_observations(dir: &Dir, parent: &str) -> [Observation; 2] {
    BUILD_NAMES
        .map(|name| held_names::observe(dir, &build_path(parent, name), Kind::RazorBuildMarker))
}
fn project_root(marker: &str) -> &Path {
    Path::new(marker).parent().unwrap_or(Path::new(""))
}
fn within(path: &str, root: &Path) -> bool {
    Path::new(path).starts_with(root)
}

impl Authority {
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            exhausted: !enabled || !cfg!(target_os = "linux"),
            sources: BTreeMap::new(),
            projects: BTreeMap::new(),
            build: BTreeMap::new(),
            imports: BTreeMap::new(),
            bound: BTreeSet::new(),
        }
    }
    pub(crate) fn enabled(&self) -> bool {
        !self.exhausted
    }
    /// Only the ordinary scanner's already visited directories, no additional listing.
    pub(crate) fn visit(&mut self, dir: &Dir, path: &Path) {
        if self.exhausted {
            return;
        }
        let Some(path) = path.to_str() else {
            self.exhausted = true;
            return;
        };
        if path.len() > 1024 || self.build.len() >= MAX_DIRS {
            self.exhausted = true;
            return;
        }
        let observed = build_observations(dir, path);
        let imports =
            held_names::observe(dir, &build_path(path, "_Imports.razor"), Kind::RazorSource);
        if self.imports.insert(path.to_owned(), imports).is_some() {
            self.exhausted = true;
        }
        if self.build.insert(path.to_owned(), observed).is_some() {
            self.exhausted = true;
        }
    }
    pub(crate) fn admit_source(&mut self, dir: &Dir, path: &str, meta: &Metadata) {
        if self.exhausted {
            return;
        }
        if self.sources.len() >= MAX_SOURCES {
            self.exhausted = true;
            return;
        }
        let stamp = held_names::observe(dir, path, Kind::RazorSource);
        if !stamp.matches_entry(meta) || self.sources.insert(path.to_owned(), stamp).is_some() {
            self.exhausted = true;
        }
    }
    /// Called only for a regular non-ignored marker reached by original scan.
    /// All other omitted project markers are covered by CsharpOmissions.
    pub(crate) fn admit_project(&mut self, dir: &Dir, path: &str, meta: &Metadata) {
        if self.exhausted {
            return;
        }
        if self.projects.len() >= MAX_PROJECTS {
            self.exhausted = true;
            return;
        }
        let stamp = held_names::observe(dir, path, Kind::RazorProject);
        if !stamp.matches_entry(meta) || self.projects.insert(path.to_owned(), stamp).is_some() {
            self.exhausted = true;
        }
    }
    /// Reuse these exact bytes for ordinary extraction. If unavailable, old
    /// extraction proceeds as before; mixed certificates cannot use that path.
    pub(crate) fn read_source(&mut self, dir: &Dir, path: &str) -> Option<Vec<u8>> {
        if self.exhausted {
            return None;
        }
        let prior = self.sources.get(path)?;
        let bytes = held_names::read_razor(dir, path, Kind::RazorSource, prior, SOURCE_BYTES)?;
        self.bound.insert(path.to_owned());
        Some(bytes)
    }
    pub(crate) fn complete(&self, marker: &str, admitted: &BTreeSet<String>) -> bool {
        if self.exhausted || !self.projects.contains_key(marker) {
            return false;
        }
        let root = project_root(marker);
        // Default SDK globs may include nested projects' sources. We do not
        // interpret compile exclusions, so any competing nested marker abstains.
        if self.projects.keys().any(|p| p != marker && within(p, root)) {
            return false;
        }
        if !root.ancestors().all(|p| {
            p.to_str()
                .and_then(|s| self.build.get(s))
                .is_some_and(|obs| obs.iter().all(|v| v.state == State::Missing))
        }) {
            return false;
        }
        admitted
            .iter()
            .filter(|p| within(p, root))
            .all(|p| self.bound.contains(p))
            && self
                .sources
                .keys()
                .filter(|p| within(p, root))
                .all(|p| admitted.contains(p))
    }
    pub(crate) fn imports_state(&self, dir: &Dir, parent: &str) -> Option<State> {
        let path = build_path(parent, "_Imports.razor");
        let initial = self.imports.get(parent)?;
        if initial != &held_names::observe(dir, &path, Kind::RazorSource) {
            return None;
        }
        match initial.state {
            State::Missing => Some(State::Missing),
            State::Regular
                if self.sources.get(&path) == Some(initial) && self.bound.contains(&path) =>
            {
                Some(State::Regular)
            }
            _ => None,
        }
    }
    pub(crate) fn read_project(&self, dir: &Dir, marker: &str) -> Option<Vec<u8>> {
        if self.exhausted {
            return None;
        }
        held_names::read_razor(
            dir,
            marker,
            Kind::RazorProject,
            self.projects.get(marker)?,
            PROJECT_BYTES,
        )
    }
    /// No new walks or source bytes. CsharpAuthority separately rechecks all
    /// participating originally walked directories and their names.
    pub(crate) fn recheck(&self, dir: &Dir, markers: &BTreeSet<&str>) -> anyhow::Result<()> {
        if markers.is_empty() {
            return Ok(());
        }
        anyhow::ensure!(!self.exhausted, "Razor mixed admission authority exhausted");
        for marker in markers {
            let root = project_root(marker);
            anyhow::ensure!(
                self.projects.get(*marker)
                    == Some(&held_names::observe(dir, marker, Kind::RazorProject)),
                "Razor mixed project marker changed before publication; retry"
            );
            for parent in root.ancestors() {
                let parent = parent
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("Razor mixed ancestor unavailable"))?;
                anyhow::ensure!(
                    self.build.get(parent) == Some(&build_observations(dir, parent)),
                    "Razor mixed build marker changed before publication; retry"
                );
            }
            for (parent, initial) in self.imports.iter().filter(|(p, _)| within(p, root)) {
                anyhow::ensure!(
                    initial
                        == &held_names::observe(
                            dir,
                            &build_path(parent, "_Imports.razor"),
                            Kind::RazorSource
                        ),
                    "Razor mixed imports authority changed before publication; retry"
                );
            }
            for path in self.bound.iter().filter(|p| within(p, root)) {
                anyhow::ensure!(
                    self.sources.get(path)
                        == Some(&held_names::observe(dir, path, Kind::RazorSource)),
                    "Razor mixed source changed before publication; retry"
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
    fn original_source_and_marker_stamps_and_absence_are_required() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        std::fs::write(root.join("_Imports.razor"), "@using App\n").unwrap();
        std::fs::write(root.join("App.csproj"), "project\n").unwrap();
        let dir = Dir::open_ambient_dir(root, ambient_authority()).unwrap();
        let mut a = Authority::new(true);
        a.visit(&dir, Path::new(""));
        a.admit_source(
            &dir,
            "_Imports.razor",
            &dir.symlink_metadata("_Imports.razor").unwrap(),
        );
        a.admit_project(
            &dir,
            "App.csproj",
            &dir.symlink_metadata("App.csproj").unwrap(),
        );
        assert_eq!(
            a.read_source(&dir, "_Imports.razor").unwrap(),
            b"@using App\n"
        );
        assert_eq!(a.read_project(&dir, "App.csproj").unwrap(), b"project\n");
        let sources = BTreeSet::from(["_Imports.razor".to_owned()]);
        let markers = BTreeSet::from(["App.csproj"]);
        assert!(a.complete("App.csproj", &sources));
        assert_eq!(a.imports_state(&dir, ""), Some(State::Regular));
        a.recheck(&dir, &markers).unwrap();
        // Same-size in-place source edit is not covered by the original held leaf.
        std::fs::write(root.join("_Imports.razor"), "@using New\n").unwrap();
        assert!(a.read_source(&dir, "_Imports.razor").is_none());
        assert!(a.imports_state(&dir, "").is_none());
        assert!(a.recheck(&dir, &markers).is_err());
        std::fs::write(root.join("App.csproj"), "changed\n").unwrap();
        assert!(a.read_project(&dir, "App.csproj").is_none());
        let mut fresh = Authority::new(true);
        fresh.visit(&dir, Path::new(""));
        fresh.admit_source(
            &dir,
            "_Imports.razor",
            &dir.symlink_metadata("_Imports.razor").unwrap(),
        );
        fresh.admit_project(
            &dir,
            "App.csproj",
            &dir.symlink_metadata("App.csproj").unwrap(),
        );
        assert!(fresh.read_source(&dir, "_Imports.razor").is_some());
        fresh.recheck(&dir, &markers).unwrap();
        std::fs::write(root.join("Directory.Build.props"), "<Project/>").unwrap();
        assert!(fresh.recheck(&dir, &markers).is_err());
    }
    #[test]
    fn unsafe_and_oversized_sources_never_supply_held_bytes() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let dir = Dir::open_ambient_dir(root, ambient_authority()).unwrap();
        std::fs::write(
            root.join("Huge.razor"),
            vec![b'x'; SOURCE_BYTES as usize + 1],
        )
        .unwrap();
        let mut a = Authority::new(true);
        a.visit(&dir, Path::new(""));
        a.admit_source(
            &dir,
            "Huge.razor",
            &dir.symlink_metadata("Huge.razor").unwrap(),
        );
        assert!(a.read_source(&dir, "Huge.razor").is_none());
        std::fs::write(root.join("Linked.razor"), "x").unwrap();
        std::fs::hard_link(root.join("Linked.razor"), root.join("Alias.razor")).unwrap();
        a.admit_source(
            &dir,
            "Linked.razor",
            &dir.symlink_metadata("Linked.razor").unwrap(),
        );
        assert!(!a.enabled());
        assert!(a.read_source(&dir, "Linked.razor").is_none());
    }
}
