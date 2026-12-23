//! Evaluate bounded logical file paths using the same public APIs as census. Does not read a checkout.
use anyhow::{bail, ensure, Result};
use cg_indexer::corpus_analysis as corpus;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, Read};
#[derive(Deserialize)]
struct Request {
    op: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    rules: Vec<String>,
    #[serde(default)]
    extensions: Value,
}
fn main() -> Result<()> {
    let mut raw = Vec::new();
    io::stdin().lock().take(262_145).read_to_end(&mut raw)?;
    ensure!(raw.len() <= 262_144, "request too large");
    let r: Request = serde_json::from_slice(&raw)?;
    let v = match r.op.as_str() {
        "role" => match corpus::classify(&r.path) {
            corpus::Role::Code => json!({"role":"code"}),
            corpus::Role::Fixture(pattern) => json!({"role":"fixture","fixturePattern":pattern}),
            corpus::Role::Generated => json!({"role":"generated"}),
            corpus::Role::Test => json!({"role":"test"}),
        },
        "generated" => json!(cg_core::looks_generated(&r.path)),
        "runtime" => json!(corpus::is_runtime_directory(r.path.as_ref())),
        "major" => json!(corpus::major_dir(&r.path)),
        "language" => {
            let p = if r.extensions.is_null() {
                cg_indexer::ProjectPolicy::default()
            } else {
                cg_indexer::ProjectPolicy::parse(&json!({"extensions":r.extensions}).to_string())?
            };
            json!(corpus::source_language(&r.path, "", &p.extensions))
        }
        "preview" => serde_json::to_value(corpus::preview(
            r.paths.iter().map(String::as_str),
            &r.rules,
        )?)?,
        _ => bail!("unknown corpus operation"),
    };
    println!("{}", serde_json::to_string(&v)?);
    Ok(())
}
