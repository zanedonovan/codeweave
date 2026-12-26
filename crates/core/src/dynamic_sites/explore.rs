use super::{ident, scan_owned};
use crate::{
    graph::{walk, Key},
    Node,
};
use anyhow::Result;
use rusqlite::Connection;
use serde_json::{json, Value};
fn byte(s: &str, n: u32) -> Option<usize> {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units == n {
            return Some(i);
        }
        units += c.len_utf16() as u32
    }
    (units == n).then_some(s.len())
}
#[derive(Clone, Copy)]
enum Origin<'a> {
    Indexed,
    Verified(&'a str),
}

fn body(n: &Node, code: &Value, origin: Origin<'_>) -> Option<String> {
    let source_matches = match origin {
        Origin::Indexed => code["origin"] == "indexedSnapshot",
        Origin::Verified(_) => {
            code["origin"] == "verifiedCheckout"
                && code["checkoutEvidence"] == "matched"
                && code["withheld"] != true
        }
    };
    if code["available"] != true
        || code["byteTruncated"] != false
        || !source_matches
        || code["startLine"] != n.start_line
        || code["endLine"] != n.end_line
    {
        return None;
    }
    let mut out = String::new();
    let mut end = 0;
    for (i, line) in code["text"].as_str()?.lines().enumerate() {
        let row = n.start_line.checked_add(i as u32)?;
        let (num, line) = line.split_once('\t')?;
        if num.parse::<u32>().ok() != Some(row) || row > n.end_line {
            return None;
        }
        let a = if i == 0 {
            byte(line, n.start_column)?
        } else {
            0
        };
        let z = if row == n.end_line {
            byte(line, n.end_column)?
        } else {
            line.len()
        };
        if i != 0 {
            out.push('\n')
        }
        out.push_str(line.get(a..z)?);
        end = row;
    }
    (end == n.end_line).then_some(out)
}
// The new profile must match a displayed primary item to the exact immutable
// ranked node, not merely a similarly named adjacent result.
fn verified_item<'a>(items: &'a [Value], repo: &str, n: &Node) -> Option<&'a Value> {
    if !crate::display_source_allowed(&n.file_path, &n.language) {
        return None;
    }
    let mut candidates = items.iter().filter(|x| x["id"] == n.id && x["repo"] == repo);
    let item = candidates.next()?;
    (candidates.next().is_none()
        && item["name"] == n.name
        && item["filePath"] == n.file_path
        && item["kind"] == n.kind
        && item["language"] == n.language
        && item["startLine"] == n.start_line
        && item["endLine"] == n.end_line)
        .then_some(item)
}

pub(crate) fn reports(
    db: &Connection,
    repo: &str,
    items: &[Value],
    hits: &[Node],
    words: &[&str],
) -> Result<Vec<Value>> {
    reports_from(db, repo, items, hits, words, Origin::Indexed)
}

pub(crate) fn reports_verified(
    db: &Connection,
    repo: &str,
    revision: &str,
    items: &[Value],
    hits: &[Node],
    words: &[&str],
) -> Result<Vec<Value>> {
    reports_from(db, repo, items, hits, words, Origin::Verified(revision))
}

