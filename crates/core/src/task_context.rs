//! A local, bounded projection of ranked graph context; no filesystem access.
use crate::{display_source_allowed, Node};
use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fmt::Write as _;

pub const FILE_BOUND: usize = 256 * 1024;
/// Maximum compact JSON response, shared by local transports.
pub const JSON_BOUND: usize = 25_000;
pub(crate) fn bounded_identity(n: &Node) -> bool {
    n.id.len() <= 1024 && n.file_path.len() <= 1024 && n.kind.len() <= 80 && n.language.len() <= 80
}

pub(crate) struct Options {
    pub nodes: usize,
    pub depth: usize,
    pub blocks: usize,
    pub block_bytes: usize,
    pub include_code: bool,
}
impl Options {
    pub(crate) fn read(a: &Value) -> Result<Self> {
        fn bounded(a: &Value, k: &str, d: usize, max: usize) -> Result<usize> {
            match a.get(k) {
                None => Ok(d),
                Some(v) => {
                    let n = v
                        .as_u64()
                        .context("expected nonnegative integer context limit")?;
                    ensure!(n <= max as u64, "context limit {k} exceeds {max}");
                    Ok(n as usize)
                }
            }
        }
        ensure!(
            a.as_object()
                .context("expected context options")?
                .keys()
                .all(|k| matches!(
                    k.as_str(),
                    "query"
                        | "repo"
                        | "maxNodes"
                        | "depth"
                        | "maxCodeBlocks"
                        | "maxCodeBlockSize"
                        | "includeCode"
                )),
            "unsupported task context option"
        );
        let include_code = a
            .get("includeCode")
            .map(|v| v.as_bool().context("includeCode must be boolean"))
            .transpose()?
            .unwrap_or(true);
        Ok(Self {
            nodes: bounded(a, "maxNodes", 24, 32)?,
            depth: bounded(a, "depth", 1, 2)?,
            blocks: bounded(a, "maxCodeBlocks", 3, 8)?,
            block_bytes: bounded(a, "maxCodeBlockSize", 2000, 4096)?,
            include_code,
        })
    }
}
pub(crate) fn arguments(a: &Value) -> Result<(Options, &str)> {
    let options = Options::read(a)?;
    let query = crate::query::string(a, "query")?.context("query string required")?;
    Ok((options, query))
}

/// Validate the same arguments as the task-context query before worker admission.
pub fn validate_arguments(a: &Value) -> Result<()> {
    arguments(a).map(|_| ())
}

