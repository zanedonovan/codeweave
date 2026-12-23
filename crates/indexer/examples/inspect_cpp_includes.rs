//! Inspect ordinary C-family include declarations and a bounded project search policy.
use anyhow::{bail, ensure, Result};
use cg_indexer::cpp_includes as cpp;
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    io::{self, Read},
    path::PathBuf,
};
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Roots {
        root: PathBuf,
    },
    Directives {
        language: String,
        source: String,
    },
    Select {
        file: String,
        spelling: String,
        quoted: bool,
        files: BTreeSet<String>,
        dirs: Vec<String>,
    },
}
fn main() -> Result<()> {
    let mut b = vec![];
    io::stdin()
        .lock()
        .take(6 * 1024 * 1024 + 1)
        .read_to_end(&mut b)?;
    ensure!(b.len() <= 6 * 1024 * 1024, "request bounds");
    let r = match serde_json::from_slice::<Request>(&b)? {
        Request::Roots { root } => {
            serde_json::to_value(cpp::configuration(&root)?.declared_roots())?
        }
        Request::Directives { language, source } => {
            serde_json::to_value(cpp::source_mappings(&language, &source))?
        }
        Request::Select {
            file,
            spelling,
            quoted,
            files,
            dirs,
        } => {
            if files.len() > 65536 {
                bail!("inventory too large")
            }
            serde_json::to_value(
                cpp::Search::from_normal(&dirs)
                    .and_then(|s| s.in_inventory(&file, &spelling, quoted, &files)),
            )?
        }
    };
    println!("{}", serde_json::to_string(&r)?);
    Ok(())
}
