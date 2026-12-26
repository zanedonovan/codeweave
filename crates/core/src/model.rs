use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Node {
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
    pub signature: Option<String>,
    pub docstring: Option<String>,
    pub scip_symbol: Option<String>,
    pub metadata: Value,
}
impl Node {
    /// Native declaration-only TypeScript navigation row, not an executable method.
    pub fn is_ts_interface_signature(&self) -> bool {
        self.kind == "method" && self.metadata["model"] == "ts-interface-method-signature"
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(default, rename_all = "camelCase")]
pub struct Edge {
    pub source: String,
    pub target: String,
    pub kind: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub provenance: String,
    pub metadata: Value,
}
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Reference {
    pub from_node_id: String,
    pub reference_name: String,
    pub reference_kind: String,
    pub line: u32,
    pub column: u32,
    /// Optional extracting path explicitly supplied by a source emitter. It
    /// identifies the observation, not the referenced declaration or a path to read.
    #[serde(rename = "filePath", skip_serializing_if = "Option::is_none")]
    pub source_file_path: Option<String>,
    pub candidates: Vec<String>,
    pub scip_symbol: Option<String>,
}
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GraphFile {
    pub path: String,
    pub language: String,
    pub content_hash: String,
    pub source: Option<String>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub references: Vec<Reference>,
    pub diagnostics: Vec<String>,
}
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub repo: String,
    pub revision: String,
    pub files: Vec<GraphFile>,
}

/// Only the local graph metadata needed for a source-change preview. No source text.
pub struct SourceManifest {
    pub revision: String,
    /// Relative source path -> (language, published content SHA-256).
    pub files: std::collections::BTreeMap<String, (String, String)>,
}
