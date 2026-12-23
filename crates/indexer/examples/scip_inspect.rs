//! Local read-only fixture adapter. No archive writes or network clients.
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, Read};
use std::path::PathBuf;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    operation: String,
    #[serde(default)]
    descriptor: String,
    #[serde(default)]
    paths: Vec<PathBuf>,
    archive: Option<PathBuf>,
    repo: Option<String>,
}
fn main() -> Result<()> {
    let mut bytes = Vec::new();
    io::stdin().lock().take(262145).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 262144, "request limit");
    let r: Request = serde_json::from_slice(&bytes)?;
    let v = match r.operation.as_str() {
        "descriptor" => cg_indexer::parse_scip_descriptor(&r.descriptor).unwrap_or(Value::Null),
        "inputs" => json!(cg_indexer::discover_scip_inputs(&r.paths)?),
        "header" => json!(cg_indexer::scip_header(&r.descriptor)),
        "group-digest" => json!(cg_indexer::scip_grouping_digest(&r.descriptor)?),
        "documents" => cg_indexer::inspect_scip_documents(&r.paths)?,
        "graph" => {
            let db = cg_core::Store::open_read_only(&r.archive.context("missing archive")?)?;
            let view = db.read_view()?;
            let g = view.local_graph(&r.repo.context("missing repo")?)?;
            ensure!(
                g.nodes().len() <= 2048 && g.edges().len() <= 8192,
                "witness archive exceeds limits"
            );
            json!({"nodes":g.nodes().values().collect::<Vec<_>>(),"edges":g.edges(),"revision":g.revision})
        }
        _ => bail!("unknown operation"),
    };
    serde_json::to_writer(io::stdout().lock(), &v)?;
    Ok(())
}
