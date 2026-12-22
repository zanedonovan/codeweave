//! Test-only transport for a single production read-only SDK handle. No client-supplied SQL.
use anyhow::{bail, Context, Result};
use cg_core::{ArchivePathState, ReadOnlyArchive, Store};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().context("missing mode")?;
    let file = args.next().context("missing archive")?;
    if mode == "initialize" {
        drop(Store::open(&file)?);
    } else if mode != "read" {
        bail!("unknown mode")
    }
    let mut held = ReadOnlyArchive::open(file)?;
    println!("true");
    io::stdout().flush()?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line == "close" {
            break;
        }
        let result = match line.as_str() {
            "replaced" => json!(held.path_state()? == ArchivePathState::Replaced),
            "reopen" => json!(held.reopen_if_replaced()?),
            _ => {
                let q: Value = serde_json::from_str(&line)?;
                ensure_query_fields(&q)?;
                held.store().query(Some("suite"), "search", &q)?["nodes"].clone()
            }
        };
        println!("{result}");
        io::stdout().flush()?;
    }
    Ok(())
}
fn ensure_query_fields(q: &Value) -> Result<()> {
    anyhow::ensure!(
        q.as_object().is_some_and(|o| o.len() == 1)
            && q["query"].as_str().is_some_and(|v| v.len() <= 256),
        "invalid fixture query"
    );
    Ok(())
}
