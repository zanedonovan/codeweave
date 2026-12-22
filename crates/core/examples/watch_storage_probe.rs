//! Transport for the pinned upstream body replay. Not a shipped server or an SQL API.
// The exact pure watcher policy compiled by the CLI, reused in this isolated fixture.
#[allow(dead_code)]
#[path = "../../cli/src/watch_policy.rs"]
mod watch_policy;
use anyhow::{bail, Context, Result};
use cg_core::Store;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::Path;
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [op, root, disabled, force, wsl] = args.as_slice() {
        if op == "policy" {
            let yes = |s: &str| s == "1";
            println!(
                "{}",
                json!(watch_policy::disabled_reason(
                    Path::new(root),
                    yes(disabled),
                    yes(force),
                    yes(wsl)
                ))
            );
            return Ok(());
        }
    }
    let [mode, file] = args.as_slice() else {
        bail!("expected mode and path")
    };
    let store = match mode.as_str() {
        "initialize" => Store::open(file)?,
        "read" => Store::open_read_only(file)?,
        _ => bail!("unknown connection mode"),
    };
    println!("{}", store.connection_info()?);
    io::stdout().flush()?;
    // Move the original native handle; exclusive lock, PRAGMA and read operations
    // below use the very same initialized connection until this subprocess closes.
    let conn = store.into_verification_connection();
    for req in io::stdin().lock().lines() {
        let result = match req?.as_str() {
            "busy_timeout" => {
                json!(conn.pragma_query_value(None, "busy_timeout", |r| r.get::<_, u64>(0))?)
            }
            "journal_mode" => {
                json!(conn.pragma_query_value(None, "journal_mode", |r| r.get::<_, String>(0))?)
            }
            "begin" if mode == "initialize" => {
                conn.execute_batch("BEGIN EXCLUSIVE")?;
                Value::Null
            }
            "commit" if mode == "initialize" => {
                conn.execute_batch("COMMIT")?;
                Value::Null
            }
            "count_nodes" => {
                json!({"c":conn.query_row("SELECT count(*) FROM node",[],|r|r.get::<_,u64>(0))?})
            }
            "close" => break,
            _ => bail!("unsupported operation"),
        };
        println!("{result}");
        io::stdout().flush().context("return result")?;
    }
    Ok(())
}