pub(crate) fn source(db: &Connection, repo: &str, n: &Node, budget: usize) -> Result<Value> {
    let p = &n.file_path;
    let item: Option<(String, Option<usize>)> = db
        .query_row(
            "SELECT language,octet_length(source) FROM file WHERE repo=? AND path=?",
            [repo, p],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((lang, bytes)) = item else {
        return Ok(json!({"available":false,"reason":"file not indexed"}));
    };
    if !display_source_allowed(p, &lang) || !display_source_allowed(p, &n.language) {
        return Ok(json!({"available":false,"reason":"configuration values withheld"}));
    }
    let Some(size) = bytes else {
        return Ok(json!({"available":false,"reason":"source not retained"}));
    };
    if size > FILE_BOUND {
        return Ok(json!({"available":false,"reason":"indexed file exceeds context source limit"}));
    }
    let text: String = db.query_row(
        "SELECT source FROM file WHERE repo=? AND path=?",
        [repo, p],
        |r| r.get(0),
    )?;
    let start = n.start_line as usize;
    let end = n.end_line as usize;
    if start == 0 || end < start {
        return Ok(json!({"available":false,"reason":"invalid indexed span"}));
    }
    Ok(crate::query::slice(
        Some(&text),
        start,
        end - start + 1,
        budget,
    ))
}

/// Caller-owned local sample. The core independently checks matched bytes against
/// the indexed SHA-256; it receives no checkout root and never opens a file.
#[derive(Clone, Debug)]
pub enum CheckoutSample {
    Matched(String),
    Absent,
    Drifted,
    TooLarge,
    AttemptLimit,
}
pub(crate) type CheckoutReader<'a> = dyn FnMut(&str, &str) -> Result<CheckoutSample> + 'a;

/// Reuse the same digest and protected-file authority for local verified projections.
pub(crate) fn checkout_text(
    db: &Connection,
    repo: &str,
    p: &str,
    read: &mut CheckoutReader<'_>,
) -> Result<std::result::Result<String, Value>> {
    use crate::archive_observation::{checkout_digest, CheckoutDigest};
    use sha2::{Digest, Sha256};
    let digest = match checkout_digest(db, repo, p)? {
        CheckoutDigest::NotIndexed => return Ok(Err(json!({"available":false,"reason":"file not indexed"}))),
        CheckoutDigest::Withheld => return Ok(Err(json!({"available":false,"reason":"configuration values withheld"}))),
        CheckoutDigest::Available(hash) => hash,
    };
    let sample = read(p, &digest)?;
    let text = match sample {
        CheckoutSample::Matched(text) => text,
        CheckoutSample::Absent => return Ok(Err(json!({"available":false,"checkoutEvidence":"absent","reason":"indexed checkout file absent"}))),
        CheckoutSample::Drifted => return Ok(Err(json!({"available":false,"checkoutEvidence":"drifted","reason":"checkout source differs from indexed digest; sync first"}))),
        CheckoutSample::TooLarge => return Ok(Err(json!({"available":false,"reason":"checkout file exceeds context source limit"}))),
        CheckoutSample::AttemptLimit => return Ok(Err(json!({"available":false,"reason":"checkout source attempt limit"}))),
    };
    ensure!(text.len() <= FILE_BOUND, "checkout sample exceeds context source limit");
    ensure!(format!("{:x}", Sha256::digest(text.as_bytes())) == digest,
        "checkout sample differs from indexed digest");
    Ok(Ok(text))
}

pub(crate) fn checkout_source(
    db: &Connection,
    repo: &str,
    n: &Node,
    budget: usize,
    read: &mut CheckoutReader<'_>,
) -> Result<Value> {
    let p = &n.file_path;
    if !display_source_allowed(p, &n.language) {
        return Ok(json!({"available":false,"reason":"configuration values withheld"}));
    }
    let start = n.start_line as usize;
    let end = n.end_line as usize;
    if start == 0 || end < start {
        return Ok(json!({"available":false,"reason":"invalid indexed span"}));
    }
    let text = match checkout_text(db, repo, p, read)? {
        Ok(text) => text,
        Err(disposition) => return Ok(disposition),
    };
    if text.lines().count() < end {
        return Ok(json!({"available":false,"reason":"invalid indexed span","checkoutEvidence":"matched"}));
    }
    let mut result = crate::query::slice(Some(&text), start, end-start+1, budget);
    if result["text"].as_str().is_none_or(str::is_empty) {
        return Ok(json!({"available":false,"reason":"context source byte budget","checkoutEvidence":"matched"}));
    }
    result["origin"] = json!("verifiedCheckout");
    result["checkoutEvidence"] = json!("matched");
    Ok(result)
}

pub(crate) fn project(
    q: &str,
    nodes: Vec<Value>,
    edges: Vec<Value>,
    truncated: bool,
    include: bool,
) -> Value {
    json!({"query":q,"nodes":nodes,"edges":edges,"entryPoints":[],"truncated":truncated,
           "includeCode":include,"meaning":"ranked static indexed context, not proof of runtime execution"})
}
fn key(v: &Value) -> (String, String) {
    (
        v["repo"].as_str().unwrap_or("").to_owned(),
        v["id"].as_str().unwrap_or("").to_owned(),
    )
}
/// Nodes reached in the index still need a visible path after display-budget pruning.
fn normalize(v: &mut Value) {
    let nodes = v["nodes"].as_array().expect("context projection");
    let keys = nodes.iter().map(key).collect::<BTreeSet<_>>();
    let roots = nodes
        .iter()
        .filter(|n| n["entryEvidence"].is_string())
        .map(|n| json!({"id":n["id"],"repo":n["repo"]}))
        .collect::<Vec<_>>();
    let mut connected = roots.iter().map(key).collect::<BTreeSet<_>>();
    v["entryPoints"] = json!(roots);
    let links = v["edges"].as_array_mut().expect("context projection");
    links.retain(|e| keys.contains(&key(&e["from"])) && keys.contains(&key(&e["to"])));
    let pairs = links
        .iter()
        .map(|e| (key(&e["from"]), key(&e["to"])))
        .collect::<Vec<_>>();
    loop {
        let n = connected.len();
        for (f, t) in &pairs {
            if connected.contains(f) {
                connected.insert(t.clone());
            }
            if connected.contains(t) {
                connected.insert(f.clone());
            }
        }
        if n == connected.len() {
            break;
        }
    }
    if connected.len() != keys.len() {
        links.retain(|e| connected.contains(&key(&e["from"])));
        v["nodes"]
            .as_array_mut()
            .expect("context projection")
            .retain(|n| connected.contains(&key(n)));
        v["truncated"] = json!(true);
    }
}
pub(crate) fn fit(v: &mut Value) -> Result<()> {
    loop {
        normalize(v);
        if serde_json::to_vec(v)?.len() <= JSON_BOUND {
            return Ok(());
        }
        v["truncated"] = json!(true);
        let ns = v["nodes"]
            .as_array_mut()
            .context("missing task context nodes")?;
        if let Some(n) = ns.iter_mut().rev().find(|n| n["code"]["text"].is_string()) {
            n["code"] = json!({"available":false,"reason":"context output limit"});
            continue;
        }
        ns.pop().context("context metadata exceeds output limit")?;
    }
}
/// Escape untrusted inline fields; snippet body uses a longer fence than any source run.
fn inline(s: &str) -> String {
    let mut r = String::new();
    for c in s.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            c if c.is_control() => r.push(' '),
            '\\' | '[' | ']' | '(' | ')' | '*' | '_' | '#' | '!' | '|' | '~' | '`' => {
                r.push('\\');
                r.push(c)
            }
            c => r.push(c),
        }
    }
    r
}
pub fn markdown(v: &Value) -> Result<String> {
    let nodes = v["nodes"].as_array().context("missing context nodes")?;
    let mut r = format!(
        "## Code Context\n\n**Query:** {}\n\nSnapshot: {} at {}\n",
        inline(v["query"].as_str().context("missing query")?),
        inline(v["repo"].as_str().context("missing repo")?),
        inline(v["revision"].as_str().context("missing revision")?)
    );
    if v["indexParseFailures"].as_object().is_some_and(|m| !m.is_empty()) {
        r.push_str("\nIndex is partial: malformed source files were omitted. Missing symbols or relationships are not evidence of absence.\n");
    }
    if v["truncated"] == true {
        r.push_str("\nBounded result: additional evidence or source was omitted.\n")
    }
    r.push_str("\n### Entry Points\n");
    for n in nodes.iter().filter(|n| n["entryEvidence"].is_string()) {
        writeln!(
            r,
            "- {} ({}:{})",
            inline(n["name"].as_str().unwrap_or("")),
            inline(n["filePath"].as_str().unwrap_or("")),
            n["startLine"]
        )?;
    }
    let others = nodes
        .iter()
        .filter(|n| !n["entryEvidence"].is_string())
        .collect::<Vec<_>>();
    if !others.is_empty() {
        r.push_str("\n### Related Symbols\n");
        for n in others {
            writeln!(
                r,
                "- {} ({}:{})",
                inline(n["name"].as_str().unwrap_or("")),
                inline(n["filePath"].as_str().unwrap_or("")),
                n["startLine"]
            )?
        }
    }
    let mut started = false;
    for n in nodes {
        let Some(text) = n["code"]["text"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        if !started {
            r.push_str("\n### Code\n");
            started = true
        }
        if n["code"]["origin"] == "verifiedCheckout" {
            r.push_str("\nSource: verified checkout sample at the indexed digest.\n");
        }
        let mut longest = 0;
        let mut run = 0;
        for c in text.bytes() {
            if c == b'`' {
                run += 1;
                longest = longest.max(run)
            } else {
                run = 0
            }
        }
        let fence = "`".repeat(3.max(longest + 1));
        let lang = n["language"]
            .as_str()
            .filter(|s| s.len() <= 24 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            .unwrap_or("");
        writeln!(
            r,
            "\n{}:{}\n{fence}{lang}\n{}{fence}",
            inline(n["filePath"].as_str().unwrap_or("")),
            n["code"]["startLine"],
            text
        )?;
    }
    if v["includeCode"] == true && !started {
        r.push_str("\nNo displayable source blocks in this bounded result.\n")
    }
    ensure!(
        r.len() <= 128 * 1024,
        "rendered context exceeds byte ceiling"
    );
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_index_is_visible_in_context_markdown() {
        let mut v=project("query",vec![],vec![],false,false);
        v["repo"]=json!("r");
        v["revision"]=json!("rev");
        assert!(!markdown(&v).unwrap().contains("Index is partial"));
        v["indexParseFailures"]=json!({"r":1});
        assert!(markdown(&v).unwrap().contains("Missing symbols or relationships are not evidence of absence."));
    }
    #[test]
    fn pruned_bridge_cannot_leave_untraceable_related_code() {
        let k = |id: &str| json!({"repo":"r","id":id});
        let mut a = k("a");
        a["entryEvidence"] = json!("distinctiveExact");
        let p = |a: &str, b: &str| json!({"from":k(a),"to":k(b),"kind":"calls"});
        let mut v = project(
            "a",
            vec![a, k("b"), k("z")],
            vec![p("a", "b"), p("b", "removed"), p("removed", "z")],
            false,
            false,
        );
        fit(&mut v).unwrap();
        assert_eq!(v["entryPoints"], json!([k("a")]));
        assert_eq!(v["nodes"].as_array().unwrap().len(), 2);
        assert!(v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["id"] != "z"));
        assert_eq!(v["edges"], json!([p("a", "b")]));
        assert_eq!(v["truncated"], true);
    }
    #[test]
    fn quoted_multibyte_body_cannot_overflow_or_leave_stale_graph_links() {
        let mut root = json!({"id":"root","repo":"r","name":"Root","filePath":"r.ts","entryEvidence":"weakLexical"});
        root["code"] = json!({"text":"雪\"".repeat(9000)});
        let mut v = project("query", vec![root], vec![], false, true);
        fit(&mut v).unwrap();
        assert_eq!(v["nodes"][0]["code"]["reason"], "context output limit");
        assert!(serde_json::to_vec(&v).unwrap().len() <= JSON_BOUND);
        let mut huge = project(&"q".repeat(JSON_BOUND + 1), vec![], vec![], false, false);
        assert!(fit(&mut huge).is_err());
    }
    #[test]
    fn unsupported_or_loosely_typed_options_do_not_change_context_policy() {
        for value in [
            json!({"livePath":"./"}),
            json!({"depth":"2"}),
            json!({"maxNodes":33}),
            json!({"includeCode":1}),
        ] {
            assert!(Options::read(&value).is_err());
        }
        assert!(Options::read(&json!({"includeCode":false,"depth":0,"maxCodeBlocks":0})).is_ok());
    }
}
