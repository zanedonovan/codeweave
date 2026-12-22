//! Recompute possible C-family function-pointer dispatch from one published,
//! explicitly source-bearing repository snapshot. Never consult its worktree.
use crate::{changes, erlang_c_links::Bridge};
use anyhow::{ensure, Context, Result};
use cg_core::{Edge, Store};
use serde::Serialize;
use std::collections::BTreeSet;

const SOURCE_BUDGET: usize = 128 * 1024 * 1024;
const TICK_FILES: usize = 16;

/// Counts for the *source-scan* stage, not delivery, callback execution, or
/// a fraction of overall indexing time. No names, paths, or source text.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct CDispatchProgress {
    pub scanned: usize,
    pub total: usize,
}

/// Computed edges, never previously stored `GraphFile.edges` re-emitted as
/// new work. Edges retain location and C bridge provenance within this repo.
#[derive(Debug, Serialize)]
pub struct CDispatchObservation {
    /// Conservative static candidates, not an exhaustive runtime target set.
    /// Ambiguous symbols and bounded registration sets can abstain.
    pub semantics: &'static str,
    pub revision: String,
    pub scanned: usize,
    pub edges: Vec<Edge>,
}

/// Invokes the real native scan and synthesis again. All C/C++ inputs must
/// have retained source; SCIP or partial inputs or missing auxiliary fragment
/// bytes are explicitly unsupported. Other repository scopes are not read.
/// Observer failure aborts; neither graph nor cache is changed.
pub fn observe_c_dispatch(
    store: &Store,
    repo: &str,
    mut observe: impl FnMut(CDispatchProgress) -> Result<()>,
) -> Result<CDispatchObservation> {
    let snapshot = store
        .retained_snapshot_for_languages(
            repo,
            &["c", "cpp"],
            crate::corpus::SOURCE_LIMIT as usize,
            SOURCE_BUDGET,
        )?
        .context("repository is not indexed")?;
    let total = snapshot.files.len();
    // Check source identity and scope before dispatch callbacks become observable.
    for f in &snapshot.files {
        ensure!(
            f.diagnostics.is_empty(),
            "partial C/C++ input cannot be independently replayed"
        );
        ensure!(
            !f.nodes
                .iter()
                .any(|n| n.kind == "file" && n.metadata.get("scipDocumentHash").is_some()),
            "compiler-covered C/C++ input requires the original overlay"
        );
        let s = f
            .source
            .as_deref()
            .context("C/C++ source was not retained")?;
        ensure!(
            changes::digest(s) == f.content_hash,
            "retained source and indexed revision disagree"
        );
    }
    let mut bridge = Bridge::default();
    for (i, f) in snapshot.files.iter().enumerate() {
        let s = f
            .source
            .as_deref()
            .context("C/C++ source was not retained")?;
        ensure!(
            bridge.try_scan(f, s),
            "C dispatch scanner cannot certify a source file"
        );
        let scanned = i + 1;
        if scanned < total && (scanned == 1 || scanned % TICK_FILES == 0) {
            observe(CDispatchProgress { scanned, total })?;
        }
    }
    ensure!(
        !bridge.needs_unretained_aux(),
        "required auxiliary C fragment was not retained"
    );
    let edges = bridge
        .apply(&BTreeSet::new())
        .into_values()
        .flatten()
        .collect();
    if total != 0 {
        observe(CDispatchProgress {
            scanned: total,
            total,
        })?;
    }
    Ok(CDispatchObservation {
        semantics: "possible-static-candidates",
        revision: snapshot.revision,
        scanned: total,
        edges,
    })
}
