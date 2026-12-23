//! Bound the complete compact JSON result (UTF-8), not just its unescaped source snippets.
//! Units differ deliberately from the upstream JavaScript renderer's UTF-16 characters.
use anyhow::{Context, Result};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Budget {
    pub source: usize,
    pub total: usize,
    pub files: usize,
}
impl Budget {
    pub(crate) fn for_repo(db: &Connection, repo: &str) -> Result<Self> {
        // Only these three tiers change our public output ceiling or default file count.
        let files: u32 = db.query_row(
            "SELECT count(*) FROM (SELECT 1 FROM file WHERE repo=? LIMIT 500)",
            [repo],
            |r| r.get(0),
        )?;
        Ok(Self::tier(files))
    }
    fn tier(files: u32) -> Self {
        match files {
            0..150 => Self {
                source: 13000,
                total: 19500,
                files: 4,
            },
            150..500 => Self {
                source: 18000,
                total: 25000,
                files: 5,
            },
            _ => Self {
                source: 24000,
                total: 25000,
                files: 8,
            },
        }
    }

    /// Keep a prefix of ranked nodes. Remove entire lower-ranked sections together with
    /// orphaned edges and unused cross-repo revision citations, never cut serialized JSON.
    pub(crate) fn fit(self, result: &mut Value) -> Result<()> {
        result["outputByteBudget"] = json!(self.total);
        while !fits(result, self.total) {
            result["truncated"] = json!(true);
            // Hints refer to displayed source. Drop the whole optional group before
            // trimming any body or its endpoint identity.
            if result
                .as_object_mut()
                .and_then(|v| v.remove("dynamicSites"))
                .is_some()
            {
                continue;
            }
            // Optional call witnesses never displace a ranked source body. Once
            // all groups are gone, pruning node entries cannot orphan a group.
            if let Some(groups) = result
                .get_mut("blastRadius")
                .and_then(|b| b.get_mut("groups"))
                .and_then(Value::as_array_mut)
            {
                if groups.pop().is_some() {
                    result["blastRadius"]["truncated"] = json!(true);
                    continue;
                }
            }
            // Keep the first three hits useful for reading. For lower-ranked hits
            // discard the body before discarding its identity and relationships.
            let nodes = result["nodes"]
                .as_array_mut()
                .context("missing explore nodes")?;
            if let Some(node) = nodes
                .iter_mut()
                .skip(3)
                .rev()
                .find(|n| n["code"]["text"].as_str().is_some_and(|s| !s.is_empty()))
            {
                let dropped = node["code"]["text"].as_str().map_or(0, str::len);
                node["code"] = json!({"available":false,"reason":"context byte budget"});
                discount_source(result, dropped);
                continue;
            }
            let removed = nodes.pop().context(
                "explore revision metadata exceeds the output byte budget; use a shorter repository/revision ID"
            )?;
            discount_source(result, removed["code"]["text"].as_str().map_or(0, str::len));
            let same = |key: &Value| key["repo"] == removed["repo"] && key["id"] == removed["id"];
            if let Some(edges) = result["edges"].as_array_mut() {
                edges.retain(|e| !same(&e["from"]) && !same(&e["to"]));
            }
            // Only repos with a retained node or the root itself need a citation.
            let keep: BTreeSet<_> = result["nodes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|n| n["repo"].as_str().map(str::to_owned))
                .chain(result["repo"].as_str().map(str::to_owned))
                .collect();
            if let Some(revisions) = result["revisions"].as_object_mut() {
                revisions.retain(|k, _| keep.contains(k));
            }
        }
        Ok(())
    }
}

fn discount_source(result: &mut Value, bytes: usize) {
    let previous = result["sourceBytes"].as_u64().unwrap_or_default();
    result["sourceBytes"] = json!(previous.saturating_sub(bytes as u64));
}

/// A stopped writer is enough to detect overflow without allocating a second copy.
/// Only serde_json::Value (infallible except for I/O) enters this path.
fn fits(result: &Value, limit: usize) -> bool {
    struct Remaining(usize);
    impl Write for Remaining {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self
                .0
                .checked_sub(bytes.len())
                .ok_or_else(|| io::Error::other("budget exhausted"))?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(Remaining(limit), result).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_tiers_and_actual_escaped_json_size() {
        for (f, n, t) in [
            (0, 4, 19500),
            (149, 4, 19500),
            (150, 5, 25000),
            (499, 5, 25000),
            (500, 8, 25000),
            (10000, 8, 25000),
        ] {
            let b = Budget::tier(f);
            assert_eq!((b.files, b.total), (n, t));
        }
        let v = json!({"text":"雪☀\"\n"});
        let n = serde_json::to_vec(&v).unwrap().len();
        assert!(fits(&v, n));
        assert!(!fits(&v, n - 1));
    }
    #[test]
    fn trim_preserves_first_body_and_closed_graph_with_matching_revisions() {
        let node =
            |repo: &str, id: &str, text: &str| json!({"repo":repo,"id":id,"code":{"text":text}});
        let key = |repo: &str, id: &str| json!({"repo":repo,"id":id});
        let (first, second, drop) = (
            node("one", "a", "a"),
            node("two", "b", "b"),
            node("dropped", "c", &"☃\n".repeat(9000)),
        );
        let retained_edge = json!({"from":key("one","a"),"to":key("two","b")});
        let mut v = json!({"nodes":[first.clone(),second.clone(),drop],"edges":[retained_edge.clone(),
            {"from":key("one","a"),"to":key("dropped","c")},{"from":key("dropped","c"),"to":key("two","b")}],
            "sourceBytes":36002,"repo":"one","revisions":{"one":"r1","two":"r2","dropped":"r3"}});
        Budget::tier(0).fit(&mut v).unwrap();
        assert_eq!(v["nodes"], json!([first, second]));
        assert_eq!(v["edges"], json!([retained_edge]));
        assert_eq!(v["revisions"], json!({"one":"r1","two":"r2"}));
        assert_eq!(v["sourceBytes"], 2);
        assert_eq!(v["truncated"], true);
        assert!(fits(&v, 19500));
        let mut too_big = json!({"nodes":[],"revision":"x".repeat(19501)});
        assert!(Budget::tier(0).fit(&mut too_big).is_err());
    }
}
