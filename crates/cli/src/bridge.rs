//! Stdio-to-self-hosted-MCP adapter, for agents without HTTP transport.
use crate::{
    http::load_token,
    rpc::{parse_error, read_frame, VERSIONS},
};
use anyhow::{ensure, Context, Result};
use reqwest::{blocking::Client, redirect::Policy, StatusCode, Url};
use serde_json::{json, Value};
use std::{
    io::{BufRead, Read, Write},
    net::IpAddr,
    path::Path,
    time::Duration,
};
pub fn run(
    endpoint: &str,
    token_file: &Path,
    r: &mut impl BufRead,
    w: &mut impl Write,
) -> Result<()> {
    let url = Url::parse(endpoint)?;
    let loopback = url
        .host_str()
        .and_then(|s| s.trim_matches(&['[', ']'][..]).parse::<IpAddr>().ok())
        .is_some_and(|ip| ip.is_loopback());
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "credentials, query strings and fragments are not allowed in endpoint URL"
    );
    ensure!(
        url.scheme() == "https" || (url.scheme() == "http" && loopback),
        "use https:// with valid TLS (http:// only for loopback IPs)"
    );
    let token = String::from_utf8(load_token(token_file)?)?;
    let client = Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()?;
    let mut version: Option<String> = None;
    let mut buf = Vec::new();
    while let Some(valid) = read_frame(r, &mut buf)? {
        if valid && buf.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let req: Value = if valid {
            serde_json::from_slice(&buf).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let reply = if !req.is_object() {
            Some(parse_error())
        } else {
            let mut call = client
                .post(url.clone())
                .bearer_auth(&token)
                .header("content-type", "application/json")
                .header("accept", "application/json, text/event-stream");
            if let Some(v) = &version {
                call = call.header("mcp-protocol-version", v);
            }
            let notification = req.get("id").is_none();
            let id = req.get("id").cloned().unwrap_or(Value::Null);
            match (|| -> Result<Option<Value>> {
                let resp = call
                    .body(buf.clone())
                    .send()
                    .context("shared MCP transport failed")?;
                if resp.status() == StatusCode::ACCEPTED && notification {
                    return Ok(None);
                }
                ensure!(
                    resp.status().is_success(),
                    "shared MCP responded HTTP {}",
                    resp.status().as_u16()
                );
                const CAP: u64 = 3 * 1024 * 1024;
                let mut bytes = Vec::new();
                resp.take(CAP + 1).read_to_end(&mut bytes)?;
                ensure!(bytes.len() as u64 <= CAP, "shared response too large");
                let reply: Value = serde_json::from_slice(&bytes)?;
                ensure!(
                    !notification
                        && reply["jsonrpc"] == "2.0"
                        && reply["id"] == id
                        && (reply.get("result").is_some() ^ reply.get("error").is_some()),
                    "shared response did not match request"
                );
                if req["method"] == "initialize" {
                    version = reply["result"]["protocolVersion"]
                        .as_str()
                        .filter(|v| VERSIONS.contains(v))
                        .map(str::to_owned);
                }
                Ok(Some(reply))
            })() {
                Ok(v) => v,
                Err(e) if notification => {
                    eprintln!("notification delivery failed: {e}");
                    None
                }
                Err(e) => Some(
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":e.to_string()}}),
                ),
            }
        };
        if let Some(v) = reply {
            serde_json::to_writer(&mut *w, &v)?;
            w.write_all(b"\n")?;
            w.flush()?;
        }
    }
    Ok(())
}
