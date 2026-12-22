//! Test adapter for trusted original local db-perf input. Not a generic SQL or write endpoint.
use anyhow::{bail, ensure, Context, Result};
use cg_core::{GraphFile, Snapshot, Store};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let [mode, p] = a.as_slice() else {
        bail!("mode and new archive required")
    };
    ensure!(mode == "initialize", "unexpected mode");
    let mut store = Store::open(p)?;
    println!("{}", store.connection_info()?);
    io::stdout().flush()?;
    let mut edition = 0;
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line == "close" {
            break;
        }
        ensure!(line.len() < 1024 * 1024, "oversized fixture");
        let v: Value = serde_json::from_str(&line)?;
        let op = v[0].as_str().context("missing op")?;
        let result=match op{
            "nodes"|"edges"=>{
                let existing=store.snapshot("fixture")?;
                let expected=existing.as_ref().map(|s|s.revision.clone());
                let mut s=existing.unwrap_or_else(||Snapshot{repo:"fixture".into(),revision:String::new(),files:vec![GraphFile{path:"a.ts".into(),language:"typescript".into(),..Default::default()}]});
                // Upstream exposes additive writes. A trusted local caller translates them to
                // the Rust atomic replacement API; never deduplicate/normalize the inputs here.
                if op=="nodes"{s.files[0].nodes.append(&mut serde_json::from_value(v[1].clone())?);}
                else{s.files[0].edges.append(&mut serde_json::from_value(v[1].clone())?);}
                edition+=1;s.revision=edition.to_string();store.replace_if_revision(&s,expected.as_deref())?;Value::Null
            }
            "count"=>json!({"c":store.verification_connection().query_row("SELECT count(*) FROM edge",[],|r|r.get::<_,u64>(0))?}),
            "named_index"=>json!(store.verification_connection().query_row("SELECT name FROM sqlite_master WHERE type='index' AND name='idx_edges_identity'",[],|r|r.get::<_,String>(0)).optional()?),
            _=>bail!("unsupported"),
        };
        println!("{result}");
        io::stdout().flush()?;
    }
    Ok(())
}
