//! Published source bytes, not Git status, timestamps, or extraction cache misses.
use crate::corpus;
use anyhow::Result;
use cg_core::{GraphFile, SourceManifest};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceChanges {
    pub base_revision: Option<String>,
    pub files_checked: usize,
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
}
impl SourceChanges {
    fn new(revision: Option<&str>) -> Self {
        Self {
            base_revision: revision.map(str::to_owned),
            ..Default::default()
        }
    }

    fn observe(&mut self, path: &str, now: (&str, &str), old: Option<(&str, &str)>) {
        self.files_checked += 1;
        match old {
            None => self.added.push(path.to_owned()),
            Some(previous) if previous != now => self.modified.push(path.to_owned()),
            _ => (),
        }
    }
    pub(crate) fn published(previous: Option<&cg_core::Snapshot>, current: &[GraphFile]) -> Self {
        let mut delta = Self::new(previous.map(|p| p.revision.as_str()));
        let mut old: BTreeMap<&str, (&str, &str)> = previous
            .iter()
            .flat_map(|s| &s.files)
            .map(|f| {
                (
                    f.path.as_str(),
                    (f.language.as_str(), f.content_hash.as_str()),
                )
            })
            .collect();
        for f in current {
            delta.observe(
                &f.path,
                (&f.language, &f.content_hash),
                old.remove(f.path.as_str()),
            );
        }
        delta.removed.extend(old.into_keys().map(str::to_owned));
        delta
    }
}
/// Compare live source to metadata captured in one consistent read-only view. Does not publish.
pub fn source_changes(
    snapshot: SourceManifest,
    root: &Path,
    checkout: std::fs::File,
    excludes: &[String],
) -> Result<SourceChanges> {
    let corpus = corpus::scan_pinned(root, cap_std::fs::Dir::from_std_file(checkout), excludes)?;
    let mut delta = SourceChanges::new(Some(&snapshot.revision));
    let mut old = snapshot.files;
    for entry in corpus.files {
        let bytes = corpus::read(&corpus.dir, Path::new(&entry.path), corpus::SOURCE_LIMIT)?;
        if let Some(text) = accepted_text(bytes) {
            let previous = old.remove(&entry.path);
            delta.observe(
                &entry.path,
                (&entry.language, &digest(&text)),
                previous.as_ref().map(|(l, h)| (l.as_str(), h.as_str())),
            );
        }
    }
    delta.removed.extend(old.into_keys());
    Ok(delta)
}

pub(crate) fn accepted_text(bytes: Vec<u8>) -> Option<String> {
    String::from_utf8(bytes).ok().filter(|s| !s.contains('\0'))
}
pub(crate) fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
