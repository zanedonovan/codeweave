//! Coordinate joins shared by the small single-file receiver proofs. The raw extractor
//! supplies the owning symbol; neither the member name nor the declaring line alone is enough.
use cg_core::{Edge, GraphFile, Node, Reference};
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;
pub(super) use crate::factory_sites::{children as kids, text};
pub(super) fn by<'t>(n: Ast<'t>, key: &str, k: &str) -> Option<Ast<'t>> {
    n.child_by_field_name(key).filter(|n| n.kind() == k)
}
pub(super) struct Anchors<'a> {
    symbols: BTreeMap<(usize, &'a str, &'a str), Option<&'a Node>>,
    refs: BTreeMap<(usize, &'a str), Option<&'a Reference>>,
}
impl<'a> Anchors<'a> {
    pub fn new(f: &'a GraphFile, s: &str) -> Self {
        let mut symbols = BTreeMap::new();
        let mut refs = BTreeMap::new();
        for (i, at) in crate::lexical::positioned_offsets(
            s,
            f.nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (i, n.start_line, n.start_column)),
        ) {
            let n = &f.nodes[i];
            symbols
                .entry((at, n.kind.as_str(), n.name.as_str()))
                .and_modify(|v| *v = None)
                .or_insert(Some(n));
        }
        for (i, at) in crate::lexical::reference_positions(
            s,
            f.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls"),
        ) {
            let r = &f.references[i];
            refs.entry((at, r.reference_name.as_str()))
                .and_modify(|v| *v = None)
                .or_insert(Some(r));
        }
        Self { symbols, refs }
    }
    pub fn symbol(&self, n: Ast, k: &str, name: &str) -> Option<&'a Node> {
        self.symbols
            .get(&(n.start_byte(), k, name))
            .copied()
            .flatten()
    }
    pub fn call(
        &self,
        at: usize,
        spelling: &str,
        owner: &Node,
        target: &Node,
        basis: &str,
        dynamic: bool,
    ) -> Option<Edge> {
        let r = self.refs.get(&(at, spelling)).copied().flatten()?;
        if r.from_node_id != owner.id {
            return None;
        }
        let mut metadata = serde_json::json!({"basis":basis,"runtimeVerified":false});
        if dynamic {
            metadata["dispatch"] = "possible-virtual".into()
        }
        Some(Edge {
            source: owner.id.clone(),
            target: target.id.clone(),
            kind: "calls".into(),
            line: Some(r.line),
            column: Some(r.column),
            provenance: "heuristic".into(),
            metadata,
        })
    }
}
