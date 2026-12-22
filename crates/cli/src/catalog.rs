//! Upstream tool names and argument casing; the descriptions reflect snapshot semantics.
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;
pub const PREFIX: &str = "spannercg_";
pub const NAMES: &[&str] = &[
    "explore",
    "node",
    "callers",
    "callees",
    "impact",
    "search",
    "status",
    "files",
    "list_repos",
];
#[derive(Clone)]
pub struct Catalog(BTreeSet<&'static str>);
impl Catalog {
    pub fn new(list: Option<&str>) -> Result<Self> {
        let list = list
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("explore");
        if list == "all" {
            return Ok(Self(NAMES.iter().copied().collect()));
        }
        let mut out = BTreeSet::new();
        for t in list.split(',') {
            let s = t.trim().trim_start_matches(PREFIX);
            out.insert(
                NAMES
                    .iter()
                    .copied()
                    .find(|&n| n == s)
                    .with_context(|| format!("unknown tool {t}"))?,
            );
        }
        Ok(Self(out))
    }
    pub fn authorize(&self, name: &str) -> Result<&'static str> {
        name.strip_prefix(PREFIX)
            .and_then(|n| self.0.get(n).copied())
            .context("unknown or disabled tool")
    }
    pub fn list(&self) -> Vec<rmcp::model::Tool> {
        use rmcp::model::{Tool, ToolAnnotations};
        NAMES
            .iter()
            .filter(|n| self.0.contains(**n))
            .map(|&name| {
                let (desc, properties, required) = schema(name);
                let shape = Map::from_iter([
                    ("type".into(), json!("object")),
                    ("properties".into(), Value::Object(properties)),
                    ("required".into(), json!(required)),
                    ("additionalProperties".into(), Value::Bool(false)),
                ]);
                Tool::new(format!("{PREFIX}{name}"), desc, shape).with_annotations(
                    ToolAnnotations::new()
                        .read_only(true)
                        .destructive(false)
                        .idempotent(true)
                        .open_world(false),
                )
            })
            .collect()
    }
}
fn s() -> Value {
    json!({"type":"string","minLength":1,"maxLength":4096})
}
fn i(min: u64, max: u64) -> Value {
    json!({"type":"integer","minimum":min,"maximum":max})
}
fn b() -> Value {
    json!({"type":"boolean"})
}
fn schema(n: &str) -> (&'static str, Map<String, Value>, Vec<&'static str>) {
    let mut m = Map::new();
    let mut r = vec![];
    if n != "list_repos" {
        m.insert("repo".into(), s());
        m.insert("projectPath".into(), s());
    }
    if matches!(n, "explore" | "search") {
        m.insert("query".into(), s());
        r.push("query");
    }
    if matches!(n, "callers" | "callees" | "impact" | "node") {
        m.insert("symbol".into(), s());
        m.insert("file".into(), s());
        if n != "node" {
            r.push("symbol");
        }
    }
    let desc = match n {
        "explore" => {
            m.insert("maxFiles".into(), i(1, cg_core::MAX_EXPLORE_FILES as u64));
            "Explore matching symbols, relationships and available indexed source across files."
        }
        "search" => {
            m.insert("kind".into(), s());
            m.insert("limit".into(), i(1, 100));
            "Search the published symbols by name."
        }
        "callers" | "callees" => {
            m.insert("limit".into(), i(1, 100));
            if n == "callers" {
                "Show incoming indexed calls and related reference kinds. Inspect the edge type; a reference is not proof of a call."
            } else {
                "Show outgoing indexed calls and related reference kinds; inspect the edge type."
            }
        }
        "impact" => {
            m.insert("depth".into(), i(1, 10));
            "Bounded dependency traversal, not a dynamic proof of runtime impact."
        }
        "node" => {
            for k in ["includeCode", "symbolsOnly"] {
                m.insert(k.into(), b());
            }
            for k in ["line", "offset"] {
                m.insert(k.into(), i(1, u32::MAX.into()));
            }
            m.insert("limit".into(), i(1, 2000));
            "Read a symbol or indexed file snapshot, not the live filesystem."
        }
        "files" => {
            for k in ["path", "pattern"] {
                m.insert(k.into(), s());
            }
            m.insert(
                "format".into(),
                json!({"type":"string","enum":["tree","flat","grouped"]}),
            );
            m.insert("maxDepth".into(), i(0, 128));
            m.insert("includeMetadata".into(), b());
            "List files in the published snapshot."
        }
        "status" => "Report indexed file, symbol and edge statistics.",
        "list_repos" => "List repositories in the code graph.",
        _ => unreachable!(),
    };
    (desc, m, r)
}
pub fn validate(n: &str, v: &Value) -> Result<()> {
    let (_, props, required) = schema(n);
    let obj = v.as_object().context("arguments must be an object")?;
    for k in required {
        ensure!(obj.contains_key(k), "missing argument {k}");
    }
    if n == "node" {
        ensure!(
            obj.contains_key("symbol") || obj.contains_key("file"),
            "node requires symbol or file"
        );
    }
    for (k, v) in obj {
        let spec = props
            .get(k)
            .with_context(|| format!("unknown argument {k}"))?;
        match spec["type"].as_str() {
            Some("string") => {
                let v = v
                    .as_str()
                    .with_context(|| format!("{k} must be a string"))?;
                ensure!(
                    !v.trim().is_empty() && v.len() <= 4096,
                    "invalid length for {k}"
                );
                if let Some(e) = spec["enum"].as_array() {
                    ensure!(e.iter().any(|x| x == v), "invalid value for {k}");
                }
            }
            Some("integer") => {
                let num = v
                    .as_u64()
                    .with_context(|| format!("{k} must be a nonnegative integer"))?;
                ensure!(
                    (spec["minimum"].as_u64().unwrap()..=spec["maximum"].as_u64().unwrap())
                        .contains(&num),
                    "{k} outside supported range"
                );
            }
            Some("boolean") => ensure!(v.is_boolean(), "{k} must be a boolean"),
            _ => bail!("unexpected catalog schema"),
        }
    }
    Ok(())
}
