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
fn body(n: &Node, code: &Value) -> Option<String> {
    if code["available"] != true
        || code["byteTruncated"] != false
        || code["origin"] != "indexedSnapshot"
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
pub(crate) fn reports(
    db: &Connection,
    repo: &str,
    items: &[Value],
    hits: &[Node],
    words: &[&str],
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
        let Some(item) = items.iter().find(|x| x["id"] == n.id && x["repo"] == repo) else {
            continue;
        };
        let Some(src) = body(n, &item["code"]) else {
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
            if let Some(key) = h.key {
                v["key"] = json!(key);
                v["keyBasis"] = json!(h.key_basis);
                let labels:Vec<_>=named.iter().filter(|m|m.id!=n.id&&m.name.to_ascii_lowercase().contains(&key.to_ascii_lowercase())).map(|m|json!({"id":m.id,"filePath":m.file_path,"name":m.name,"basis":"named in query; lexical match only"})).collect();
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
    fn clips_in_utf16_never_split_surrogate_pair_or_misstate_end() {
        assert_eq!(byte("🍏x", 0), Some(0));
        assert_eq!(byte("🍏x", 1), None);
        assert_eq!(byte("🍏x", 2), Some(4));
        assert_eq!(byte("🍏x", 3), Some(5));
        assert_eq!(byte("🍏x", 4), None);
    }
}
