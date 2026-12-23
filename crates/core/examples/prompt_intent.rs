//! Harness for upstream whole bodies: all semantics are in the real core library.
use anyhow::{bail, Context, Result};
use cg_core::{identifier_words, prompt_intent, Store};
use serde_json::json;
fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let op = a.next().context("operation")?;
    let input = a.next().context("input")?;
    let result = match op.as_str() {
        "keyword" => json!(prompt_intent::has_keyword(&input)),
        "tokens" => json!(prompt_intent::code_tokens(&input)),
        "structural" => json!(prompt_intent::is_structural(&input)),
        "words" => json!(identifier_words::prose(&input)),
        "vocab" => {
            let db = Store::open_read_only(a.next().context("db")?)?;
            let repo = a.next().context("repo")?;
            let words: Vec<String> = serde_json::from_str(&input)?;
            let result = db.read_view()?.segment_matches(&repo, &words)?;
            json!(result)
        }
        _ => bail!("unknown operation"),
    };
    println!("{}", serde_json::to_string(&result)?);
    Ok(())
}
