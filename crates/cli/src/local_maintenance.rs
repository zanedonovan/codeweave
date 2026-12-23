//! Explicit local publication mode; no global SQLite setting or service knob.
use anyhow::Result;
use cg_core::Store;
use serde_json::{json, Value};

pub(super) fn publish(
    store: &mut Store,
    defer: bool,
    operation: impl FnOnce(&mut Store) -> Result<Value>,
) -> Result<Value> {
    if !defer {
        return operation(store);
    }
    let threshold =
        store.wal_soft_bytes(std::env::var("SPANNERCG_WAL_VALVE_MB").ok().as_deref())?;
    let mut report = store.with_wal_deferred(operation)?;
    // A postcommit checkpoint can fail independently of an already committed
    // publication. Preserve its successful report and do not echo private paths.
    report["walMaintenance"] = match store.maintain_wal(threshold) {
        Ok(x) => json!({"thresholdBytes":threshold,"result":x}),
        Err(_) => json!({"thresholdBytes":threshold,"checkpointUnavailable":true}),
    };
    Ok(report)
}