fn reports_from(
    db: &Connection,
    repo: &str,
    items: &[Value],
    hits: &[Node],
    words: &[&str],
    origin: Origin<'_>,
) -> Result<Vec<Value>> {
    if words.len() != 2 || words[0] == words[1] || !words.iter().all(|w| ident(w)) {
        return Ok(vec![]);
    }
    let mut named = vec![];
    for w in words {
        let mut xs = hits
            .iter()
            .filter(|n| n.name == **w && matches!(n.kind.as_str(), "function" | "method"));
        if let Some(n) = xs.next() {
            if xs.next().is_some() {
                return Ok(vec![]);
            }
            named.push(n)
        }
    }
    // Verify actual uniqueness in this repository; ranked result truncation can hide a namesake.
    for w in words {
        let count:i64=db.query_row("SELECT count(*) FROM (SELECT id FROM node WHERE repo=?1 AND name=?2 AND kind IN ('function','method') LIMIT 2)",(repo,*w),|r|r.get(0))?;
        let visible = named.iter().filter(|n| n.name == **w).count();
        if count > 1 || count as usize != visible {
            return Ok(vec![]);
        }
    }
    if let [a, b] = named.as_slice() {
        for (from, to) in [(a, b), (b, a)] {
            let k = Key::of(repo, &from.id);
            let w = walk(db, &k, from, false, false, 6, 36)?;
            if w.truncated
                || w.nodes.contains_key(&Key::of(repo, &to.id))
                || w.nodes.values().any(|(_, d)| *d >= 6)
            {
                return Ok(vec![]);
            }
        }
    }
    let mut out = vec![];
    for n in &named {
        let item = match origin {
            Origin::Indexed => items.iter().find(|x| x["id"] == n.id && x["repo"] == repo),
            Origin::Verified(_) => verified_item(items, repo, n),
        };
        let Some(item) = item else { continue };
        let Some(src) = body(n, &item["code"], origin) else {
            continue;
        };
        for h in scan_owned(&n.language, &src, n.start_line, Some(&n.name)) {
            let Some(column) = h.column.checked_add(if h.line == n.start_line {
                n.start_column
            } else {
                0
            }) else {
                continue;
            };
            let mut v = json!({"repo":repo,"ownerId":n.id,"filePath":n.file_path,"line":h.line,"column":column,"form":h.form,"moreSites":h.more_sites,"evidence":"source syntax only; not a call edge"});
            if let Origin::Verified(revision) = origin {
                v["sourceOrigin"] = json!("verifiedCheckout");
                v["checkoutEvidence"] = json!("matched");
                v["revision"] = json!(revision);
            }
            if let Some(key) = h.key {
                v["key"] = json!(key);
                v["keyBasis"] = json!(h.key_basis);
                let labels: Vec<_> = named
                    .iter()
                    .filter(|m| {
                        m.id != n.id && m.name.to_ascii_lowercase().contains(&key.to_ascii_lowercase())
                            && match origin {
                                Origin::Indexed => true,
                                Origin::Verified(_) => verified_item(items, repo, m)
                                    .and_then(|peer| body(m, &peer["code"], origin))
                                    .is_some(),
                            }
                    })
                    .map(|m| json!({"id":m.id,"filePath":m.file_path,"name":m.name,"basis":"named in query; lexical match only"}))
                    .collect();
                if !labels.is_empty() {
                    v["lexicalSuggestions"] = json!(labels)
                }
            }
            out.push(v);
            if out.len() >= 4 {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_body_requires_matched_complete_exact_utf16_span() {
        let n = Node {
            start_line: 2,
            end_line: 3,
            start_column: 2,
            end_column: 4,
            ..Default::default()
        };
        let code = json!({"available":true,"origin":"verifiedCheckout","checkoutEvidence":"matched",
            "byteTruncated":false,"startLine":2,"endLine":3,"text":"2\t🍏def\n3\tend! trailing\n"});
        assert_eq!(body(&n, &code, Origin::Verified("r1")).as_deref(), Some("def\nend!"));
        assert!(body(&n, &code, Origin::Indexed).is_none());
        for (field, value) in [
            ("origin", json!("indexedSnapshot")),
            ("checkoutEvidence", json!("drifted")),
            ("byteTruncated", json!(true)),
            ("withheld", json!(true)),
            ("endLine", json!(2)),
            ("text", json!("2\t🍏def\n4\tend! trailing\n")),
        ] {
            let mut bad = code.clone();
            bad[field] = value;
            assert!(body(&n, &bad, Origin::Verified("r1")).is_none(), "{field}");
        }
        let mut bad = n;
        bad.start_column = 1;
        assert!(body(&bad, &code, Origin::Verified("r1")).is_none());
    }

    #[test]
    fn clips_in_utf16_never_split_surrogate_pair_or_misstate_end() {
        assert_eq!(byte("🍏x", 0), Some(0));
        assert_eq!(byte("🍏x", 1), None);
        assert_eq!(byte("🍏x", 2), Some(4));
        assert_eq!(byte("🍏x", 3), Some(5));
        assert_eq!(byte("🍏x", 4), None);
    }
}
