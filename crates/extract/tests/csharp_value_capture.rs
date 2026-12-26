//! Public raw/index extraction: lexical value candidates are not calls.
use cg_core::GraphFile;
use cg_extract::{extract, extract_raw};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const BINDINGS: &str = include_str!("fixtures/csharp_value_capture/Bindings.cs");
const SOLO: &str = include_str!("fixtures/csharp_value_capture/Solo.cs");
const SHADOW: &str = include_str!("fixtures/csharp_value_capture/SoloShadow.cs");

type Extract = fn(&str, &str, &str) -> Result<GraphFile, cg_extract::ExtractError>;
fn parse(ex: Extract, path: &str, source: &str) -> GraphFile {
    let graph = ex(path, source, "csharp").unwrap();
    assert!(graph.diagnostics.is_empty());
    graph
}
fn owners(graph: &GraphFile) -> BTreeMap<&str, &str> {
    graph
        .nodes
        .iter()
        .map(|n| {
            (
                n.id.as_str(),
                if n.kind == "file" {
                    "<file>"
                } else {
                    n.qualified_name.as_str()
                },
            )
        })
        .collect()
}
fn candidates(graph: &GraphFile) -> Vec<(String, String, u32, u32)> {
    let ids = owners(graph);
    let mut result: Vec<_> = graph
        .references
        .iter()
        .filter(|r| r.reference_kind == "function_ref")
        .map(|r| {
            assert!(r.candidates.is_empty() && r.scip_symbol.is_none());
            (
                ids[r.from_node_id.as_str()].into(),
                r.reference_name.clone(),
                r.line,
                r.column,
            )
        })
        .collect();
    result.sort_unstable();
    result
}
fn constant_values(graph: &GraphFile) -> Vec<(String, String)> {
    let ids = owners(graph);
    let mut result: Vec<_> = graph
        .edges
        .iter()
        .filter(|e| e.metadata["valueRef"] == true)
        .map(|e| {
            assert_eq!(e.kind, "references");
            assert_eq!(e.provenance, "tree-sitter");
            assert_eq!((e.line, e.column), (None, None));
            assert_eq!(e.metadata, json!({"valueRef":true}));
            (ids[e.source.as_str()].into(), ids[e.target.as_str()].into())
        })
        .collect();
    result.sort_unstable();
    result
}
fn sorted_json(rows: impl IntoIterator<Item = Value>) -> Vec<String> {
    let mut result: Vec<_> = rows.into_iter().map(|v| v.to_string()).collect();
    result.sort_unstable();
    result
}
/// Compare ordinary facts after dropping only the intended filename-derived
/// identity and two candidate classes. Keep coordinates, metadata, multiplicity,
/// signatures and docstrings. References that carry a file path must match their
/// actual graph; preserve presence rather than substitute one graph's path.
fn ordinary(graph: &GraphFile) -> (Vec<String>, Vec<String>, Vec<String>) {
    let ids = owners(graph);
    let nodes = sorted_json(graph.nodes.iter().map(|n| {
        assert_eq!(n.file_path, graph.path);
        let file = n.kind == "file";
        json!([
            n.kind,
            if file { "<file>" } else { n.name.as_str() },
            ids[n.id.as_str()],
            n.language,
            n.start_line,
            n.end_line,
            n.start_column,
            n.end_column,
            n.signature,
            n.docstring,
            n.metadata,
            n.scip_symbol
        ])
    }));
    let edges = sorted_json(
        graph
            .edges
            .iter()
            .filter(|e| e.metadata["valueRef"] != true)
            .map(|e| {
                json!([
                    ids[e.source.as_str()],
                    ids[e.target.as_str()],
                    e.kind,
                    e.line,
                    e.column,
                    e.provenance,
                    e.metadata
                ])
            }),
    );
    let refs = sorted_json(
        graph
            .references
            .iter()
            .filter(|r| r.reference_kind != "function_ref")
            .map(|r| {
                if let Some(path) = &r.source_file_path {
                    assert_eq!(path, &graph.path);
                }
                json!([
                    ids[r.from_node_id.as_str()],
                    r.reference_name,
                    r.reference_kind,
                    r.line,
                    r.column,
                    r.source_file_path.is_some(),
                    r.candidates,
                    r.scip_symbol
                ])
            }),
    );
    (nodes, edges, refs)
}

