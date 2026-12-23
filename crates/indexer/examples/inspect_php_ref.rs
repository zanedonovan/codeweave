//! Distinguish the spelling of an include from a PHP namespace. Does not resolve either one.
use anyhow::{ensure, Result};
use serde::Deserialize;
use std::io::{self, Read};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ref {
    language: String,
    reference_kind: String,
    reference_name: String,
}
fn main() -> Result<()> {
    let mut b = Vec::new();
    io::stdin().lock().take(16385).read_to_end(&mut b)?;
    ensure!(b.len() <= 16384, "request too large");
    let r: Ref = serde_json::from_slice(&b)?;
    println!(
        "{}",
        cg_indexer::is_php_include_path_ref(&r.language, &r.reference_kind, &r.reference_name)
    );
    Ok(())
}
