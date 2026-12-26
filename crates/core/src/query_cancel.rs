//! Cooperative cancellation on the current reader connection only.
use crate::{ReadView, Store};
use anyhow::{ensure, Result};
use serde_json::Value;

impl Store {
    /// Intended for one fresh read-only connection per graph request. The
    /// SQLite VM polls `stop`; bounded Rust-only portions may finish first.
    /// The literal-search engine owns its own progress budget and is not an
    /// MCP tool, so never overwrite that engine's hook with this adapter.
    pub fn query_cancellable(
        &self,
        repo: Option<&str>,
        tool: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<Value> {
        self.cancellable_read_view(tool, stop, |view| view.query(repo, tool, args))
    }

    /// An exact operator-selected published repository, checked in the same read view.
    pub fn query_published_cancellable(
        &self,
        repo: &str,
        tool: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<Value> {
        ensure!(
            !matches!(tool, "list_repos" | "spannercg_list_repos"),
            "alias is repository scoped"
        );
        self.cancellable_read_view(tool, stop, |view| {
            ensure!(
                view.unindexed(repo).is_ok_and(|unindexed| !unindexed),
                "project alias requires a published repository"
            );
            view.query(Some(repo), tool, args)
        })
    }

    /// Local library callback over a graph response and the same pinned read view.
    /// No new query or filesystem authority is accepted by the graph surface.
    pub fn query_observed_cancellable(
        &self,
        repo: &str,
        tool: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
        observe: impl FnOnce(&ReadView<'_>, &mut Value) -> Result<()>,
    ) -> Result<Value> {
        ensure!(matches!(tool, "node" | "explore"), "invalid observed tool");
        self.cancellable_read_view(tool, stop, |view| {
            let mut response = view.query(Some(repo), tool, args)?;
            observe(view, &mut response)?;
            if tool == "explore" {
                crate::explore_budget::account(&mut response)?;
                let budget = crate::explore_budget::Budget::for_repo(&view.transaction, repo)?;
                ensure!(
                    crate::explore_budget::fits(&response, budget.total),
                    "source freshness diagnostic exceeds explore output budget; narrow query"
                );
            }
            Ok(response)
        })
    }

    /// Explicit local verified source projection. The caller owns the fixed checkout
    /// handle; graph binding, selected response, digests and budgets share one WAL view.
    pub fn query_verified_navigation_cancellable(
        &self,
        repo: &str,
        binding: &str,
        tool: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
        read: impl FnMut(&str, &str) -> Result<crate::task_context::CheckoutSample>,
    ) -> Result<Value> {
        ensure!(matches!(tool, "node" | "explore"), "invalid verified navigation tool");
        ensure!(args.get("projectPath").is_none()
            && args.get("repo").is_none_or(|r| r == repo), "repository is selected by the operator");
        self.cancellable_read_view(tool, stop, |view| {
            view.checkout_repo(Some(repo), binding)?;
            let mut dynamic = crate::query::DynamicInputs::default();
            let mut response = view.query_with_dynamic_inputs(
                Some(repo),
                tool,
                args,
                (tool == "explore").then_some(&mut dynamic),
            )?;
            view.project_verified_navigation(
                repo,
                tool,
                args,
                &mut response,
                (tool == "explore").then_some(&dynamic),
                read,
            )?;
            Ok(response)
        })
    }

    /// Authorize an operator-selected local checkout and read its graph in a single WAL snapshot.
    pub fn query_checkout_cancellable(
        &self,
        repo: &str,
        binding: &str,
        tool: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<Value> {
        ensure!(
            !matches!(tool, "list_repos" | "spannercg_list_repos"),
            "checkout binding is repository scoped"
        );
        self.cancellable_read_view(tool, stop, |view| {
            view.checkout_repo(Some(repo), binding)?;
            view.query(Some(repo), tool, args)
        })
    }

    /// Text-query task context pinned to an exact published revision of the
    /// configured repository, with the same cancellation guard as other reads.
    pub fn task_context_cancellable(
        &self,
        repo: &str,
        expected: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<Value> {
        ensure!(
            args.get("repo").is_none(),
            "repository is selected by the operator"
        );
        self.cancellable_read_view("task_context", stop, |view| {
            require_revision(view, repo, expected)?;
            view.query(Some(repo), "task_context", args)
        })
    }

    /// Explicit local checkout context: revision, physical binding and the existing
    /// checkout-only projection are authorized in one cancellable WAL read view.
    /// The caller owns the fixed checkout and bounded sampler.
    pub fn task_context_checkout_cancellable(
        &self,
        repo: &str,
        expected: &str,
        binding: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
        read: impl FnMut(&str, &str) -> Result<crate::task_context::CheckoutSample>,
    ) -> Result<Value> {
        ensure!(
            args.get("repo").is_none(),
            "repository is selected by the operator"
        );
        self.cancellable_read_view("task_context", stop, |view| {
            require_revision(view, repo, expected)?;
            view.checkout_repo(Some(repo), binding)?;
            view.task_context_from_checkout(repo, args, read)
        })
    }

    /// Read the configured local published graph at an exact revision with the existing
    /// cancellation guard. The bounded Rust graph walk may finish before noticing cancellation.
    pub fn navigate_local_cancellable(
        &self,
        repo: &str,
        expected: &str,
        operation: &str,
        args: &Value,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<Value> {
        self.cancellable_read_view("navigate_index", stop, |view| {
            require_revision(view, repo, expected)?;
            view.navigate_local(repo, operation, args)
        })
    }

    fn cancellable_read_view<T>(
        &self,
        tool: &str,
        stop: impl Fn() -> bool + Send + 'static,
        read: impl FnOnce(&ReadView<'_>) -> Result<T>,
    ) -> Result<T> {
        ensure!(!stop(), "request cancelled");
        ensure!(
            !matches!(tool, "text_search" | "spannercg_text_search"),
            "literal search has a separate query budget"
        );
        struct Reset<'a>(&'a rusqlite::Connection);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.progress_handler(0, None::<fn() -> bool>);
            }
        }
        self.db.progress_handler(512, Some(stop));
        let _reset = Reset(&self.db);
        read(&self.read_view()?)
    }
}

fn require_revision(view: &ReadView<'_>, repo: &str, expected: &str) -> Result<()> {
    let revision = view.snapshot_revision(repo)?;
    ensure!(!view.unindexed(repo)?, "repository is not published");
    ensure!(
        revision == expected,
        "expected revision does not match the current published view"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GraphFile, Snapshot};
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[test]
    fn local_task_context_cancellation_and_exact_revision_reuse_existing_query() -> Result<()> {
        let mut store = Store::memory()?;
        store.replace(&Snapshot {
            repo: "r".into(),
            revision: "one".into(),
            files: vec![],
        })?;
        let args = json!({"query":""});
        assert!(store
            .task_context_cancellable("r", "one", &args, || true)
            .unwrap_err()
            .to_string()
            .contains("cancelled"));
        assert!(store
            .task_context_cancellable("r", "stale", &args, || false)
            .unwrap_err()
            .to_string()
            .contains("expected revision"));
        assert!(store
            .task_context_cancellable("r", "one", &json!({"query":"","repo":"other"}), || false)
            .unwrap_err()
            .to_string()
            .contains("repository is selected"));
        assert_eq!(
            store.task_context_cancellable("r", "one", &args, || false)?,
            store.query(Some("r"), "task_context", &args)?
        );
        Ok(())
    }

    #[test]
    fn checkout_task_context_refuses_before_projection_without_revision_binding_or_cancellation() -> Result<()> {
        let mut store = Store::memory()?;
        store.replace(&Snapshot {
            repo: "r".into(),
            revision: "one".into(),
            files: vec![],
        })?;
        let args = json!({"query":"context"});
        let read = |_: &str, _: &str| -> Result<crate::task_context::CheckoutSample> {
            panic!("unauthorized checkout sample")
        };
        assert!(store.task_context_checkout_cancellable("r", "one", "wrong", &args, || true, read)
            .unwrap_err().to_string().contains("cancelled"));
        assert!(store.task_context_checkout_cancellable("r", "stale", "wrong", &args, || false, read)
            .unwrap_err().to_string().contains("expected revision"));
        assert!(store.task_context_checkout_cancellable("r", "one", "wrong", &args, || false, read)
            .unwrap_err().to_string().contains("checkout is not uniquely bound"));
        assert_eq!(store.task_context_cancellable("r", "one", &args, || false)?,
            store.query(Some("r"), "task_context", &args)?);
        Ok(())
    }

    #[test]
    fn local_navigation_cancellation_resets_hook_and_checks_held_revision() {
        let mut store = Store::memory().unwrap();
        store
            .replace(&Snapshot {
                repo: "sample".into(),
                revision: "one".into(),
                files: (0..1100)
                    .map(|i| GraphFile {
                        path: format!("p/f{i}.rs"),
                        language: "rust".into(),
                        content_hash: format!("{i}"),
                        ..Default::default()
                    })
                    .collect(),
            })
            .unwrap();
        let args = json!({"id":"missing"});
        assert!(store
            .navigate_local_cancellable("sample", "stale", "bfs", &args, || false)
            .unwrap_err()
            .to_string()
            .contains("expected revision"));
        assert!(store
            .navigate_local_cancellable("sample", "one", "bfs", &args, || true)
            .unwrap_err()
            .to_string()
            .contains("cancelled"));
        let ticks = AtomicUsize::new(0);
        let error = store
            .navigate_local_cancellable("sample", "one", "bfs", &args, move || {
                ticks.fetch_add(1, Ordering::Relaxed) >= 1
            })
            .unwrap_err();
        assert!(format!("{error:#}").contains("interrupt"), "{error:#}");
        let reply = store
            .navigate_local_cancellable("sample", "one", "bfs", &args, || false)
            .unwrap();
        assert_eq!(reply["repo"], "sample");
        assert_eq!(reply["revision"], "one");
        assert_eq!(reply["result"]["nodes"], json!([]));
        assert_eq!(reply["result"]["edges"], json!([]));
    }

    #[test]
    fn checkout_scoped_queries_do_not_inherit_bindings_or_cancel_later_reads() {
        let mut store = Store::memory().unwrap();
        let mut snapshot = Snapshot {
            repo: "first".into(),
            revision: "one".into(),
            files: vec![],
        };
        store.replace(&snapshot).unwrap();
        store
            .set_provenance("first", "one", &json!({"_localCliRoot":"root-A"}))
            .unwrap();
        let ask = |store: &Store, tool: &str, stop: bool| {
            store.query_checkout_cancellable("first", "root-A", tool, &json!({}), move || stop)
        };
        assert!(ask(&store, "status", true)
            .unwrap_err()
            .to_string()
            .contains("cancelled"));
        assert!(ask(&store, "list_repos", false).is_err());
        assert_eq!(ask(&store, "status", false).unwrap()["revision"], "one");
        snapshot.revision = "two".into();
        store.replace(&snapshot).unwrap();
        assert!(ask(&store, "status", false).is_err());
        store
            .set_provenance("first", "two", &json!({"_localCliRoot":"root-B"}))
            .unwrap();
        assert!(ask(&store, "status", false).is_err());
        assert_eq!(
            store
                .query_checkout_cancellable("first", "root-B", "status", &json!({}), || false)
                .unwrap()["revision"],
            "two"
        );
    }
    #[test]
    fn cancel_interrupts_reads_and_clears_the_vm_hook() {
        let mut s = Store::memory().unwrap();
        s.replace(&Snapshot {
            repo: "sample".into(),
            revision: "one".into(),
            files: (0..1100)
                .map(|i| GraphFile {
                    path: format!("p/f{i}.rs"),
                    language: "rust".into(),
                    content_hash: format!("{i}"),
                    ..Default::default()
                })
                .collect(),
        })
        .unwrap();
        assert!(s
            .query_cancellable(Some("sample"), "files", &json!({}), || true)
            .is_err());
        assert!(s
            .query_cancellable(Some("sample"), "text_search", &json!({}), || false)
            .is_err());
        assert!(s
            .query_cancellable(
                Some("sample"),
                "spannercg_text_search",
                &json!({"query":"abc"}),
                || false
            )
            .unwrap_err()
            .to_string()
            .contains("separate query budget"));
        let ticks = AtomicUsize::new(0);
        let e = s
            .query_cancellable(Some("sample"), "files", &json!({}), move || {
                ticks.fetch_add(1, Ordering::Relaxed) >= 1
            })
            .unwrap_err();
        assert!(format!("{e:#}").contains("interrupt"), "{e:#}");
        assert!(s.query(Some("sample"), "files", &json!({})).is_ok());
    }
}
