//! Graph-guided lexical occurrences, not semantic references or a call count.
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
mod navigation;
pub(crate) mod sql;
pub const PAGE: usize = 10;
pub const FILES: usize = 40;
pub const FILE_BYTES: usize = 256 * 1024;
const TOTAL_BYTES: usize = 4 * 1024 * 1024;
const LINE_BYTES: usize = 320;
const MAX_LINES: usize = 16384;
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Def {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub file_path: String,
    pub start_line: u32,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "state", content = "content", rename_all = "camelCase")]
pub enum Body {
    Stored(String),
    NotStored,
    Withheld,
    OverLimit,
}
/// All callbacks are bounded and refer to the same snapshot. No filesystem reads.
pub trait Reader {
    fn incomplete(&self) -> bool {
        false
    }
    fn exact(&mut self, q: &str) -> Result<Vec<Def>>;
    fn alternate(&mut self, q: &str) -> Result<Vec<Def>>;
    fn prefix(&mut self, q: &str) -> Result<Vec<Def>>;
    fn secondary_prefix(&mut self, q: &str) -> Result<Vec<Def>> {
        self.alternate(q)
    }
    fn incoming_paths(&mut self, defs: &[Def]) -> Result<(Vec<String>, bool)>;
    fn body(&mut self, path: &str, max: usize) -> Result<Body>;
}
fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}
fn matches_line(line: &str, s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() {
        return false;
    }
    if !(b[0].is_ascii_alphabetic() || b[0] == b'_') || !b.iter().copied().all(word) {
        return line.contains(s);
    }
    let text = line.as_bytes();
    line.match_indices(s).any(|(i, _)| {
        (i == 0 || !word(text[i - 1])) && (i + s.len() == text.len() || !word(text[i + s.len()]))
    })
}
pub fn find_match_lines(lines: &[&str], symbol: &str) -> Vec<usize> {
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| matches_line(l, symbol))
        .map(|(i, _)| i)
        .collect()
}
fn crop(s: &str, n: usize) -> &str {
    let mut b = s.len().min(n);
    while !s.is_char_boundary(b) {
        b -= 1
    }
    &s[..b]
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Block<'a> {
    start_line: usize,
    lines: Vec<&'a str>,
    match_lines: Vec<usize>,
}
pub fn snippets<'a>(lines: &[&'a str], indices: &[usize]) -> (Vec<Block<'a>>, bool) {
    let mut ranges: Vec<(usize, usize, Vec<usize>)> = Vec::new();
    let mut cut = false;
    for &m in indices {
        if m >= lines.len() {
            continue;
        }
        if let Some((a, e, h)) = ranges.last_mut() {
            if m <= a.saturating_add(9) {
                h.push(m + 1);
                *e = (*e).max((m + 4).min(*a + 9)).min(lines.len() - 1);
                continue;
            }
        }
        if ranges.len() >= 4 {
            cut = true;
            break;
        }
        let a = m
            .saturating_sub(5)
            .max(ranges.last().map_or(0, |r| r.1 + 1));
        ranges.push((a, (m + 4).min(a + 9).min(lines.len() - 1), vec![m + 1]));
    }
    let blocks = ranges
        .into_iter()
        .map(|(a, b, m)| Block {
            start_line: a + 1,
            lines: lines[a..=b]
                .iter()
                .map(|s| {
                    cut |= s.len() > LINE_BYTES;
                    crop(s, LINE_BYTES)
                })
                .collect(),
            match_lines: m,
        })
        .collect();
    (blocks, cut)
}
fn local_path(s: &str) -> bool {
    s.len() <= 4096
        && !s.is_empty()
        && !s.chars().any(|c| c.is_control() || c == '\\' || c == ':')
        && !s.split('/').any(|p| matches!(p, "" | "." | ".."))
}
fn valid_term(s: &str) -> bool {
    s.len() <= 256 && !s.chars().any(char::is_control)
}
fn definitions(reader: &mut impl Reader, q: &str) -> Result<(String, Vec<Def>, bool)> {
    let mut defs = reader.exact(q)?;
    if !defs.is_empty() || reader.incomplete() {
        return Ok((q.into(), defs, false));
    }
    let alts = reader.alternate(q)?;
    let names = alts
        .iter()
        .filter(|n| n.name.eq_ignore_ascii_case(q) && n.kind != "file" && n.kind != "import")
        .map(|n| &n.name)
        .collect::<BTreeSet<_>>();
    if names.len() == 1 && alts.len() <= 30 && !reader.incomplete() {
        let name = (*names.first().unwrap()).clone();
        defs = reader.exact(&name)?;
        return Ok((name, defs, false));
    }
    Ok((q.into(), vec![], names.len() > 1 || alts.len() > 30))
}
pub fn suggestions(reader: &mut impl Reader, q: &str) -> Result<Value> {
    let q = q.trim();
    ensure!(valid_term(q), "invalid symbol prefix");
    if q.is_empty() {
        return Ok(json!({"items":[],"truncated":false}));
    }
    let mut items = BTreeMap::<String, (BTreeSet<String>, BTreeSet<String>, bool)>::new();
    let mut cut = false;
    for primary in [true, false] {
        if !primary && items.len() >= 10 {
            break;
        }
        let rows = if primary {
            reader.prefix(q)?
        } else {
            reader.secondary_prefix(q)?
        };
        cut |= rows.len() > 30;
        for n in rows
            .into_iter()
            .take(30)
            .filter(|n| !matches!(n.kind.as_str(), "file" | "import"))
        {
            let entry = items.entry(n.name).or_default();
            entry.0.insert(n.kind);
            entry.1.insert(n.id);
            entry.2 |= primary;
        }
    }
    let mut items: Vec<_> = items.into_iter().collect();
    items.sort_by(|(a, x), (b, y)| {
        y.2.cmp(&x.2)
            .then(y.1.len().cmp(&x.1.len()))
            .then(a.len().cmp(&b.len()))
            .then(a.cmp(b))
    });
    cut |= items.len() > 10 || reader.incomplete();
    Ok(
        json!({"items":items.into_iter().take(10).map(|(name,(kinds,ids,_))|json!({"name":name,"kinds":kinds,"count":ids.len()})).collect::<Vec<_>>(),"truncated":cut}),
    )
}
pub fn viewer(reader: &mut impl Reader, path: &str, q: &str) -> Result<Value> {
    ensure!(
        local_path(path) && valid_term(q),
        "expected indexed relative path and single-line symbol"
    );
    let body = reader.body(path, 32 * 1024)?;
    let (content, lines, truncated, state) = match body {
        Body::Stored(s) => {
            let l = s.split('\n').take(MAX_LINES + 1).collect::<Vec<_>>();
            let large = l.len() > MAX_LINES;
            let ids = find_match_lines(&l[..l.len().min(MAX_LINES)], q);
            (
                Some(s),
                ids.into_iter().map(|v| v + 1).collect::<Vec<_>>(),
                large,
                "stored",
            )
        }
        Body::NotStored => (None, vec![], false, "notStored"),
        Body::Withheld => (None, vec![], false, "withheld"),
        Body::OverLimit => (None, vec![], true, "overLimit"),
    };
    Ok(
        json!({"path":path,"content":content,"matchLines":lines,"truncated":truncated,"sourceState":state}),
    )
}
pub fn uses(reader: &mut impl Reader, q: &str, offset: usize) -> Result<Value> {
    let q = q.trim();
    ensure!(
        !q.is_empty() && valid_term(q) && offset <= FILES,
        "invalid query or page offset"
    );
    let (name, mut defs, ambiguous_spelling) = definitions(reader, q)?;
    defs.retain(|d| !matches!(d.kind.as_str(), "import" | "file"));
    defs.sort_by(|a, b| {
        (&a.file_path, a.start_line, &a.id).cmp(&(&b.file_path, b.start_line, &b.id))
    });
    let mut partial = defs.len() > 8 || reader.incomplete();
    defs.truncate(32);
    let kinds = defs.iter().map(|n| &n.kind).collect::<BTreeSet<_>>();
    let definitions = defs
        .iter()
        .take(10)
        .map(|n| json!({"path":n.file_path,"line":n.start_line}))
        .collect::<Vec<_>>();
    let def_files = defs
        .iter()
        .map(|n| n.file_path.clone())
        .collect::<BTreeSet<_>>();
    let (incoming, capped) = reader.incoming_paths(&defs[..defs.len().min(8)])?;
    partial |= capped;
    let used = incoming
        .into_iter()
        .filter(|p| !def_files.contains(p))
        .collect::<BTreeSet<_>>();
    let paths = def_files.iter().chain(used.iter());
    partial |= paths.clone().count() > FILES;
    let mut scanned = 0;
    let mut total = 0;
    let mut files = Vec::new();
    let mut missing = Vec::new();
    let mut rest = TOTAL_BYTES;
    for path in paths.take(FILES) {
        let body = reader.body(path, rest.min(FILE_BYTES))?;
        let source = match body {
            Body::Stored(s) => s,
            body => {
                partial |= matches!(body, Body::OverLimit);
                let reason = match body {
                    Body::Withheld => "withheld",
                    Body::NotStored => "notStored",
                    Body::OverLimit => "overLimit",
                    Body::Stored(_) => unreachable!(),
                };
                missing.push(json!({"path":path,"sourceState":reason}));
                continue;
            }
        };
        ensure!(
            source.len() <= rest.min(FILE_BYTES),
            "source exceeds read budget"
        );
        rest -= source.len();
        scanned += 1;
        let mut lines = source.split('\n').take(MAX_LINES + 1).collect::<Vec<_>>();
        partial |= lines.len() > MAX_LINES;
        lines.truncate(MAX_LINES);
        let matches = find_match_lines(&lines, &name);
        if matches.is_empty() {
            continue;
        }
        let (blocks, clipped) = snippets(&lines, &matches);
        total += matches.len();
        files.push((def_files.contains(path),matches.len(),path,json!({"path":path,"isDefinition":def_files.contains(path),"occurrences":matches.len(),"blocks":blocks,"snippetsTruncated":clipped})));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(b.2)));
    let total_files = files.len();
    let mut v = json!({"symbol":name,"ambiguousSpelling":ambiguous_spelling,"ambiguousDefinitions":defs.len()>1,"kinds":kinds,"definitions":definitions,
        "files":files.into_iter().skip(offset).take(PAGE).map(|v|v.3).collect::<Vec<_>>(),"totalFiles":total_files,"totalOccurrences":total,"offset":offset,
        "sourceUnavailable":scanned==0&&!missing.is_empty(),"sourceDispositions":missing,"truncated":partial,"meaning":"matching lines in bounded graph-related files; not exhaustive references or executions"});
    if name != q {
        v["resolvedFrom"] = json!(q);
    }
    Ok(v)
}

