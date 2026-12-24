//! Verification-only read transport for an already indexed local archive.
//! No fixture seeding, filesystem source access, user SQL or graph synthesis.
use anyhow::{ensure, Context, Result};
use cg_core::Store;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, Read};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    ids: Vec<String>,
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let db = args.next().context("existing archive path required")?;
    let repo = args.next().context("explicit repo required")?;
    ensure!(args.next().is_none(), "unexpected arguments");
    let mut raw = Vec::new();
    io::stdin().take(2 * 1024 * 1024 + 1).read_to_end(&mut raw)?;
    ensure!(raw.len() <= 2 * 1024 * 1024, "request exceeds bound");
    let req: Request = serde_json::from_slice(&raw)?;
    let store = Store::open_read_only(&db)?;
    let view = store.read_view()?;
    let batch = view.nodes_by_ids(&repo, &req.ids)?;
    // Existing SDK raw metadata lookup and manifest only. LocalGraph's
    // admitted/normalized edges are separately labelled, never raw storage.
    let manifest = view.source_manifest(&repo)?;
    let graph = view.local_graph(&repo)?;
    let mut adjacent = Vec::<Value>::new();
    for id in &req.ids {
        adjacent.push(json!({"id":id,"outgoing":graph.outgoing(id).collect::<Vec<_>>(),"incoming":graph.incoming(id).collect::<Vec<_>>()}));
    }
    println!("{}", json!({"repo":repo,"revision":manifest.revision,"batch":batch,"sourceManifest":manifest.files,"normalizedVisibleAdjacency":adjacent}));
    Ok(())
}
