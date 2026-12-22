//! The native emitter and the template adapter are two separate graph producers.
//! Start with real parsed TS, then fault-inject missing endpoints and optional source coordinates.
use super::*;
#[test]
fn rebase_block_validates_ownership_and_preserves_partial_coordinate_evidence() {
    let source = "🚀 <script>function beta(){return 1}\nfunction alpha(){return beta()}</script>";
    let start = source.find("function beta").unwrap();
    let stop = source.find("</script>").unwrap();
    let mut w = Writer::new("one.svelte", source, "svelte");
    let root = w.root(true);
    let mut raw = crate::extract("one.svelte", &source[start..stop], "javascript").unwrap();
    let a = raw
        .nodes
        .iter()
        .find(|n| n.name == "alpha")
        .unwrap()
        .id
        .clone();
    let b = raw
        .nodes
        .iter()
        .find(|n| n.name == "beta")
        .unwrap()
        .id
        .clone();
    for (from, to, line, col) in [
        (a.as_str(), b.as_str(), Some(1), Some(9)),
        (b.as_str(), a.as_str(), Some(2), None),
        (a.as_str(), a.as_str(), None, None),
        (a.as_str(), "absent", Some(1), Some(0)),
    ] {
        raw.edges.push(Edge {
            source: from.into(),
            target: to.into(),
            kind: "calls".into(),
            provenance: "tree-sitter".into(),
            metadata: serde_json::json!({"crossBlockContract":true}),
            line,
            column: col,
            ..Default::default()
        });
    }
    raw.references.push(Reference {
        from_node_id: "missing".into(),
        reference_name: "unknown".into(),
        reference_kind: "calls".into(),
        line: 1,
        column: 10,
        ..Default::default()
    });
    w.merge_block(&root, start, raw);
    let e =
        w.g.edges
            .iter()
            .filter(|e| e.metadata.get("crossBlockContract").is_some())
            .collect::<Vec<_>>();
    assert_eq!(e.len(), 2);
    assert_eq!(
        (e[0].line, e[0].column),
        (
            Some(1),
            Some(source[..start].encode_utf16().count() as u32 + 9)
        )
    );
    assert_eq!((e[1].line, e[1].column), (Some(2), None));
    assert!(w.g.references.iter().all(|r| r.reference_name != "unknown"));
    assert!(w
        .g
        .references
        .iter()
        .any(|r| r.reference_name == "beta" && r.from_node_id == a));
}

#[test]
fn repeated_anchors_return_one_identity_and_metadata_never_leaks_to_the_last_row() {
    let mut w = Writer::new("Rows.xml", "a 🚀 b", "xml");
    let a = w.node("method", "same", "same".into(), "m".into(), 0..1);
    let b = w.node("method", "same", "same".into(), "m".into(), 7..8);
    assert_ne!(a, b);
    let a2 = w.node("method", "same", "same".into(), "m".into(), 0..1);
    let b2 = w.node("method", "same", "same".into(), "m".into(), 7..8);
    assert_eq!((&a2, &b2), (&a, &b));
    w.stored(&a2).signature = Some("first".into());
    assert_eq!(w.g.nodes.len(), 2);
    assert_eq!(w.stored(&a).signature.as_deref(), Some("first"));
    assert!(w.stored(&b).signature.is_none());
}

#[test]
fn repeated_native_block_facts_do_not_create_duplicate_definition_rows() {
    let source = "<script>function run(){}</script>\n<script>function run(){}</script>";
    let mut w = Writer::new("x.svelte", source, "svelte");
    let root = w.root(true);
    let code = "function run(){}";
    let raw = crate::extract("x.svelte", code, "javascript").unwrap();
    let starts: Vec<_> = source.match_indices(code).map(|p| p.0).collect();
    for at in [starts[0], starts[0], starts[1], starts[1]] {
        w.merge_block(&root, at, raw.clone());
    }
    let defs: Vec<_> = w.g.nodes.iter().filter(|n| n.name == "run").collect();
    assert_eq!(defs.len(), 2);
    assert_ne!(defs[0].id, defs[1].id);
    assert_eq!((defs[0].start_line, defs[1].start_line), (1, 2));
}
