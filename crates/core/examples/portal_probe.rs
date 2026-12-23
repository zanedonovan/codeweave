//! Differential adapter: run production algorithms, requesting rows only from the injected test store.
use anyhow::{bail, Context, Result};
use cg_core::portal::{self, Body, Def, Reader};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
struct Rpc<R: BufRead> {
    input: R,
}
impl<R: BufRead> Rpc<R> {
    fn read<T: DeserializeOwned>(&mut self) -> Result<T> {
        let mut line = String::new();
        self.input.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }
    fn ask<T: DeserializeOwned>(&mut self, method: &str, args: Value) -> Result<T> {
        println!("{}", json!({"request":method,"args":args}));
        std::io::stdout().flush()?;
        self.read()
    }
}
impl<R: BufRead> Reader for Rpc<R> {
    fn exact(&mut self, q: &str) -> Result<Vec<Def>> {
        self.ask("exact", json!(q))
    }
    fn alternate(&mut self, q: &str) -> Result<Vec<Def>> {
        self.ask("alternate", json!(q))
    }
    fn prefix(&mut self, q: &str) -> Result<Vec<Def>> {
        self.ask("prefix", json!(q))
    }
    fn incoming_paths(&mut self, d: &[Def]) -> Result<(Vec<String>, bool)> {
        self.ask("incoming", json!(d))
    }
    fn body(&mut self, p: &str, m: usize) -> Result<Body> {
        self.ask("body", json!([p, m]))
    }
}
fn main() -> Result<()> {
    let stdin = std::io::stdin();
    let mut rpc = Rpc {
        input: stdin.lock(),
    };
    let req: Value = rpc.read()?;
    let q = req["q"].as_str().unwrap_or("");
    let v = match req["op"].as_str() {
        Some("match" | "blocks") => {
            let lines: Vec<&str> = req["lines"]
                .as_array()
                .context("missing lines")?
                .iter()
                .map(|s| s.as_str().context("expected text"))
                .collect::<Result<_>>()?;
            if req["op"] == "match" {
                json!(portal::find_match_lines(&lines, q))
            } else {
                json!(
                    portal::snippets(
                        &lines,
                        &serde_json::from_value::<Vec<usize>>(req["indices"].clone())?
                    )
                    .0
                )
            }
        }
        Some("suggest") => portal::suggestions(&mut rpc, q)?["items"].clone(),
        Some("uses") => portal::uses(&mut rpc, q, req["offset"].as_u64().unwrap_or(0) as usize)?,
        Some("view") => {
            portal::viewer(&mut rpc, req["path"].as_str().context("path required")?, q)?
        }
        _ => bail!("unknown operation"),
    };
    println!("{}", json!({"result":v}));
    Ok(())
}
