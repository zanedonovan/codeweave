//! Same-file proof of an indirect framework/virtual dispatch; no runtime execution.
mod dart;
mod java;
use cg_core::{Edge, GraphFile, Node as Row};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn all(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(children(n));
        Some(n)
    })
}
fn text<'a>(n: Node<'_>, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn child<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    children(n).find(|v| v.kind() == k)
}
fn row<'a>(g: &'a GraphFile, kind: &str, name: &str, start: Node, end: Node) -> Option<&'a Row> {
    let mut rs = g.nodes.iter().filter(|r| {
        r.kind == kind
            && r.name == name
            && r.start_line == start.start_position().row as u32 + 1
            && r.end_line == end.end_position().row as u32 + 1
    });
    let r = rs.next()?;
    rs.next().is_none().then_some(r)
}
fn add(
    out: &mut Vec<Edge>,
    from: &Row,
    to: &Row,
    anchor: Node,
    s: &str,
    metadata: serde_json::Value,
) {
    let pos = anchor.start_position();
    let b = anchor.start_byte();
    if from.id != to.id {
        out.push(Edge {
            source: from.id.clone(),
            target: to.id.clone(),
            kind: "calls".into(),
            line: Some(pos.row as u32 + 1),
            column: Some(s[b - pos.column..b].encode_utf16().count() as u32),
            provenance: "heuristic".into(),
            metadata,
            ..Default::default()
        });
    }
}
#[derive(Default)]
pub(crate) struct Bridge {
    edges: BTreeMap<String, Vec<Edge>>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, g: &GraphFile, s: &str) {
        let adapter: fn(Node, &str, &GraphFile) -> Vec<Edge> = match g.language.as_str() {
            "dart" if s.contains("setState") && s.contains("package:flutter/") => dart::scan,
            "java" if s.contains("new") && s.contains("Override") => java::scan,
            _ => return,
        };
        let mut p = Parser::new();
        let Some(lang) = cg_kernel::grammar_for(&g.language) else {
            return;
        };
        if p.set_language(&lang).is_err() {
            return;
        }
        let Some(tree) = p.parse(s, None).filter(|t| !t.root_node().has_error()) else {
            return;
        };
        let edges = adapter(tree.root_node(), s, g);
        if !edges.is_empty() {
            self.edges.insert(g.path.clone(), edges);
        }
    }
    pub(crate) fn apply(mut self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        self.edges.retain(|p, _| !covered.contains(p.as_str()));
        self.edges
    }
}
