//! Evidence-limited dynamic-dispatch candidates. A same-named unrelated class is never a binding.
use cg_core::{Edge, GraphFile, Node as GraphNode};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
mod collections;
mod objects;

#[derive(Default)]
pub(crate) struct Bridge {
    objects: objects::Objects,
    collections: collections::Collections,
}
impl Bridge {
    pub(crate) fn scan(&mut self, file: &GraphFile, src: &str) {
        let lang = file.language.as_str();
        if matches!(lang, "typescript" | "tsx" | "javascript" | "jsx") {
            self.objects.paths.insert(file.path.clone());
            if !file.nodes.iter().any(|n| n.kind == "class") {
                return;
            }
        } else if !matches!(lang, "swift" | "kotlin") {
            return;
        }
        if !file.nodes.iter().any(|n| n.kind == "class") {
            return;
        }
        let Some(grammar) = cg_kernel::grammar_for(lang) else {
            return;
        };
        let mut parser = Parser::new();
        if parser.set_language(&grammar).is_err() {
            return;
        }
        let Some(tree) = parser.parse(src, None) else {
            return;
        };
        if matches!(lang, "swift" | "kotlin") {
            self.collections.scan(file, src, tree.root_node())
        } else {
            self.objects.scan(file, src, tree.root_node())
        }
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::new();
        self.objects.apply(covered, &mut out);
        self.collections.apply(covered, &mut out);
        out
    }
}
fn text<'s>(n: Node, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn first<'a>(n: Node<'a>, kind: &str) -> Option<Node<'a>> {
    children(n).find(|s| s.kind() == kind)
}
fn field<'a>(n: Node<'a>, name: &str) -> Option<Node<'a>> {
    n.child_by_field_name(name)
}
fn ident(n: Node<'_>, src: &str) -> bool {
    matches!(
        n.kind(),
        "identifier" | "property_identifier" | "simple_identifier" | "type_identifier"
    ) && crate::resolution::ident(text(n, src))
}
fn point(n: Node, src: &str) -> (u32, u32) {
    let p = n.start_position();
    let before = &src[..n.start_byte()];
    let col = before
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .encode_utf16()
        .count();
    (p.row as u32 + 1, col as u32)
}
fn method<'a>(file: &'a GraphFile, owner: &str, name: &str, line: u32) -> Option<&'a GraphNode> {
    let q = format!("{owner}::{name}");
    let mut m = file.nodes.iter().filter(|n| {
        n.kind == "method" && n.qualified_name == q && n.start_line <= line && n.end_line >= line
    });
    let found = m.next()?;
    m.next().is_none().then_some(found)
}
fn visit(n: Node, mut f: impl FnMut(Node)) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        f(n);
        stack.extend(children(n));
    }
}
fn emit(
    out: &mut BTreeMap<String, Vec<Edge>>,
    path: &str,
    id: &str,
    to: &str,
    at: (u32, u32),
    meta: serde_json::Value,
) {
    out.entry(path.into()).or_default().push(Edge {
        source: id.into(),
        target: to.into(),
        kind: "calls".into(),
        line: Some(at.0),
        column: Some(at.1),
        provenance: "heuristic".into(),
        metadata: meta,
    });
}
