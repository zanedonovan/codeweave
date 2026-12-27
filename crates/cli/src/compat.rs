//! Local operator profiles. Checkout reads are never enabled by an MCP request or HTTP.
mod checkout;
pub(crate) mod freshness;
pub(crate) mod observation;
use anyhow::{ensure, Context, Result};
use cg_core::{ReadView, Store};
use checkout::Checkout;
use serde_json::{json, Value};
use std::path::Path;

#[cfg(all(unix, feature = "verification-probes"))]
pub(crate) fn existing_file(root: &Path, relative: &str) -> Result<bool> {
    let dir = Checkout::open(root)?;
    Ok(dir.open_existing(relative).is_ok())
}

/// Pin the same checkout handle used for authorization; do not reopen it by path.
pub(super) fn changes(
    store: &Store,
    repo: Option<&str>,
    root: &Path,
    exclude: &[String],
) -> Result<Value> {
    let checkout = Checkout::open(root)?;
    let view = store.read_view()?;
    let id = view.checkout_repo(repo, &checkout.binding()?)?;
    let manifest = view.source_manifest(&id)?;
    drop(view);
    Ok(serde_json::to_value(cg_indexer::source_changes(
        manifest,
        &checkout.root,
        checkout.duplicate()?,
        exclude,
    )?)?)
}
/// Bind the revision before reading selected live bytes; atomically retain the same checkout identity.
pub(super) fn scoped(
    store: &mut Store,
    repo: Option<&str>,
    root: &Path,
    paths: &[String],
) -> Result<Value> {
    let c = Checkout::open(root)?;
    let binding = c.binding()?;
    let view = store.read_view()?;
    let id = view.checkout_repo(repo, &binding)?;
    let revision = view.snapshot_revision(&id)?;
    drop(view);
    Ok(serde_json::to_value(cg_indexer::sync_paths(
        store,
        c.duplicate()?,
        &c.root,
        &id,
        &revision,
        paths,
    )?)?)
}
/// Independently granted stdio context. This object holds the operator's root,
/// never a caller-provided path, throughout the session.
pub(crate) struct LocalCheckoutContext {
    checkout: Checkout,
}
impl LocalCheckoutContext {
    pub(crate) fn new(root: &Path) -> Result<Self> {
        Ok(Self {
            checkout: Checkout::open(root)?,
        })
    }
    pub(crate) fn validate(&self, store: &Store, repo: &str) -> Result<()> {
        store.read_view()?.checkout_repo(Some(repo), &self.checkout.binding()?)?;
        Ok(())
    }

    #[cfg(unix)]
    pub(crate) fn query(
        &self,
        store: &Store,
        repo: &str,
        revision: &str,
        args: &Value,
        cancel: tokio_util::sync::CancellationToken,
    ) -> Result<Value> {
        sampled_context(&self.checkout, Some(&cancel), |binding, read| {
            let stopped = cancel.clone();
            store.task_context_checkout_cancellable(
                repo, revision, binding, args, move || stopped.is_cancelled(), read,
            )
        })
    }
    #[cfg(not(unix))]
    pub(crate) fn query(
        &self, _: &Store, _: &str, _: &str, _: &Value, _: tokio_util::sync::CancellationToken,
    ) -> Result<Value> {
        anyhow::bail!("verified checkout context is supported on Unix")
    }
}

/// Same source authority and attempt budget as explicit CLI checkout context.
/// The projection must call the supplied closure only for indexed digests.
#[cfg(unix)]
fn sampled_context(
    checkout: &Checkout,
    cancel: Option<&tokio_util::sync::CancellationToken>,
    project: impl FnOnce(
        &str,
        &mut dyn FnMut(&str, &str) -> Result<cg_core::task_context::CheckoutSample>,
    ) -> Result<Value>,
) -> Result<Value> {
    use cg_core::task_context::CheckoutSample;
    use std::collections::BTreeMap;
    let check_cancel = || {
        ensure!(!cancel.is_some_and(|c| c.is_cancelled()), "request cancelled");
        Ok::<(), anyhow::Error>(())
    };
    check_cancel()?;
    let binding = checkout.binding()?;
    ensure!(
        Checkout::open(&checkout.root)?.binding()? == binding,
        "checkout identity changed before context"
    );
    // Count attempted identities, including absent, drifted and oversized files.
    let mut samples = BTreeMap::<(String, String), CheckoutSample>::new();
    let report = project(&binding, &mut |path, digest| {
        check_cancel()?;
        let key = (path.to_owned(), digest.to_owned());
        if let Some(previous) = samples.get(&key) {
            return Ok(previous.clone());
        }
        if samples.len() >= 8 {
            return Ok(CheckoutSample::AttemptLimit);
        }
        let sample = observation::sample_context(checkout, path, digest)?;
        check_cancel()?;
        samples.insert(key, sample.clone());
        Ok(sample)
    })?;
    // Refuse even a source-free or cached response if the root was replaced.
    ensure!(
        Checkout::open(&checkout.root)?.binding()? == binding,
        "checkout identity changed during context"
    );
    check_cancel()?;
    Ok(report)
}

