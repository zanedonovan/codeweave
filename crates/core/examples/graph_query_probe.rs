//! Test transport for production local graph queries. The optional writer only admits a new fixture DB.
use anyhow::{bail, ensure, Context, Result};
use cg_core::{Snapshot, Store};
use serde_json::{json, Value};
use std::io::{self, Read};
use std::path::Path;
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let op = args.next().context("missing operation")?;
    let path = args.next().context("missing DB")?;
    let repo = args.next().context("missing repo")?;
    ensure!(args.next().is_none(), "unexpected arguments");
    let mut raw = Vec::new();
    io::stdin()
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut raw)?;
    ensure!(
        raw.len() <= 2 * 1024 * 1024,
        "fixture request exceeds 2 MiB"
    );
    let input: Value = serde_json::from_slice(&raw)?;
    if op == "seed" {
        ensure!(!Path::new(&path).exists(), "fixture archive exists");
        let s: Snapshot = serde_json::from_value(input)?;
        ensure!(s.repo == repo, "wrong fixture repo");
        ensure!(
            s.files.iter().all(|f| f.source.is_none()),
            "fixture loader does not retain source"
        );
        let mut w = Store::open(&path)?;
        w.replace(&s)?;
        println!("{}", json!({"revision":s.revision}));
        return Ok(());
    }
    let store = Store::open_read_only(&path)?;
    let view = store.read_view()?;
    let graph = view.local_graph(&repo)?;
    let v = match op.as_str() {
        "bfs" | "dfs" | "path" | "hierarchy" | "callGraph" | "usages" => {
            graph.navigate(&op, &input)?
        }
        "context" | "ancestors" | "children" | "dependencies" | "dependents" | "cycles"
        | "unreferenced" | "metrics" => {
            json!({"repo":graph.repo,"revision":graph.revision,"partial":graph.partial(),"result":graph.inspect(&op,&input)?})
        }
        _ => bail!("unsupported probe operation"),
    };
    println!("{}", serde_json::to_string(&v)?);
    Ok(())
}
