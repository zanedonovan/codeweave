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
