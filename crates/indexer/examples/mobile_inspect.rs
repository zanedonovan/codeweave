//! Explicit in-memory source syntax, not native app execution. Local QA/Rust SDK adapter.
use anyhow::{bail, ensure, Result};
use serde::Deserialize;
use std::io::{self, Read};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    operation: String,
    path: String,
    source: String,
}
fn main() -> Result<()> {
    let mut bytes = Vec::new();
    io::stdin().lock().take(2_097_153).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 2_097_152, "request size limit");
    let r: Request = serde_json::from_slice(&bytes)?;
    let v = match r.operation.as_str() {
        "react-native" => serde_json::to_value(
            cg_indexer::route_candidates::react_native_source_signal(&r.path, &r.source)?,
        )?,
        "fabric" | "expo" => serde_json::to_value(cg_indexer::route_candidates::inspect(
            &r.operation,
            &r.path,
            &r.source,
        )?)?,
        _ => bail!("unknown operation"),
    };
    serde_json::to_writer(io::stdout().lock(), &v)?;
    Ok(())
}
