//! Bounded fixture protocol for the pinned WAL tests. No arbitrary SQL input.
use anyhow::{bail, ensure, Context, Result};
use cg_core::{wal_heal_bytes, CheckpointMode, Store};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("threshold") {
        println!("{}", wal_heal_bytes(a.get(1).map(String::as_str)));
        return Ok(());
    }
    let [mode, file] = a.as_slice() else {
        bail!("mode and filename needed")
    };
    let mut store = match mode.as_str() {
        "initialize" | "mutable" => Store::open(file)?,
        "read" => Store::open_read_only(file)?,
        _ => bail!("unknown mode"),
    };
    println!("{}", store.connection_info()?);
    io::stdout().flush()?;
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line == "close" {
            break;
        }
        ensure!(line.len() < 16 * 1024, "oversized fixture message");
        let req: Value = serde_json::from_str(&line)?;
        let op = req[0].as_str().context("operation")?;
        let out: Value = match op {
            "close" => break,
            "size" => json!(store.wal_size_bytes()?),
            "get_pages" => json!(store.wal_autocheckpoint()?),
            "set_pages" => {
                store.set_wal_autocheckpoint(u32::try_from(req[1].as_u64().context("pages")?)?)?;
                Value::Null
            }
            "journal_size_limit" => json!(store.verification_connection().pragma_query_value(
                None,
                "journal_size_limit",
                |r| r.get::<_, i64>(0)
            )?),
            "passive" => json!(store.checkpoint_wal(CheckpointMode::Passive)?),
            "truncate" => json!(store.checkpoint_wal(CheckpointMode::Truncate)?),
            "heal" => json!(store.heal_oversized_wal(wal_heal_bytes(
                std::env::var("SPANNERCG_WAL_HEAL_MB").ok().as_deref()
            ))?),
            "create_fixture" => {
                store.verification_connection().execute_batch(
                    "CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, blob TEXT)",
                )?;
                Value::Null
            }
            "insert_fixture" => {
                let v = req[1].as_str().context("text")?;
                ensure!(v.len() <= 4096, "fixture body too long");
                store
                    .verification_connection()
                    .execute("INSERT INTO t(blob) VALUES (?)", [v])?;
                Value::Null
            }
            "count_committed_junk" => {
                json!({"n":store.verification_connection().query_row("SELECT COUNT(*) FROM junk",[],|r|r.get::<_,u64>(0))?})
            }
            _ => bail!("unsupported native fixture operation"),
        };
        println!("{out}");
        io::stdout().flush()?;
    }
    Ok(())
}
