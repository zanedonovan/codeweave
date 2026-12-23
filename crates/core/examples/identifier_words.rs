//! Direct verification bridge to production definitions (no copy of their rules).
use anyhow::{bail, Context, Result};
use cg_core::identifier_words::{normalize_word, prose, segments, variants};
use serde_json::json;
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let op = args.next().context("missing operation")?;
    let input = args.next().context("missing input")?;
    let v = match op.as_str() {
        "segments" => json!(segments(&input)),
        "word" => json!(normalize_word(&input)),
        "prose" => json!(prose(&input)),
        "variants" => json!(variants(&input)),
        _ => bail!("unknown operation"),
    };
    println!("{}", v);
    Ok(())
}
