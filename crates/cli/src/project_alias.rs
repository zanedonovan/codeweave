//! Operator-selected lexical aliases for already published repositories. No path is opened.
use anyhow::{ensure, Context, Result};
use std::{collections::BTreeMap, path::Path};

const MAX_ALIASES: usize = 32;
const MAX_TOTAL_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct ProjectAliases(BTreeMap<String, String>);

// Deliberately use one canonical spelling, independent of filesystem state.
fn valid_path(path: &str) -> bool {
    path.len() <= crate::catalog::MAX_TEXT_BYTES
        && !path.chars().any(|c| c.is_control() || c == '\\')
        && path
            .strip_prefix('/')
            .is_some_and(|tail| tail.split('/').all(|part| !matches!(part, "" | "." | "..")))
}

impl ProjectAliases {
    pub(crate) fn new(entries: &[String], db: &Path) -> Result<Self> {
        ensure!(cfg!(unix), "project aliases require Unix absolute paths");
        ensure!(
            !entries.is_empty() && entries.len() <= MAX_ALIASES,
            "project alias count exceeds bounds"
        );
        ensure!(
            entries
                .iter()
                .try_fold(0usize, |n, s| n.checked_add(s.len()))
                .is_some_and(|n| n <= MAX_TOTAL_BYTES),
            "project alias bytes exceed bounds"
        );
        let mut aliases = BTreeMap::<String, String>::new();
        for entry in entries {
            let (path, repo) = entry
                .rsplit_once('=')
                .context("expected PATH=REPO project alias")?;
            ensure!(valid_path(path), "invalid absolute lexical project alias");
            ensure!(
                crate::local_transport::valid_identity(repo),
                "invalid project alias repository"
            );
            ensure!(
                !aliases.keys().any(|existing| {
                    Path::new(existing).starts_with(path) || Path::new(path).starts_with(existing)
                }),
                "duplicate or overlapping project aliases"
            );
            aliases.insert(path.into(), repo.into());
        }
        let store = cg_core::Store::open_read_only(db)?;
        let view = store.read_view()?;
        for repo in aliases.values() {
            ensure!(
                view.unindexed(repo).is_ok_and(|unindexed| !unindexed),
                "project alias requires a published repository"
            );
        }
        Ok(Self(aliases))
    }

    pub(crate) fn select(&self, path: &str, repo: Option<&str>) -> Result<&str> {
        ensure!(valid_path(path), "invalid absolute lexical project alias");
        let selected = self
            .0
            .get(path)
            .context("projectPath is not a configured alias")?;
        ensure!(
            repo.is_none_or(|r| r == selected),
            "repo and projectPath select different repositories"
        );
        Ok(selected)
    }
}
