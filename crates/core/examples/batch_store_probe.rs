//! Test-only held SQLite handle. No caller-supplied SQL or stored source output.
use anyhow::{bail, ensure, Context, Result};
use cg_core::{CheckpointMode, GraphFile, Snapshot, Store};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn apply(db: &mut Store, seq: &mut u64, v: &Value) -> Result<Value> {
    let op = v[0].as_str().context("op")?;
    match op {
        "batch" => Ok(json!(db.read_view()?.nodes_by_ids(
            "suite",
            &serde_json::from_value::<Vec<String>>(v[1].clone())?
        )?)),
        "node" => {
            let id = v[1].as_str().context("id")?;
            let mut nodes = db.read_view()?.nodes_by_ids("suite", &[id.to_owned()])?;
            Ok(json!(nodes.remove(id)))
        }
        "outgoing" => {
            let g = db.read_view()?.local_graph("suite")?;
            Ok(json!(g
                .outgoing(v[1].as_str().context("id")?)
                .collect::<Vec<_>>()))
        }
        "journal" => Ok(db.connection_info()?["journalMode"].clone()),
        "maintenance" => {
            db.checkpoint_wal(CheckpointMode::Passive)?;
            Ok(Value::Null)
        }
        "nodes" | "edges" => {
            // Translate additive library calls to whole-snapshot native publication.
            let mut s = db.snapshot("suite")?.context("no fixture")?;
            let previous = s.revision.clone();
            if op == "nodes" {
                let input: Vec<cg_core::Node> = serde_json::from_value(v[1].clone())?;
                let incoming: std::collections::BTreeSet<_> =
                    input.iter().map(|n| n.id.as_str()).collect();
                s.files[0]
                    .nodes
                    .retain(|n| !incoming.contains(n.id.as_str()));
                s.files[0].nodes.extend(input);
            } else {
                s.files[0]
                    .edges
                    .extend(serde_json::from_value::<Vec<cg_core::Edge>>(v[1].clone())?);
            }
            *seq += 1;
            s.revision = seq.to_string();
            db.replace_if_revision(&s, Some(&previous))?;
            Ok(Value::Null)
        }
        "raw_rename" | "raw_delete" => {
            // Keep the denormalized snapshot facts consistent with a test's explicit external row edit.
            let id = v[1].as_str().context("id")?;
            let mut s = db.snapshot("suite")?.context("fixture")?;
            let f = &mut s.files[0];
            let tx = db.verification_connection().unchecked_transaction()?;
            if op == "raw_delete" {
                f.nodes.retain(|n| n.id != id);
                ensure!(
                    tx.execute("DELETE FROM node WHERE repo='suite' AND id=?", [id])? == 1,
                    "missing fixture row"
                );
            } else {
                let name = v[2].as_str().context("name")?;
                let n = f
                    .nodes
                    .iter_mut()
                    .find(|n| n.id == id)
                    .context("missing row")?;
                n.name = name.to_owned();
                ensure!(tx.execute("UPDATE node SET name=?1,data=json_set(data,'$.name',?1) WHERE repo='suite' AND id=?2",[name,id])?==1,"missing fixture row");
            }
            tx.execute(
                "UPDATE file SET data=? WHERE repo='suite' AND path='a.ts'",
                [serde_json::to_string(f)?],
            )?;
            tx.commit()?;
            Ok(Value::Null)
        }
        _ => bail!("unsupported probe operation"),
    }
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [mode, p] = args.as_slice() else {
        bail!("mode and new file required")
    };
    ensure!(mode == "initialize", "expected initialize");
    let mut store = Store::open(p)?;
    store.replace_if_revision(
        &Snapshot {
            repo: "suite".into(),
            revision: "0".into(),
            files: vec![GraphFile {
                path: "a.ts".into(),
                language: "typescript".into(),
                ..Default::default()
            }],
        },
        None,
    )?;
    println!("{}", store.connection_info()?);
    io::stdout().flush()?;
    let mut store = Some(store);
    let mut seq = 0;
    let mut packet = String::new();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line == "close" {
            break;
        }
        ensure!(line.len() <= 4096, "oversize frame");
        let v: Value = serde_json::from_str(&line)?;
        let result = match v[0].as_str() {
            Some("chunk") => {
                let chunk = v[1].as_str().context("chunk")?;
                ensure!(
                    packet.len() + chunk.len() <= 2 * 1024 * 1024,
                    "oversize packet"
                );
                packet.push_str(chunk);
                Ok(Value::Null)
            }
            Some("drop") => {
                store.take();
                Ok(Value::Null)
            }
            Some("run") => {
                let op: Value = serde_json::from_str(&std::mem::take(&mut packet))?;
                store
                    .as_mut()
                    .context("native archive is closed")
                    .and_then(|db| apply(db, &mut seq, &op))
            }
            _ => bail!("unknown transport frame"),
        };
        println!(
            "{}",
            match result {
                Ok(value) => json!({"ok":true,"value":value}),
                Err(e) => json!({"ok":false,"error":e.to_string()}),
            }
        );
        io::stdout().flush()?;
    }
    Ok(())
}
