//! Test-only transport for unchanged local WAL-policy bodies. It exposes fixed
//! fixture operations, not a SQL endpoint, and runs on one held actual Store.
use anyhow::{bail, ensure, Context, Result};
use cg_core::{wal_soft_mib, Store};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};

fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("soft") {
        println!(
            "{}",
            wal_soft_mib(
                a.get(1).filter(|s| s.as_str() != "-").map(String::as_str),
                a.get(2).map(|s| s.parse()).transpose()?.unwrap_or(0)
            )
        );
        return Ok(());
    }
    if a.first().map(String::as_str) == Some("debounce") {
        println!(
            "{}",
            json!(codeweave_cli::watch_policy::parse_debounce_env(
                a.get(1).map(String::as_str)
            ))
        );
        return Ok(());
    }
    let [mode, p] = a.as_slice() else {
        bail!("mode and new fixture archive needed")
    };
    ensure!(
        mode == "initialize" || mode == "project",
        "invalid probe mode"
    );
    let mut store = Store::open(p)?;
    println!("{}", store.connection_info()?);
    std::io::stdout().flush()?;
    loop {
        let mut line = vec![];
        let n = std::io::stdin()
            .lock()
            .take(16385)
            .read_until(b'\n', &mut line)?;
        if n == 0 || line == b"close\n" {
            break;
        }
        ensure!(n <= 16384, "oversized request");
        let v: Value = serde_json::from_slice(&line)?;
        let r = (|| -> Result<Value> {
            match v[0].as_str().context("missing op")? {
                "get_pages" => Ok(json!(store.wal_autocheckpoint()?)),
                "set_pages" => {
                    store.set_wal_autocheckpoint(u32::try_from(
                        v[1].as_u64().context("page count")?,
                    )?)?;
                    Ok(Value::Null)
                }
                "size" => Ok(json!(store.wal_size_bytes()?)),
                "check" => {
                    let limit = v[1].as_u64().context("threshold")?;
                    let res = store.maintain_wal(limit)?;
                    Ok(if res.before_bytes <= limit {
                        Value::Null
                    } else {
                        json!(res)
                    })
                }
                "fold" => Ok(json!(store.maintain_wal(0)?)),
                "create_fixture" => {
                    store.verification_connection().execute_batch(
                        "CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, blob TEXT)",
                    )?;
                    Ok(Value::Null)
                }
                "insert_fixture" => {
                    let body = v[1].as_str().context("fixture bytes")?;
                    ensure!(body.len() <= 4096, "fixture body too large");
                    store
                        .verification_connection()
                        .execute("INSERT INTO t(blob) VALUES (?)", [body])?;
                    Ok(Value::Null)
                }
                "index_names" => {
                    let db = store.verification_connection();
                    let mut q = db.prepare(
                        "SELECT name FROM sqlite_schema WHERE type='index' AND name LIKE 'idx_%'",
                    )?;
                    let names = q
                        .query_map([], |r| r.get::<_, String>(0))?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    Ok(json!(names
                        .into_iter()
                        .map(|name| json!({"name":name}))
                        .collect::<Vec<_>>()))
                }
                "index" => {
                    ensure!(mode == "project", "not a local code project");
                    let root = std::path::Path::new(p)
                        .parent()
                        .and_then(|p| p.parent())
                        .context("no project root")?;
                    let op = |s: &mut Store| cg_indexer::index(s, root, "r", &Default::default());
                    let result = if v[1] == true {
                        store.with_wal_deferred(op)?
                    } else {
                        op(&mut store)?
                    };
                    let changed: std::collections::BTreeSet<_> =
                        result.source_changes.modified.iter().collect();
                    let current = store.snapshot("r")?.context("no indexed revision")?;
                    let modified_nodes: usize = current
                        .files
                        .iter()
                        .filter(|f| changed.contains(&f.path))
                        .map(|f| f.nodes.len())
                        .sum();
                    Ok(json!({"report":result,"modifiedNodes":modified_nodes}))
                }
                _ => bail!("unknown fixture operation"),
            }
        })();
        println!(
            "{}",
            match r {
                Ok(value) => json!({"ok":true,"value":value}),
                Err(e) => json!({"ok":false,"error":e.to_string()}),
            }
        );
        std::io::stdout().flush()?;
    }
    Ok(())
}