/// Bound the complete serialized UTF-8 envelope, including escaping, file paths,
/// provenance and revision. Never silently omit a result file to make a page fit.
pub(crate) fn fit(view: &mut Value) -> Result<()> {
    const CAP: usize = 256 * 1024;
    view["outputByteBudget"] = json!(CAP);
    if serde_json::to_vec(view)?.len() <= CAP {
        return Ok(());
    }
    view["truncated"] = true.into();
    if let Some(files) = view["files"].as_array_mut() {
        for file in files.iter_mut() {
            file["blocks"] = json!([]);
            file["snippetsTruncated"] = true.into()
        }
    }
    if view.get("content").is_some() {
        view["content"] = Value::Null;
        view["matchLines"] = json!([]);
        view["sourceState"] = "overLimit".into()
    }
    ensure!(
        serde_json::to_vec(view)?.len() <= CAP,
        "symbol occurrence output exceeds byte limit"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GraphFile, Node, Snapshot, Store};
    fn archive(count: usize) -> Store {
        let mut s = Store::memory().unwrap();
        let mut nodes = Vec::new();
        for i in 0..=count {
            let kind = if i < count { "import" } else { "function" };
            nodes.push(Node {
                id: format!("n{i:03}"),
                kind: kind.into(),
                name: "marker".into(),
                qualified_name: "marker".into(),
                file_path: "a.ts".into(),
                language: "typescript".into(),
                start_line: 1,
                end_line: 1,
                ..Node::default()
            });
        }
        let file = GraphFile {
            path: "a.ts".into(),
            content_hash: "hash".into(),
            language: "typescript".into(),
            source: Some("export function marker(){}".into()),
            nodes,
            ..GraphFile::default()
        };
        s.replace(&Snapshot {
            repo: "r".into(),
            revision: "one".into(),
            files: vec![file],
        })
        .unwrap();
        s
    }
    #[test]
    fn imports_cannot_hide_a_definition_behind_a_false_complete_result() {
        for n in [36, 300] {
            let store = archive(n);
            let result = store
                .query(Some("r"), "symbol_uses", &json!({"query":"marker"}))
                .unwrap();
            if n == 36 {
                assert_eq!(result["definitions"], json!([{"path":"a.ts","line":1}]));
                assert_eq!(result["truncated"], false);
            } else {
                assert!(
                    result["truncated"] == true
                        || !result["definitions"].as_array().unwrap().is_empty()
                );
            }
            assert_eq!(
                result,
                store
                    .query(
                        Some("r"),
                        "symbol_uses",
                        &json!({"query":"marker","atRevision":"one"})
                    )
                    .unwrap()
            );
        }
    }
    #[test]
    fn filename_and_symbol_are_not_checkout_instructions() {
        let store = archive(0);
        for args in [
            json!({"query":"x","file":"C:/a.ts"}),
            json!({"query":"x","file":"src/../z"}),
            json!({"query":"x","offset":41}),
            json!({"query":"x","suggest":true,"file":"a.ts"}),
            json!({"query":"x","atRevision":"two"}),
            json!({"query":"x\ny"}),
        ] {
            assert!(store.query(Some("r"), "symbol_uses", &args).is_err());
        }
        assert_eq!(
            store
                .query(
                    Some("r"),
                    "symbol_uses",
                    &json!({"query":"token","file":"secrets.yml"})
                )
                .unwrap()["sourceState"],
            "withheld"
        );
    }
    #[test]
    fn block_limits_include_escaped_rows_and_real_line_numbers() {
        let lines = ["pre", "use(🚀);", "use(🚀);", "useful(🚀)"];
        let hits = find_match_lines(&lines, "use");
        assert_eq!(hits, [1, 2]);
        let (blocks, cut) = snippets(&lines, &hits);
        assert!(!cut);
        assert_eq!(blocks[0].match_lines, [2, 3]);
        let hostile = "\u{1} ".repeat(100_000);
        let mut v = json!({"files":[{"blocks":[{"lines":[hostile]}]}]});
        fit(&mut v).unwrap();
        assert_eq!(v["files"][0]["blocks"], json!([]));
        assert_eq!(v["truncated"], true);
        let mut v = json!({"content":hostile,"matchLines":[1]});
        fit(&mut v).unwrap();
        assert_eq!(v["sourceState"], "overLimit");
        let mut bad = json!({"revision":hostile});
        assert!(fit(&mut bad).is_err());
    }

    // Source and recorded calls mirror the existing public dictFind fixture.
    // These are explicit graph facts for the reader, not extraction or runtime
    // assertions. The real Store writer/SQLite query path is exercised below.
    fn lexical_file(path: &str, name: &str, body: String, calls: usize) -> GraphFile {
        use sha2::{Digest, Sha256};
        let id = format!("{path}::{name}");
        let start = if calls == 0 { 1 } else { 2 };
        let end = if calls == 0 { 1 } else { calls as u32 + 3 };
        GraphFile {
            path: path.into(),
            language: "typescript".into(),
            content_hash: format!("{:x}", Sha256::digest(body.as_bytes())),
            nodes: vec![Node {
                id: id.clone(),
                kind: "function".into(),
                name: name.into(),
                qualified_name: name.into(),
                file_path: path.into(),
                language: "typescript".into(),
                start_line: start,
                end_line: end,
                ..Default::default()
            }],
            edges: (0..calls)
                .map(|i| crate::Edge {
                    source: id.clone(),
                    target: "dict.ts::dictFind".into(),
                    kind: "calls".into(),
                    line: Some(i as u32 + 3),
                    column: Some(2),
                    provenance: "tree-sitter".into(),
                    ..Default::default()
                })
                .collect(),
            source: Some(body),
            ..Default::default()
        }
    }

    fn lexical_graph() -> Snapshot {
        let mut files = vec![lexical_file(
            "dict.ts",
            "dictFind",
            "export function dictFind(x:number) { return x+1; }\n\
// dictFindByHash must not match\n\
// <b>dictFind</b> is a lexical mention only\n"
                .into(),
            0,
        )];
        for i in 0..15 {
            let name = format!("entry{i}");
            let calls = 16 - i;
            let source = format!(
                "import {{dictFind}} from './dict';\nexport function {name}() {{\n{}}}\n",
                "  dictFind(1);\n".repeat(calls)
            );
            files.push(lexical_file(&format!("u{i:02}.ts"), &name, source, calls));
        }
        files.push(lexical_file(
            "other.ts",
            "decoy",
            "export function decoy() {}\n// dictFind is not graph-related\n".into(),
            0,
        ));
        Snapshot {
            repo: "r".into(),
            revision: "lexical-one".into(),
            files,
        }
    }

    #[test]
    fn lexical_pages_are_disjoint_revision_bound_and_count_matching_lines() {
        let mut store = Store::memory().unwrap();
        let mut graph = lexical_graph();
        store.replace(&graph).unwrap();
        let page1 = store
            .query(Some("r"), "symbol_uses", &json!({"query":"dictFind"}))
            .unwrap();
        let page2 = store
            .query(
                Some("r"),
                "symbol_uses",
                &json!({"query":"dictFind","offset":10,"atRevision":"lexical-one"}),
            )
            .unwrap();
        assert_eq!(page1["definitions"], json!([{"path":"dict.ts","line":1}]));
        assert_eq!(page1["files"][0]["occurrences"], 2);
        assert_eq!(
            page1["files"][0]["blocks"][0]["matchLines"],
            json!([1, 3])
        );
        assert_eq!(page1["files"][0]["isDefinition"], true);
        assert_eq!(page1["files"][1]["occurrences"], 17);
        let paths = |page: &Value| {
            page["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|file| file["path"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let expected = ["dict.ts".to_owned()]
            .into_iter()
            .chain((0..15).map(|i| format!("u{i:02}.ts")))
            .collect::<Vec<_>>();
        assert_eq!(paths(&page1), expected[..10]);
        assert_eq!(paths(&page2), expected[10..]);
        for page in [&page1, &page2] {
            assert_eq!(page["revision"], "lexical-one");
            assert_eq!(page["totalFiles"], 16);
            assert_eq!(page["totalOccurrences"], 152);
            assert_eq!(page["truncated"], false);
            assert_eq!(page["sourceUnavailable"], false);
            assert!(serde_json::to_vec(page).unwrap().len() <= 256 * 1024);
        }
        assert_eq!(page1["offset"], 0);
        assert_eq!(page2["offset"], 10);
        assert_eq!(
            store
                .query(Some("r"), "symbol_uses", &json!({"query":"dictFind"}))
                .unwrap(),
            page1
        );
        // Changed retained content is deliberately republished as a new
        // snapshot. An old second-page pin is never silently relabelled.
        graph.files[0] = lexical_file(
            "dict.ts",
            "dictFind",
            "export function dictFind(x:number) { return x+2; }\n".into(),
            0,
        );
        graph.revision = "lexical-two".into();
        store.replace(&graph).unwrap();
        assert!(store
            .query(
                Some("r"),
                "symbol_uses",
                &json!({"query":"dictFind","offset":10,"atRevision":"lexical-one"}),
            )
            .unwrap_err()
            .to_string()
            .contains("snapshot revision changed"));
        let fresh = store
            .query(Some("r"), "symbol_uses", &json!({"query":"dictFind"}))
            .unwrap();
        assert_eq!(fresh["revision"], "lexical-two");
        assert_eq!(fresh["totalOccurrences"], 151);
        assert_eq!(paths(&fresh), expected[..10]);
    }

    #[test]
    fn lexical_sources_and_case_ambiguity_have_distinct_dispositions() {
        let mut store = Store::memory().unwrap();
        let mut graph = lexical_graph();
        graph.files.push(lexical_file(
            "large.ts",
            "big",
            format!(
                "import {{dictFind}} from './dict';\nexport function big() {{\n  dictFind(1);\n}}\n//{}",
                "a".repeat(263_000)
            ),
            1,
        ));
        store.replace(&graph).unwrap();
        let read = |s: &Store, args| s.query(Some("r"), "symbol_uses", &args).unwrap();
        let bounded = read(&store, json!({"query":"dictFind"}));
        assert_eq!(bounded["totalFiles"], 16);
        assert_eq!(bounded["totalOccurrences"], 152);
        assert_eq!(bounded["truncated"], true);
        assert_eq!(
            bounded["sourceDispositions"],
            json!([{"path":"large.ts","sourceState":"overLimit"}])
        );
        assert_eq!(
            read(&store, json!({"query":"dictFind","file":"large.ts"}))["sourceState"],
            "overLimit"
        );
        let fallback = read(&store, json!({"query":"dictfind"}));
        assert_eq!(fallback["resolvedFrom"], "dictfind");
        assert_eq!(fallback["symbol"], "dictFind");
        let suggest = read(&store, json!({"query":"dictF","suggest":true}));
        assert_eq!(suggest["items"][0]["name"], "dictFind");
        graph.files.push(lexical_file(
            "twin.ts",
            "DictFind",
            "export function DictFind() {}\n".into(),
            0,
        ));
        graph.revision = "lexical-twin".into();
        store.replace(&graph).unwrap();
        let ambiguous = read(&store, json!({"query":"dictfind"}));
        assert_eq!(ambiguous["ambiguousSpelling"], true);
        assert_eq!(ambiguous["definitions"], json!([]));
        assert_eq!(ambiguous["files"], json!([]));
        assert_eq!(ambiguous["sourceUnavailable"], false);
        assert_eq!(
            read(&store, json!({"query":"dictFind"}))["definitions"],
            json!([{"path":"dict.ts","line":1}])
        );
        for file in &mut graph.files {
            file.source = None;
        }
        graph.revision = "lexical-no-retention".into();
        store.replace(&graph).unwrap();
        let missing = read(&store, json!({"query":"dictFind"}));
        assert_eq!(missing["sourceUnavailable"], true);
        assert_eq!(missing["files"], json!([]));
        assert_eq!(missing["totalOccurrences"], 0);
        assert_eq!(missing["truncated"], false);
        let dispositions = missing["sourceDispositions"].as_array().unwrap();
        assert_eq!(dispositions.len(), 17);
        assert!(dispositions.iter().all(|d| d["sourceState"] == "notStored"));
        assert_eq!(
            read(&store, json!({"query":"dictFind","file":"dict.ts"}))["content"],
            Value::Null
        );
        assert_eq!(
            read(&store, json!({"query":"unknown"}))["sourceUnavailable"],
            false
        );
    }
}
