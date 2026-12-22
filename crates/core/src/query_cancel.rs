//! Cooperative cancellation on the current reader connection only.
use crate::Store;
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
        self.query(repo, tool, args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GraphFile, Snapshot};
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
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