#[test]
fn actual_csharp_lexical_method_group_and_constant_value_boundaries() {
    // Use public interfaces separately, not private parser helpers or coverage-only inputs.
    for ex in [extract_raw as Extract, extract as Extract] {
        let graph = parse(ex, "Bindings.cs", BINDINGS);
        assert_eq!(
            candidates(&graph),
            vec![
                ("Signal::Invoke".into(), "Handle".into(), 12, 24),
                ("Signal::Wire".into(), "Handle".into(), 14, 41),
            ]
        );
        // Stored really is an extracted method on Decoy. It must not be
        // mistaken for a method group in the assignment to Signal.Stored.
        assert!(graph
            .nodes
            .iter()
            .any(|n| n.kind == "method" && n.qualified_name == "Decoy::Stored"));
        assert!(graph
            .nodes
            .iter()
            .any(|n| n.kind == "field" && n.qualified_name == "Signal::Stored"));
        assert_eq!(
            constant_values(&graph),
            vec![
                ("Signal::OTHER".into(), "Signal::LIMIT".into()),
                ("Signal::ReadOther".into(), "Signal::OTHER".into()),
                ("Signal::Twice".into(), "Signal::LIMIT".into()),
            ]
        );
        let ids = owners(&graph);
        let mut calls: Vec<_> = graph
            .references
            .iter()
            .filter(|r| r.reference_kind == "calls")
            .map(|r| {
                (
                    ids[r.from_node_id.as_str()],
                    r.reference_name.as_str(),
                    r.line,
                    r.column,
                )
            })
            .collect();
        calls.sort_unstable();
        assert_eq!(
            calls,
            vec![
                ("Signal::Invoke", "Add", 12, 20),
                ("Signal::Wire", "Add", 15, 8),
                ("Signal::Wire", "Add", 16, 8),
                ("Signal::Wire", "Add", 17, 8)
            ]
        );
        // The astral marker changes the byte offset but not the UTF-16
        // coordinate contract of the first ordinary method group.
        let line = BINDINGS.lines().nth(13).unwrap();
        let start = line.find("Handle").unwrap();
        assert_eq!(line[..start].encode_utf16().count(), 41);
        assert_ne!(start, 41);
        // Same compiler-valid source, genuine generated-file spellings.
        // Only candidate classes are suppressed; source text and ordinary
        // extraction are not discarded or silently rewritten.
        for path in ["Bindings.g.cs", "BindingsGrpc.cs"] {
            let generated = parse(ex, path, BINDINGS);
            assert!(candidates(&generated).is_empty());
            assert!(constant_values(&generated).is_empty());
            assert_eq!(ordinary(&generated), ordinary(&graph), "{path}");
        }
    }
}

#[test]
fn actual_csharp_all_constant_targets_shadowed_are_conservative() {
    for ex in [extract_raw as Extract, extract as Extract] {
        let positive = parse(ex, "Solo.cs", SOLO);
        assert_eq!(
            constant_values(&positive),
            vec![("Solo::Read".into(), "Solo::ONLY".into())]
        );
        let shadowed = parse(ex, "SoloShadow.cs", SHADOW);
        // Existing conservative raw policy: a local of the same name removes
        // that sole target throughout this file. This is not a claim that the
        // C# compiler cannot resolve the separate Read method's field.
        assert!(constant_values(&shadowed).is_empty());
        assert!(shadowed
            .nodes
            .iter()
            .any(|n| n.kind == "constant" && n.qualified_name == "Solo::ONLY"));
        assert!(shadowed
            .nodes
            .iter()
            .any(|n| n.kind == "method" && n.qualified_name == "Solo::Hidden"));
        assert_eq!(
            candidates(&positive),
            Vec::<(String, String, u32, u32)>::new()
        );
        assert_eq!(
            candidates(&shadowed),
            Vec::<(String, String, u32, u32)>::new()
        );
    }
}
