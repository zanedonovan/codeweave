//! Shared source-coordinate and identity checks for bounded factory-chain resolvers.
use cg_core::{Edge, GraphFile, Reference};
use std::collections::BTreeMap;
use tree_sitter::{Node, Tree};
pub fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
pub fn text<'s>(n: Node, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
pub fn atom<'s>(n: Node, k: &str, s: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(k)?, s))
}
pub fn exact_one<T>(mut xs: impl Iterator<Item = T>) -> Option<T> {
    let a = xs.next()?;
    xs.next().is_none().then_some(a)
}
pub fn tree(lang: &str, s: &str) -> Option<Tree> {
    let mut p = tree_sitter::Parser::new();
    p.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
    p.parse(s, None).filter(|t| !t.root_node().has_error())
}
pub struct Sites<'g> {
    anchors: BTreeMap<(usize, &'g str), Vec<&'g cg_core::Node>>,
}
impl<'g> Sites<'g> {
    pub fn new(f: &'g GraphFile, s: &str) -> Self {
        let mut anchors = BTreeMap::<_, Vec<_>>::new();
        for (i, b) in crate::lexical::positioned_offsets(
            s,
            f.nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| n.kind != "file")
                .map(|(i, n)| (i, n.start_line, n.start_column)),
        ) {
            let n = &f.nodes[i];
            anchors.entry((b, n.name.as_str())).or_default().push(n);
        }
        Self { anchors }
    }
    pub fn id(&self, n: Node, s: &str) -> Option<&'g str> {
        let [g] = self
            .anchors
            .get(&(n.start_byte(), atom(n, "name", s)?))?
            .as_slice()
        else {
            return None;
        };
        Some(&g.id)
    }
    pub fn chains<'t>(
        &self,
        f: &'g GraphFile,
        s: &str,
        root: Node<'t>,
        call: &str,
        emit: impl FnMut(Node<'t>, &'g Reference),
    ) {
        self.calls(f, s, root, call, true, emit);
    }
    pub fn calls<'t>(
        &self,
        f: &'g GraphFile,
        s: &str,
        root: Node<'t>,
        call: &str,
        chained: bool,
        mut emit: impl FnMut(Node<'t>, &'g Reference),
    ) {
        for (i, pos) in crate::lexical::reference_positions(
            s,
            f.references.iter().enumerate().filter(|(_, r)| {
                r.reference_kind == "calls"
                    && r.reference_name.contains('.')
                    && r.reference_name.contains("().") == chained
            }),
        ) {
            let r = &f.references[i];
            let mut node = root.descendant_for_byte_range(pos, pos + 1);
            while let Some(n) = node {
                if n.start_byte() != pos {
                    break;
                }
                if n.kind() == call {
                    emit(n, r);
                }
                node = n.parent()
            }
        }
    }
}
pub fn edge(r: &Reference, target: &str, basis: &str) -> Edge {
    Edge {
        source: r.from_node_id.clone(),
        target: target.into(),
        kind: "calls".into(),
        line: Some(r.line),
        column: Some(r.column),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"basis":basis,"runtimeVerified":false}),
    }
}
// Refuse nested scopes whose runtime owner isn't the anchored declaration.
pub fn method<'t>(mut node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    loop {
        node = node.parent()?;
        if node.kind() == kind {
            return Some(node);
        }
        if matches!(
            node.kind(),
            "class_declaration"
                | "class_definition"
                | "object_definition"
                | "anonymous_class"
                | "anonymous_function"
                | "arrow_function"
                | "function_definition"
                | "lambda_expression"
                | "function_expression"
                | "template_body"
                | "declaration_list"
        ) {
            return None;
        }
    }
}
