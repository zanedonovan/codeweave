//! CLI-only status includes the explicitly selected archive path; never use in MCP.
use anyhow::{ensure, Result};
use cg_core::Store;
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::Path;

pub(super) fn inspect(path: &Path, repo: Option<&str>) -> Result<Value> {
    let path = std::path::absolute(path)?;
    let fields = |initialized: bool| json!({"initialized":initialized,"indexPath":path,"version":env!("CARGO_PKG_VERSION"),"lastIndexed":null});
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(fields(false)),
        Err(e) => return Err(e.into()),
        Ok(m) => ensure!(m.is_file(), "not a regular archive file"),
    }
    #[cfg(unix)]
    let held = cg_core::ReadOnlyArchive::open(&path)?;
    #[cfg(unix)]
    let store = held.store();
    #[cfg(not(unix))]
    let store = &Store::open_read_only(&path)?;
    let mut result = fields(true);
    if let Some((details, iso)) = status(store, repo)? {
        result
            .as_object_mut()
            .unwrap()
            .extend(details.as_object().unwrap().clone());
        result["lastIndexed"] = json!(iso);
    }
    #[cfg(unix)]
    held.verify_current()?;
    Ok(result)
}
fn status(store: &Store, repo: Option<&str>) -> Result<Option<(Value, Option<String>)>> {
    let view = store.read_view()?;
    if repo.is_none() && store.repos()?.is_empty() {
        return Ok(None);
    }
    let details = view.query(repo, "status", &json!({}))?;
    let iso = view.published_at_iso_optional(
        details["repo"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing repository"))?,
    )?;
    Ok(Some((details, iso)))
}

/// Called after successful publication and managed-archive completion, while
/// the original writer/lease is held. Never reopens a database by pathname.
pub(super) fn index_summary(store: &Store, id: &str, report: &Value) -> Result<String> {
    store.verify_writer_identity()?;
    let line = {
        let view = store.read_view()?;
        let details = view.query(Some(id), "status", &json!({}))?;
        let line = render_index_summary(id, report, &details)?;
        ensure!(
            Some(view.snapshot_revision(id)?.as_str()) == report["revision"].as_str(),
            "published revision differs from index report"
        );
        line
    };
    store.verify_writer_identity()?;
    Ok(line)
}

fn render_index_summary(id: &str, report: &Value, details: &Value) -> Result<String> {
    use anyhow::Context;
    let revision = report["revision"]
        .as_str()
        .filter(|r| !r.is_empty())
        .context("missing indexed revision")?;
    ensure!(
        report["repo"].as_str() == Some(id)
            && details["repo"].as_str() == Some(id)
            && details["revision"].as_str() == Some(revision)
            && details["repositoryState"] == "published",
        "summary requires the selected published revision"
    );
    let action = match report["published"].as_bool() {
        Some(true) => "updated",
        Some(false) => "unchanged",
        None => anyhow::bail!("missing publication result"),
    };
    let state = match details["index"]["state"].as_str() {
        Some("complete") => "complete",
        Some("partial") => "partial",
        Some("publishedUnqualified") => "unqualified",
        _ => anyhow::bail!("missing or invalid published scan state"),
    };
    let symbols = details["counts"]["nodes"]
        .as_u64()
        .context("missing published symbol count")?;
    let relationships = details["counts"]["explicitEdges"]
        .as_u64()
        .context("missing published relationship count")?;
    Ok(format!(
        "Index {action} ({state}): {symbols} symbols, {relationships} relationships\n"
    ))
}

#[cfg(test)]
mod index_summary_tests {
    use super::*;

    #[test]
    fn summary_uses_persisted_counts_not_report_accumulators() {
        let mut report = json!({"repo":"scope","revision":"r","published":true,
            "nodes":999,"structuralEdges":777,"heuristicEdges":333});
        let mut status = json!({"repo":"scope","revision":"r","repositoryState":"published",
            "index":{"state":"complete"},"counts":{"nodes":6,"explicitEdges":8,"referenceSites":3}});
        assert_eq!(
            render_index_summary("scope", &report, &status).unwrap(),
            "Index updated (complete): 6 symbols, 8 relationships\n"
        );
        report["published"] = json!(false);
        status["index"]["state"] = json!("partial");
        assert_eq!(
            render_index_summary("scope", &report, &status).unwrap(),
            "Index unchanged (partial): 6 symbols, 8 relationships\n"
        );
        status["index"]["state"] = json!("publishedUnqualified");
        assert_eq!(
            render_index_summary("scope", &report, &status).unwrap(),
            "Index unchanged (unqualified): 6 symbols, 8 relationships\n"
        );
        status["counts"] = json!({"nodes":0,"explicitEdges":0});
        assert_eq!(
            render_index_summary("scope", &report, &status).unwrap(),
            "Index unchanged (unqualified): 0 symbols, 0 relationships\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn summary_refuses_replaced_archive_while_original_writer_is_held() {
        let d = tempfile::tempdir().unwrap();
        let base = d.path().canonicalize().unwrap();
        let parent = base.join("checkout-parent");
        let physical_root = parent.join("repo");
        std::fs::create_dir_all(&physical_root).unwrap();
        std::fs::write(physical_root.join("source.ts"), "export function hi() { return 1; }\n").unwrap();
        let alias = base.join("checkout-alias");
        std::os::unix::fs::symlink(&parent, &alias).unwrap();
        // Exercise the same canonicalization as the public index command,
        // including a symlinked ancestor even on a Linux temporary directory.
        let requested_root = alias.join("repo");
        assert_ne!(requested_root, physical_root);
        let root = crate::safe_root(&requested_root).unwrap();
        assert_eq!(root, physical_root);
        let db = base.join("graph.sqlite");
        let held = base.join("held.sqlite");
        let mut store = Store::open(&db).unwrap();
        let report = crate::lifecycle::index_report(
            &mut store, &root, "scope", &cg_indexer::IndexOptions::default(),
        ).unwrap();
        assert!(index_summary(&store, "scope", &report).is_ok());
        store.supervise_writer().unwrap();
        std::fs::rename(&db, &held).unwrap();
        let marker = b"unrelated replacement";
        std::fs::write(&db, marker).unwrap();
        let failure = index_summary(&store, "scope", &report).unwrap_err();
        assert!(failure.to_string().contains("archive identity changed"));
        assert_eq!(std::fs::read(&db).unwrap(), marker);
        std::fs::remove_file(&db).unwrap();
        std::fs::rename(&held, &db).unwrap();
    }

    #[test]
    fn summary_refuses_mismatched_or_incomplete_published_evidence() {
        let report = json!({"repo":"scope","revision":"r","published":true});
        let status = json!({"repo":"scope","revision":"r","repositoryState":"published",
            "index":{"state":"complete"},"counts":{"nodes":6,"explicitEdges":8}});
        for (field, wrong) in [
            ("repo", json!("other")), ("revision", json!("other")),
            ("repositoryState", json!("unindexed")),
            ("index", json!({"state":"unknown"})),
            ("counts", json!({"nodes":6})),
            ("counts", json!({"nodes":-1,"explicitEdges":8})),
        ] {
            let mut bad = status.clone();
            bad[field] = wrong;
            assert!(render_index_summary("scope", &report, &bad).is_err(), "{field}");
        }
        let mut bad_report = report.clone();
        bad_report["published"] = Value::Null;
        assert!(render_index_summary("scope", &bad_report, &status).is_err());
        assert!(render_index_summary("other", &report, &status).is_err());
    }
}
