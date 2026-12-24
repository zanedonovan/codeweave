//! Explicit local owner authority for same-source-revision reconstruction.
use anyhow::{ensure, Result};
use serde_json::Value;
use std::path::Path;

pub(crate) fn run(db: &Path, repo: &str, checkout: &Path, revision: &str) -> Result<Value> {
    #[cfg(unix)]
    {
        // Do not echo arbitrary malformed archive/source diagnostics or private
        // paths across this command's output boundary. Core errors retain their
        // type for direct native tests; no success is reported on uncertainty.
        local(db, repo, checkout, revision).map_err(|_| {
            anyhow::anyhow!("derived repair refused or failed; no repair success reported")
        })
    }
    #[cfg(not(unix))]
    {
        let _ = (db, repo, checkout, revision);
        anyhow::bail!("identity-bound derived repair requires Unix")
    }
}

#[cfg(unix)]
fn local(db: &Path, repo: &str, checkout: &Path, revision: &str) -> Result<Value> {
    use crate::{archive_access::check_lease, lifecycle, safe_root, watch_scope::HeldRoot};
    use cg_core::{ReadOnlyArchive, Store};
    use std::os::unix::fs::MetadataExt;
    ensure!(
        db.is_absolute() && db.canonicalize()? == db,
        "repair requires canonical existing archive path"
    );
    let root = safe_root(checkout)?;
    ensure!(
        checkout.is_absolute() && checkout == root,
        "repair requires canonical checkout path"
    );
    let held = HeldRoot::open(&root, false)?;
    let fd = held.duplicate()?;
    let md = fd.metadata()?;
    let identity = (md.dev(), md.ino());
    held.verify(&root, identity)?;
    let initial = ReadOnlyArchive::open(db)?;
    initial.verify_current()?;
    cg_indexer::authorize_derived_repair(initial.store(), &root, &fd, repo, revision)?;
    initial.verify_current()?;
    let lease = lifecycle::writer_lease(db)?;
    let lock = lifecycle::lock_name(db)?;
    let verify = || -> Result<()> {
        held.verify(&root, identity)?;
        check_lease(&lock, &lease)?;
        initial.verify_current()?;
        Ok(())
    };
    verify()?;
    let mut store = Store::open_existing_writer(db)?;
    ensure!(
        initial.same_archive(&store.pinned_reader()?),
        "archive replaced while acquiring repair writer"
    );
    store.verify_writer_identity()?;
    verify()?;
    let report = cg_indexer::reconstruct_derived(&mut store, &root, fd, repo, revision, verify)?;
    // The operation has committed. This plain bounded result reports actual
    // reconstruction, not current live checkout or physical erasure.
    let mut result = serde_json::to_value(report)?;
    result["repaired"] = Value::Bool(true);
    Ok(result)
}
