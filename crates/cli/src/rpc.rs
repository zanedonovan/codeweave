//! Newline-delimited stdio and stateless HTTP use the same read-only dispatcher.
use crate::catalog::{self, Catalog};
use anyhow::{ensure, Context, Result};
use cg_core::Store;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Write},
    path::{Component, Path, PathBuf},
};
pub const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
pub const REQUEST_LIMIT: usize = 64 * 1024;
#[derive(Clone)]
pub struct Service {
    pub db: PathBuf,
    pub repo: Option<String>,
    pub root: Option<PathBuf>,
    pub catalog: Catalog,
}
impl Service {
    pub fn query(&self, name: &str, args: &Value) -> Result<Value> {
        catalog::validate(name, args)?;
        if let Some(path) = args["projectPath"].as_str() {
            let root = self
                .root
                .as_ref()
                .context("projectPath is unavailable; select an indexed repo by ID")?;
            let p = Path::new(path);
            ensure!(
                p.is_absolute()
                    && !p.components().any(|c| matches!(c, Component::ParentDir))
                    && p.starts_with(root),
                "projectPath outside configured project root"
            );
            ensure!(self.repo.is_some(), "--project-root must identify a --repo");
            if let Some(repo) = args["repo"].as_str() {
                ensure!(
                    self.repo.as_deref() == Some(repo),
                    "repo and projectPath select different repositories"
                );
            }
        }
        let store = Store::open_read_only(&self.db)
            .context("cannot open the configured graph for reading")?;
        store.query(args["repo"].as_str().or(self.repo.as_deref()), name, args)
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    New,
    Initialized,
    Ready,
    Stateless,
}
fn err(id: Value, code: i64, msg: impl ToString) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg.to_string()}})
}
pub fn parse_error() -> Value {
    err(Value::Null, -32700, "Invalid JSON")
}
pub fn dispatch(s: &Service, phase: &mut Phase, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    if req["jsonrpc"] != "2.0"
        || !req["method"].is_string()
        || !id
            .as_ref()
            .is_none_or(|v| v.is_i64() || v.is_u64() || v.is_string())
    {
        return Some(err(Value::Null, -32600, "Invalid request"));
    }
    let method = req["method"].as_str().unwrap();
    let Some(id) = id else {
        if method == "notifications/initialized" && *phase == Phase::Initialized {
            *phase = Phase::Ready;
        }
        return None;
    };
    let empty = json!({});
    let p = req.get("params").unwrap_or(&empty);
    if !p.is_object() {
        return Some(err(id, -32602, "params must be an object"));
    }
    if method == "initialize" {
        if !matches!(phase, Phase::New | Phase::Stateless) {
            return Some(err(id, -32600, "session already initialized"));
        }
        let Some(ver) = p["protocolVersion"].as_str() else {
            return Some(err(id, -32602, "missing protocolVersion"));
        };
        if !p["capabilities"].is_object()
            || !p["clientInfo"]["name"].is_string()
            || !p["clientInfo"]["version"].is_string()
        {
            return Some(err(
                id,
                -32602,
                "initialize requires clientInfo and capabilities",
            ));
        }
        if *phase != Phase::Stateless {
            *phase = Phase::Initialized;
        }
        return Some(
            json!({"jsonrpc":"2.0","id":id,"result":{"protocolVersion":if VERSIONS.contains(&ver){ver}else{VERSIONS[0]},
  "capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"spannercg-rs","version":env!("CARGO_PKG_VERSION")},
  "instructions":"Read-only code graph. Results come from the most recent indexed snapshot, not the live filesystem. Use spannercg_explore first. Prefer exact repo IDs."}}),
        );
    }
    if method != "ping" && !matches!(phase, Phase::Ready | Phase::Stateless) {
        return Some(err(
            id,
            -32002,
            "server not initialized; send initialize followed by notifications/initialized",
        ));
    }
    let result = match method {
        "ping" => json!({}),
        "tools/list" => {
            if p.get("cursor").is_some() {
                return Some(err(id, -32602, "invalid cursor"));
            }
            json!({"tools":s.catalog.list()})
        }
        "tools/call" => {
            let Some(qual) = p["name"].as_str() else {
                return Some(err(id, -32602, "tool name is required"));
            };
            let name = match s.catalog.authorize(qual) {
                Ok(n) => n,
                Err(e) => return Some(err(id, -32602, e)),
            };
            let args = p.get("arguments").unwrap_or(&empty);
            if let Err(e) = catalog::validate(name, args) {
                return Some(err(id, -32602, e));
            }
            match s.query(name, args).and_then(|v| {
                let text = serde_json::to_string(&v)?;
                ensure!(
                    text.len() <= 2 * 1024 * 1024,
                    "response exceeds transport budget; narrow query"
                );
                Ok(text)
            }) {
                Ok(text) => json!({"content":[{"type":"text","text":text}],"isError":false}),
                Err(e) => json!({"content":[{"type":"text","text":e.to_string()}],"isError":true}),
            }
        }
        _ => return Some(err(id, -32601, "method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
/// Drain one frame while bounding allocation even if the newline never arrives.
pub fn read_frame(r: &mut impl BufRead, buf: &mut Vec<u8>) -> io::Result<Option<bool>> {
    buf.clear();
    let mut oversize = false;
    let mut any = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok(any.then_some(!oversize));
        }
        any = true;
        let newline = chunk.iter().position(|&b| b == b'\n');
        let n = newline.unwrap_or(chunk.len());
        oversize |= n > REQUEST_LIMIT.saturating_sub(buf.len());
        if !oversize {
            buf.extend_from_slice(&chunk[..n]);
        }
        r.consume(n + usize::from(newline.is_some()));
        if newline.is_some() {
            return Ok(Some(!oversize));
        }
    }
}
pub fn stdio(s: &Service, r: &mut impl BufRead, w: &mut impl Write) -> Result<()> {
    let mut phase = Phase::New;
    let mut buf = Vec::new();
    while let Some(valid) = read_frame(r, &mut buf)? {
        if valid && buf.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let reply = if !valid {
            Some(err(Value::Null, -32600, "request exceeds byte limit"))
        } else if let Ok(v) = serde_json::from_slice(&buf) {
            dispatch(s, &mut phase, v)
        } else {
            Some(parse_error())
        };
        if let Some(v) = reply {
            serde_json::to_writer(&mut *w, &v)?;
            w.write_all(b"\n")?;
            w.flush()?;
        }
    }
    Ok(())
}
