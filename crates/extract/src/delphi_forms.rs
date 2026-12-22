// Port of SpannerCG's DfmExtractor (MIT, Copyright 2026 Google LLC).
//! Text DFM/FMX uses its own line language, not the Pascal syntax grammar.
use cg_core::{Edge, GraphFile, Node, Reference};
use cg_kernel::node_id;
use regex::Regex;
use serde_json::json;
use std::path::Path;
use std::sync::LazyLock;

static OBJECT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:object|inherited|inline)\s+([A-Za-z0-9_]+)\s*:\s*([A-Za-z0-9_]+)").unwrap()
});
static EVENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*On[A-Za-z0-9_]+\s*=\s*([A-Za-z0-9_]+)\s*$").unwrap());
static MULTI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"=\s*([(<])\s*$").unwrap());

pub(super) fn matches(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|v| v.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dfm") || ext.eq_ignore_ascii_case("fmx"))
}
pub(super) fn parse(path: &str, src: &str) -> GraphFile {
    let file_id = node_id(path, "file", path, 1);
    let mut result = GraphFile {
        path: path.into(),
        language: "pascal".into(),
        ..Default::default()
    };
    let mut stack = vec![file_id.clone()];
    let file = Node {
        id: file_id,
        kind: "file".into(),
        name: path.rsplit('/').next().unwrap_or(path).into(),
        qualified_name: path.into(),
        file_path: path.into(),
        language: "pascal".into(),
        start_line: 1,
        metadata: json!({}),
        ..Default::default()
    };
    result.nodes.push(file);
    let mut multi = None;
    for (i, s) in src.split('\n').enumerate() {
        let line = i as u32 + 1;
        let width = s.encode_utf16().count() as u32;
        result.nodes[0].end_line = line;
        result.nodes[0].end_column = width;
        if let Some(end) = multi {
            if s.trim_end().ends_with(end) {
                multi = None
            }
            continue;
        }
        if let Some(cap) = MULTI.captures(s) {
            multi = Some(if &cap[1] == "(" { ')' } else { '>' });
            continue;
        }
        if let Some(cap) = OBJECT.captures(s) {
            let id = node_id(path, "component", &cap[1], line);
            result.nodes.push(Node {
                id: id.clone(),
                kind: "component".into(),
                name: cap[1].into(),
                qualified_name: format!("{path}#{}", &cap[1]),
                file_path: path.into(),
                language: "pascal".into(),
                start_line: line,
                end_line: line,
                end_column: width,
                signature: Some(cap[2].into()),
                metadata: json!({}),
                ..Default::default()
            });
            result.edges.push(Edge {
                source: stack.last().unwrap().clone(),
                target: id.clone(),
                kind: "contains".into(),
                provenance: "tree-sitter".into(),
                ..Default::default()
            });
            stack.push(id);
        } else if let Some(cap) = EVENT.captures(s) {
            result.references.push(Reference {
                from_node_id: stack.last().unwrap().clone(),
                reference_name: cap[1].into(),
                reference_kind: "references".into(),
                line,
                ..Default::default()
            });
        } else if s.trim() == "end" && stack.len() > 1 {
            stack.pop();
        }
    }
    result
}
