//! Bounded, immutable projection of local indexed evidence, never runtime reachability.
mod inspect;
pub(crate) use inspect::checked_graph_value;
mod load;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Source-free fields suitable for a navigation result. Raw metadata is deliberately private.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalNode {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub qualified_name: String,
    pub file_path: String,
    pub language: String,
    pub start_line: u32,
    pub end_line: u32,
    pub start_column: u32,
    pub end_column: u32,
    #[serde(skip)]
    exported: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalEdge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub provenance: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub semantics: Option<String>,
    /// Distinct evidence may have identical display fields; use only within the owning view.
    #[serde(skip)]
    pub ordinal: usize,
}

#[derive(Default)]
pub struct LocalGraph {
    pub repo: String,
    pub revision: String,
    nodes: BTreeMap<String, LocalNode>,
    edges: Vec<LocalEdge>,
    files: BTreeSet<String>,
    incoming: BTreeMap<String, Vec<usize>>,
    outgoing: BTreeMap<String, Vec<usize>>,
    dependencies: BTreeMap<String, BTreeSet<String>>,
    dependents: BTreeMap<String, BTreeSet<String>>,
    possible_dependencies: BTreeMap<String, BTreeSet<String>>,
    possible_dependents: BTreeMap<String, BTreeSet<String>>,
    partial: bool,
    projected_bytes: usize,
}
impl LocalGraph {
    pub fn nodes(&self) -> &BTreeMap<String, LocalNode> {
        &self.nodes
    }
    pub fn node(&self, id: &str) -> Option<&LocalNode> {
        self.nodes.get(id)
    }
    pub fn edges(&self) -> &[LocalEdge] {
        &self.edges
    }
    pub(crate) fn has_file(&self, path: &str) -> bool {
        self.files.contains(path)
    }
    pub fn partial(&self) -> bool {
        self.partial
    }
    pub fn incoming(&self, id: &str) -> impl Iterator<Item = &LocalEdge> {
        self.incoming
            .get(id)
            .into_iter()
            .flatten()
            .map(|i| &self.edges[*i])
    }
    pub fn outgoing(&self, id: &str) -> impl Iterator<Item = &LocalEdge> {
        self.outgoing
            .get(id)
            .into_iter()
            .flatten()
            .map(|i| &self.edges[*i])
    }
    fn add(&mut self, mut edge: LocalEdge) -> anyhow::Result<()> {
        use anyhow::Context;
        let from = &self
            .node(&edge.source)
            .context("invalid graph: missing source endpoint")?
            .file_path;
        let to = &self
            .node(&edge.target)
            .context("invalid graph: missing target endpoint")?
            .file_path;
        // A short SCIP symbol can expand to a long target ID/path at many sites.
        // Bound repeated strings *after* binding as well as encoded input at preflight.
        let bytes = 3 * (edge.source.len() + edge.target.len() + from.len() + to.len())
            + edge.kind.len()
            + edge.provenance.len();
        let projected = self.projected_bytes.saturating_add(bytes);
        anyhow::ensure!(
            projected <= 64 * 1024 * 1024,
            "expanded local graph exceeds byte budget"
        );
        if from != to && edge.kind != "contains" {
            let (f, t) = (from.clone(), to.clone());
            let (dependencies, dependents) = if edge.kind == "possible_php_include_source_target" {
                (&mut self.possible_dependencies, &mut self.possible_dependents)
            } else {
                (&mut self.dependencies, &mut self.dependents)
            };
            dependencies.entry(f.clone()).or_default().insert(t.clone());
            dependents.entry(t).or_default().insert(f);
        }
        self.projected_bytes = projected;
        edge.ordinal = self.edges.len();
        self.incoming
            .entry(edge.target.clone())
            .or_default()
            .push(edge.ordinal);
        self.outgoing
            .entry(edge.source.clone())
            .or_default()
            .push(edge.ordinal);
        self.edges.push(edge);
        Ok(())
    }
}
