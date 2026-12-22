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