pub(super) struct Local<'a> {
    checkout: Checkout,
    view: ReadView<'a>,
    pub repo: String,
}
impl<'a> Local<'a> {
    pub(super) fn new(store: &'a Store, requested: Option<&str>, root: &Path) -> Result<Self> {
        let checkout = Checkout::open(root)?;
        let view = store.read_view()?;
        let repo = view.checkout_repo(requested, &checkout.binding()?)?;
        Ok(Self {
            checkout,
            view,
            repo,
        })
    }
    #[cfg(unix)]
    pub(super) fn checkout_context(&self, args: &Value) -> Result<Value> {
        sampled_context(&self.checkout, None, |_, read| {
            self.view.task_context_from_checkout(&self.repo, args, read)
        })
    }
    #[cfg(not(unix))]
    pub(super) fn checkout_context(&self, _: &Value) -> Result<Value> {
        anyhow::bail!("verified checkout context is supported on Unix")
    }
    pub(super) fn affected(&self, files: &[String], args: &mut Value) -> Result<Value> {
        args["files"] = json!(files
            .iter()
            .map(|p| self.checkout.relative(p))
            .collect::<Result<Vec<_>>>()?);
        self.view.query(Some(&self.repo), "affected", args)
    }
    pub(super) fn query(
        &self,
        q: &str,
        kind: Option<&str>,
        limit: Option<u32>,
        machine: bool,
    ) -> Result<()> {
        let hits = self
            .view
            .scored_hits(&self.repo, q, kind, limit.unwrap_or(10) as usize)?;
        if self.view.published_scan(&self.repo)?.is_some_and(|s| s.parse_failures != 0) {
            // Keep the original scored-hit array contract, but never silently
            // present a partial index's empty result as evidence of absence.
            eprintln!("Index is partial: malformed source files were omitted. Missing symbols are not evidence of absence.");
        }
        if machine {
            return crate::out(hits, false);
        }
        let rows = hits.as_array().context("expected ranked results")?;
        if rows.is_empty() {
            println!("No results found");
        }
        for row in rows {
            let n = &row["node"];
            println!(
                "{} {}\n  {}:{}",
                s(n, "kind")?,
                s(n, "name")?,
                s(n, "filePath")?,
                n["startLine"]
            );
        }
        Ok(())
    }
    pub(super) fn node(
        &self,
        symbol: Option<&str>,
        file: Option<&str>,
        mut a: Value,
    ) -> Result<String> {
        let (symbol, file) = match (symbol, file) {
            (Some(s), Some(f)) if s == f => (None, Some(f)),
            (Some(s), None) if s.contains('/') || s.contains('\\') => (None, Some(s)),
            other => other,
        };
        ensure!(
            symbol.is_some() || file.is_some(),
            "pass a symbol name or a file"
        );
        let file = file.map(|p| self.checkout.relative(p)).transpose()?;
        if let Some(s) = symbol {
            a["symbol"] = json!(s);
            a["includeCode"] = json!(true);
        }
        if let Some(f) = &file {
            a["file"] = json!(f);
        }
        a.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        let res = self.view.query(Some(&self.repo), "node", &a)?;
        let symbols_only = a["symbolsOnly"] == true;
        if symbol.is_some() {
            let mut nodes: Vec<_> = res["nodes"]
                .as_array()
                .context("expected symbol matches")?
                .iter()
                .collect();
            if let Some(f) = file.as_deref() {
                if f.contains('/') || nodes.iter().any(|n| n["filePath"] == f) {
                    nodes.retain(|n| n["filePath"] == f);
                }
            }
            ensure!(
                !nodes.is_empty(),
                "symbol not found in the selected file or repository"
            );
            let mut out = String::new();
            let unique = nodes.len() == 1 && res["truncated"] != true;
            for n in nodes {
                let path = s(n, "filePath")?;
                let start = line(n, "startLine")?;
                out.push_str(&format!(
                    "{} ({})\nLocation: {path}:{start}\n",
                    s(n, "name")?,
                    s(n, "kind")?
                ));
                if unique && !symbols_only {
                    let end = line(n, "endLine")?;
                    out += &self.code(
                        path,
                        &n["code"],
                        start,
                        end.saturating_sub(start).saturating_add(1),
                        false,
                    )?;
                }
                if unique {
                    for (k, label) in [("callers", "Called by"), ("callees", "Calls / references")]
                    {
                        for related in n[k]["nodes"].as_array().into_iter().flatten() {
                            out.push_str(&format!(
                                "{label}: {} ({}:{})\n",
                                s(related, "name")?,
                                s(related, "filePath")?,
                                line(related, "startLine")?
                            ));
                        }
                    }
                }
            }
            if !unique {
                out.push_str("Ambiguous: specify an indexed file; no body displayed.\n");
            }
            return Ok(out);
        }
        let path = res["file"]
            .as_str()
            .context("file not found or ambiguous; use its indexed relative path")?;
        ensure!(
            file.as_ref().is_some_and(|s| !s.contains('/') || s == path),
            "the exact file was not indexed"
        );
        let mut out = format!("File: {path}\n");
        if !symbols_only {
            out += &self.code(
                path,
                &res["code"],
                a["offset"].as_u64().unwrap_or(1).max(1),
                a["limit"].as_u64().unwrap_or(2000).min(2000),
                true,
            )?;
        }
        let withheld = res["code"]["withheld"] == true;
        if symbols_only || withheld {
            for n in res["nodes"].as_array().into_iter().flatten() {
                let name = s(n, if withheld { "qualifiedName" } else { "name" })?;
                out += &format!("{name} {path}:{}\n", line(n, "startLine")?);
            }
        }
        for f in res["localDependentFiles"].as_array().into_iter().flatten() {
            out += &format!("Dependent: {}\n", f.as_str().context("invalid dependent")?);
        }
        Ok(out)
    }
    fn code(
        &self,
        path: &str,
        stored: &Value,
        offset: u64,
        limit: u64,
        file_window: bool,
    ) -> Result<String> {
        if stored["withheld"] == true || !cg_core::display_source_allowed(path, "") {
            return Ok(
                "Source: configuration values withheld; only indexed keys are displayed.\n".into(),
            );
        }
        if let Some(text) = stored["text"].as_str() {
            return Ok(render_window("indexed snapshot", stored, text, file_window));
        }
        let expected = self.view.file_digest(&self.repo, path)?;
        let text = self.checkout.read_verified(path, &expected)?;
        let body = cg_core::numbered_source(&text, offset, limit);
        Ok(render_window(
            "verified checkout",
            &body,
            body["text"].as_str().context("invalid source slice")?,
            file_window,
        ))
    }
}
fn render_window(origin: &str, body: &Value, text: &str, file_window: bool) -> String {
    let mut out = format!("Source: {origin}\n{text}");
    if !file_window {
        return out;
    }
    if let Some(total) = body["totalLines"].as_u64() {
        if body["pastEnd"] == true {
            out += &format!(
                "Offset {} is past the end ({total} lines).\n",
                body["startLine"]
            );
        } else if body["complete"] == false {
            if let Some(end) = body["endLine"].as_u64() {
                out += &format!("Lines {}–{end} of {total}.\n", body["startLine"]);
            } else {
                out += &format!("No lines displayed (file has {total} lines).\n");
            }
            if body["byteTruncated"] == true {
                out += "Source clipped at the byte limit.\n";
            }
        }
    }
    out
}
fn s<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str().context("invalid symbol field")
}
fn line(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().context("invalid source line")
}
