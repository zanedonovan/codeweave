//! Opt-in local stdio observations. Query output remains indexed evidence.
use super::{
    checkout::Checkout,
    observation::{observe_held, CheckoutEvidence},
};
use anyhow::{ensure, Result};
use cg_core::{ReadView, Store};
use serde_json::{json, Value};
use std::path::Path;
use tokio_util::sync::CancellationToken;

// observe_held caps each actual source read at four MiB. Never sample all paths
// in a result, traverse the checkout, or resolve a caller-supplied path.
const MAX_FILES: usize = 4;
pub(crate) struct LocalFreshness {
    checkout: Checkout,
    verified_source: bool,
}
impl LocalFreshness {
    pub(crate) fn new(root: &Path) -> Result<Self> {
        Ok(Self {
            checkout: Checkout::open(root)?,
            verified_source: false,
        })
    }
    pub(crate) fn new_verified(root: &Path) -> Result<Self> {
        let mut value = Self::new(root)?;
        value.verified_source = true;
        Ok(value)
    }
    pub(crate) fn verified(&self) -> bool { self.verified_source }

    #[cfg(unix)]
    fn query_verified(
        &self, store: &Store, repo: &str, tool: &str, args: &Value,
        cancel: Option<CancellationToken>,
    ) -> Result<Value> {
        let binding = self.checkout.binding()?;
        ensure!(
            Checkout::open(&self.checkout.root)?.binding()? == binding,
            "checkout identity changed before verified navigation"
        );
        let stopped = cancel.clone();
        let response = store.query_verified_navigation_cancellable(
            repo, &binding, tool, args,
            move || stopped.as_ref().is_some_and(CancellationToken::is_cancelled),
            |path, digest| {
                ensure!(!cancel.as_ref().is_some_and(CancellationToken::is_cancelled), "request cancelled");
                super::observation::sample_context(&self.checkout, path, digest)
            },
        )?;
        let visible = Checkout::open(&self.checkout.root)?;
        ensure!(visible.binding()? == binding, "checkout identity changed during verified navigation");
        ensure!(!cancel.as_ref().is_some_and(CancellationToken::is_cancelled), "request cancelled");
        Ok(response)
    }

    #[cfg(not(unix))]
    fn query_verified(&self, _: &Store, _: &str, _: &str, _: &Value, _: Option<CancellationToken>) -> Result<Value> {
        anyhow::bail!("verified checkout navigation is supported on Unix")
    }

    pub(crate) fn query(
        &self,
        store: &Store,
        repo: &str,
        tool: &str,
        args: &Value,
        cancel: Option<CancellationToken>,
    ) -> Result<Value> {
        if self.verified_source {
            return self.query_verified(store, repo, tool, args, cancel);
        }
        let stopped = cancel.clone();
        store.query_observed_cancellable(
            repo,
            tool,
            args,
            move || {
                stopped
                    .as_ref()
                    .is_some_and(CancellationToken::is_cancelled)
            },
            |view, result| self.annotate(view, repo, result, cancel.as_ref()),
        )
    }

    fn annotate(
        &self,
        view: &ReadView<'_>,
        repo: &str,
        result: &mut Value,
        cancel: Option<&CancellationToken>,
    ) -> Result<()> {
        // Rebind on every request: a newer publication can change the binding.
        view.checkout_repo(Some(repo), &self.checkout.binding()?)?;
        let revision = view.snapshot_revision(repo)?;
        ensure!(
            result["repo"] == repo && result["revision"] == revision,
            "unbound response"
        );
        let mut paths = Vec::new();
        if let Some(path) = result["file"].as_str() {
            paths.push(path.to_owned());
        }
        if let Some(nodes) = result["nodes"].as_array() {
            for node in nodes.iter().filter(|n| n["repo"] == repo) {
                if let Some(path) = node["filePath"].as_str() {
                    if !paths.iter().any(|p| p == path) {
                        paths.push(path.to_owned());
                    }
                }
            }
        }
        let mut files = Vec::new();
        for path in paths.iter().take(MAX_FILES) {
            ensure!(
                !cancel.is_some_and(CancellationToken::is_cancelled),
                "request cancelled"
            );
            // Only project the verdict; an observation can contain live text on
            // match, but it MUST NOT be serialized into this response. Unknown
            // identity, changed path, protected or over-budget data is not a match.
            let evidence = observe_held(view, repo, path, Some(&self.checkout))
                .map_or(CheckoutEvidence::NotInspected, |value| value.checkout);
            files.push((path, evidence));
        }
        ensure!(
            !cancel.is_some_and(CancellationToken::is_cancelled),
            "request cancelled"
        );

        fn omit(body: &mut Value, verdict: CheckoutEvidence) {
            let reason = match verdict {
                CheckoutEvidence::Drifted =>
                    "file changed on disk after it was last indexed; archived body omitted, line references may be shifted; sync first",
                CheckoutEvidence::Absent =>
                    "indexed file is absent from checkout; archived body omitted; sync first",
                _ => return,
            };
            if body["available"] == true && body["origin"] == "indexedSnapshot" {
                *body = json!({"available":false,"reason":reason});
            }
        }
        for (path, evidence) in &files {
            if result["file"] == path.as_str() {
                if let Some(body) = result.get_mut("code") {
                    omit(body, *evidence);
                }
            }
            if let Some(nodes) = result["nodes"].as_array_mut() {
                for node in nodes
                    .iter_mut()
                    .filter(|n| n["repo"] == repo && n["filePath"] == path.as_str())
                {
                    if let Some(body) = node.get_mut("code") {
                        omit(body, *evidence);
                    }
                }
            }
        }
        result["sourceFreshness"] = json!({
            "revision":revision,
            "scope":"returnedPrimaryFiles",
            "coordinates":"indexedSnapshot",
            "omittedFiles":paths.len().saturating_sub(MAX_FILES),
            "files":files.iter().map(|(path,evidence)| json!({"path":path,"checkout":evidence})).collect::<Vec<_>>(),
        });
        Ok(())
    }
}
