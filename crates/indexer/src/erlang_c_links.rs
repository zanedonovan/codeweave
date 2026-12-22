// MIT, adapted from the pinned SpannerCG behaviour and function-pointer synthesis.
//! Conservative static cross-file synthesis. Scans are local to the already
//! authorized indexed corpus; no global symbol fallback or external I/O.
//! Edges use the original's `registeredAt` (which points to the call site,
//! **not** to the registration). The explicit `dispatchAt` alias is preferred.
//! Erlang requires a unique callback Behaviour/arity and unambiguous,
//! explicitly implementing module identity. C support is limited to
//! named structs with directly-declared pointer fields, same-TU static
//! registrations and a receiver whose parameter type is known and unshadowed.
mod c_tables;
mod erlang;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
#[derive(Default)]
pub(crate) struct Bridge {
    erlang: erlang::Behaviours,
    c_edges: BTreeMap<String, Vec<Edge>>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, g: &GraphFile, source: &str) {
        if !matches!(g.language.as_str(), "erlang" | "c" | "cpp") {
            return;
        }
        let Some(grammar) = cg_kernel::grammar_for(&g.language) else {
            return;
        };
        let mut parser = Parser::new();
        if parser.set_language(&grammar).is_err() {
            return;
        }
        let Some(tree) = parser.parse(source, None) else {
            return;
        };
        if tree.root_node().has_error() {
            return;
        }
        if g.language == "erlang" {
            self.erlang.scan(g, source, tree.root_node())
        } else if let Some(edges) = c_tables::edges(g, source, tree.root_node()) {
            self.c_edges.insert(g.path.clone(), edges);
        }
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut links = self.erlang.apply(covered);
        for (path, edges) in self.c_edges {
            if !covered.contains(path.as_str()) {
                links.entry(path).or_default().extend(edges)
            }
        }
        links
    }
}
fn children(n: Node) -> Vec<Node> {
    let mut c = n.walk();
    n.named_children(&mut c).collect()
}
fn field<'a>(n: Node<'a>, f: &str) -> Option<Node<'a>> {
    n.child_by_field_name(f)
}
fn text<'a>(s: &'a str, n: Node) -> &'a str {
    &s[n.byte_range()]
}
fn find<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    children(n).into_iter().find(|c| c.kind() == k)
}
/// Limit new walkers even when graph bytes are reused from the content cache.
fn traverse<'a>(root: Node<'a>, mut visit: impl FnMut(Node<'a>)) {
    let mut c = root.walk();
    let mut count = 0;
    loop {
        count += 1;
        if count > 1_000_000 || c.depth() > 96 {
            return;
        }
        visit(c.node());
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return;
            }
        }
    }
}
fn position(n: Node, source: &str) -> (u32, u32) {
    let p = n.start_position();
    let at = n.start_byte();
    let start = source[..at].rfind('\n').map_or(0, |x| x + 1);
    (
        p.row as u32 + 1,
        source[start..at].encode_utf16().count() as u32,
    )
}
