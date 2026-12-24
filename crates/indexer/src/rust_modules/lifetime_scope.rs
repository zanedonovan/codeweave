//! Held-source identity and literal module-name proof for the strict lifetime profile.
//! Omitted competing module spellings are metadata-only, never source reads.
use super::{parent, Addr, Bridge, Map};
use cap_std::fs::Dir;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) use crate::corpus::held_names::SourceStamp;
use crate::corpus::held_names::{self, Kind, Observation, State};

// The previously audited Rust lifetime profile keeps its exact Rust path policy.
pub(super) fn read(dir: &Dir, path: &str) -> Option<(Vec<u8>, SourceStamp)> {
    held_names::read(dir, path, Kind::Rust)
}
fn observe(dir: &Dir, path: &str) -> Observation {
    held_names::observe(dir, path, Kind::Rust)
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
