//! Verification-only transport. Read an already indexed local archive and
//! invoke the typed production SDK; no project source, SQL, seed, or rewriting.
use anyhow::{ensure, Context, Result};
use cg_core::{LocalIndexRequest, Store};
use std::io::{self, Read};
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().context("existing archive path required")?;
    let repo = args.next().context("explicit repository required")?;
    ensure!(args.next().is_none(), "unexpected arguments");
    let mut input = Vec::new();
    io::stdin().take(2 * 1024 * 1024 + 1).read_to_end(&mut input)?;
    ensure!(input.len() <= 2 * 1024 * 1024, "request too large");
    let request: LocalIndexRequest = serde_json::from_slice(&input)?;
    let store = Store::open_read_only(path)?;
    let view = store.read_view()?;
    serde_json::to_writer(io::stdout(), &view.inspect_index(&repo, &request)?)?;
    Ok(())
}
