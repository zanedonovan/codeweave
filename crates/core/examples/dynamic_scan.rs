use anyhow::{ensure, Result};
use serde::Deserialize;
use std::io::{self, Read};
#[derive(Deserialize)]
struct Input {
    language: String,
    body: String,
    line: u32,
}
fn main() -> Result<()> {
    let mut raw = vec![];
    io::stdin().lock().take(262145).read_to_end(&mut raw)?;
    ensure!(raw.len() <= 262144, "input budget exceeded");
    let i: Input = serde_json::from_slice(&raw)?;
    serde_json::to_writer(
        io::stdout().lock(),
        &cg_core::dynamic_sites::scan(&i.language, &i.body, i.line),
    )?;
    Ok(())
}
