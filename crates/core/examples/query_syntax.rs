//! JSON bridge for the unchanged original query-grammar tests. Calls only product primitives.
use anyhow::{bail, Context, Result};
use cg_core::query_syntax::{bounded_edit_distance, normalize_query_spelling, parse_query};
use serde::Deserialize;
use std::io;
#[derive(Deserialize)]
struct Request {
    op: String,
    input: String,
    other: Option<String>,
    budget: Option<usize>,
}
fn main() -> Result<()> {
    let r: Request =
        serde_json::from_reader(io::stdin().lock()).context("invalid query probe request")?;
    let out = match r.op.as_str() {
        "parse" => serde_json::to_value(parse_query(&r.input))?,
        "normalize" => normalize_query_spelling(&r.input).into(),
        "distance" => bounded_edit_distance(
            &r.input,
            r.other.as_deref().context("missing other")?,
            r.budget.context("missing budget")?,
        )
        .into(),
        _ => bail!("unknown query operation"),
    };
    serde_json::to_writer(io::stdout().lock(), &out)?;
    Ok(())
}
