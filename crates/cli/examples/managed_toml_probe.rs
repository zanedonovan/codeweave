//! Test bridge for the production pure buffer operations; no file API and no arbitrary target.
#[path = "../src/lifecycle/config/managed_toml.rs"]
#[allow(dead_code)]
mod managed_toml;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use serde_json::json;
use std::io::{self, Read};
#[derive(Deserialize)]
struct Input {
    op: String,
    header: String,
    #[serde(default)]
    file: String,
    #[serde(default)]
    block: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    args: Vec<String>,
}
fn main() -> Result<()> {
    let mut raw = String::new();
    io::stdin().take(2_097_153).read_to_string(&mut raw)?;
    if raw.len() > 2_097_152 {
        bail!("oversized request")
    }
    let i: Input = serde_json::from_str(&raw).context("invalid test request")?;
    let v = match &*i.op {
        "build" => json!(managed_toml::block(&i.header, &i.command, &i.args)?),
        "upsert" | "remove" => {
            let (s, a) = if i.op == "upsert" {
                managed_toml::upsert(&i.file, &i.header, &i.block)?
            } else {
                managed_toml::remove(&i.file, &i.header)?
            };
            json!({"content":s,"action":a})
        }
        _ => bail!("unknown test operation"),
    };
    println!("{v}");
    Ok(())
}
