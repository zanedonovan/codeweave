//! Verification-only streaming entry point for the public read-only SDK call.
//! JSON-lines to stdout; neither worktree nor network is accessed.
use anyhow::{Context, Result};
use cg_core::Store;
use cg_indexer::observe_c_dispatch;
use serde_json::{json, Value};
use std::io::{self, Write};
fn frame(out: &mut impl Write, body: Value) -> Result<()> {
    serde_json::to_writer(&mut *out, &body)?;
    writeln!(out)?;
    out.flush()?;
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().context("supply database and repo")?;
    let repo = args
        .next()
        .and_then(|s| s.into_string().ok())
        .context("supply repo")?;
    anyhow::ensure!(args.next().is_none(), "unexpected arguments");
    let store = Store::open_read_only(path)?;
    let mut out = io::stdout().lock();
    let observed = observe_c_dispatch(&store, &repo, |p| {
        frame(
            &mut out,
            json!({"kind":"progress","scanned":p.scanned,"total":p.total}),
        )
    })?;
    frame(&mut out, json!({"kind":"result","edges":observed.edges}))
}
