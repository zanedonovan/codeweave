//! Operator-selected local Git *topology*, not permission to read source or select an archive.
use anyhow::{Context, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[cfg(unix)]
mod topology;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tree {
    root: PathBuf,
    common_dir: PathBuf,
    #[serde(skip)]
    root_id: (u64, u64),
    #[serde(skip)]
    common_id: (u64, u64),
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Mismatch {
    worktree_root: PathBuf,
    index_root: PathBuf,
}
impl Mismatch {
    fn message(&self, verbose: bool) -> String {
        let kind = if verbose {
            "different git working tree"
        } else {
            "different git worktree"
        };
        format!(
            "This graph is from a {kind}: {}. You are working in {}. To index that checkout separately, use codeweave index (compatibility name: spannercg index) with its own --repo or --db.",
            self.index_root.display(), self.worktree_root.display()
        )
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Check {
    working: Option<Tree>,
    indexed: Option<Tree>,
    mismatch: Option<Mismatch>,
    /// Same held index directory that was inspected. Never printed or persisted here.
    #[serde(skip)]
    binding: Option<String>,
}
impl Check {
    pub(super) fn show(&self) -> Result<serde_json::Value> {
        let mut v = serde_json::to_value(self)?;
        v["warning"] = self.mismatch.as_ref().map(|m| m.message(true)).into();
        Ok(v)
    }
    pub(super) fn query(
        &self,
        store: &cg_core::Store,
        repo: &str,
        name: &str,
        args: &serde_json::Value,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<serde_json::Value> {
        // A stdio session explicitly opting into attribution must not serve a different
        // checkout under the configured repo. The binding and result use one snapshot.
        let mut out = store.query_checkout_cancellable(
            repo,
            self.binding
                .as_deref()
                .context("configured index checkout unavailable")?,
            name,
            args,
            stop,
        )?;
        if let Some(mismatch) = &self.mismatch {
            out["worktreeNotice"] = mismatch.message(name == "status").into();
        }
        Ok(out)
    }
}
pub(super) fn check(start: &Path, index: &Path) -> Result<Check> {
    #[cfg(unix)]
    {
        topology::check(start, index)
    }
    #[cfg(not(unix))]
    {
        let _ = (start, index);
        anyhow::bail!("local worktree attribution requires a supported Unix filesystem")
    }
}

/// Kept only in an explicitly configured local stdio handler. Retaining directory
/// handles prevents later path reuse from changing the meaning of that selection.
pub(super) struct LocalRoots {
    #[cfg(unix)]
    data: topology::LocalRoots,
}
impl LocalRoots {
    pub(super) fn new(start: &Path, index: &Path) -> Result<Self> {
        #[cfg(unix)]
        {
            Ok(Self {
                data: topology::LocalRoots::new(start, index)?,
            })
        }
        #[cfg(not(unix))]
        {
            let _ = (start, index);
            anyhow::bail!("local worktree attribution requires Unix")
        }
    }
    pub(super) fn inspect(&self) -> Result<Check> {
        #[cfg(unix)]
        {
            self.data.check()
        }
        #[cfg(not(unix))]
        {
            anyhow::bail!("local worktree attribution requires Unix")
        }
    }
}
