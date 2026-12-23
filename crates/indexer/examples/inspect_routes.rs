//! Local SDK example; accepts one bounded JSON request from stdin, no source files opened.
use anyhow::{ensure, Result};
use serde::Deserialize;
use std::io::{self, Read};
#[derive(Deserialize)]
struct Input {
    framework: String,
    path: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    paths: Vec<String>,
}
fn main() -> Result<()> {
    let mut raw = Vec::new();
    io::stdin()
        .lock()
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut raw)?;
    ensure!(raw.len() <= 2 * 1024 * 1024, "request too large");
    let i: Input = serde_json::from_slice(&raw)?;
    let v = match i.framework.as_str() {
        "boundedFrameworkId" => {
            serde_json::json!(cg_indexer::route_candidates::bounded_framework_id(
                &i.path,
                &i.paths.iter().map(String::as_str).collect::<Vec<_>>()
            )?)
        }
        "detectNest" => serde_json::to_value(cg_indexer::route_candidates::nest_source_signal(
            &i.path, &i.source,
        )?)?,
        "detectDrupal" => serde_json::json!(cg_indexer::route_candidates::drupal::detects(
            Some(&i.source),
            &i.paths
        )),
        "claimsDrupal" => {
            serde_json::json!(cg_indexer::route_candidates::drupal::claims(&i.source))
        }
        "declaresGoFrame" => {
            serde_json::to_value(cg_indexer::route_candidates::declares_goframe(&i.source))?
        }
        "isPlayRoutesFile" => serde_json::to_value(cg_extract::is_play_routes(&i.path))?,
        "isSourceFile" => {
            serde_json::to_value(cg_extract::detect_language(&i.path, &i.source).is_some())?
        }
        _ => serde_json::to_value(cg_indexer::route_candidates::inspect(
            &i.framework,
            &i.path,
            &i.source,
        )?)?,
    };
    serde_json::to_writer(io::stdout().lock(), &v)?;
    Ok(())
}
