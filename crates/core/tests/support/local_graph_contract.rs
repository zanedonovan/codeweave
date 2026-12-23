use anyhow::Result;
use cg_core::{Edge, GraphFile, LocalGraph, Node, Reference, Snapshot, Store};
use serde_json::{json, Value};

const SYMBOL: &str = "scip-ts npm sample 1.0.0 Target#";
const MARKER: &str = "non-display payload sentinel";
fn node(id: &str, path: &str, kind: &str, exported: Option<bool>) -> Node {
    let mut metadata = json!({"privateNote":MARKER});
    if let Some(flag) = exported {
        metadata["isExported"] = json!(flag)
    }
    Node {
        id: id.into(),
        qualified_name: format!("pkg::{id}"),
        name: id.into(),
        kind: kind.into(),
        file_path: path.into(),
        language: "typescript".into(),
        start_line: 1,
        end_line: 4,
        signature: Some(MARKER.into()),
        docstring: Some(MARKER.into()),
        metadata,
        ..Default::default()
    }
}
fn edge(src: &str, dst: &str, kind: &str, line: u32) -> Edge {
    Edge {
        source: src.into(),
        target: dst.into(),
        kind: kind.into(),
        line: Some(line),
        provenance: "tree-sitter".into(),
        metadata: json!({"note":MARKER}),
        ..Default::default()
    }
}
fn repo(rev: &str) -> Snapshot {
    let a = "src/a.ts";
    let b = "src/b.ts";
    let c = "src/c.ts";
    let t = "tests/only.test.ts";
    let mut target = node("T", b, "class", Some(true));
    target.scip_symbol = Some(SYMBOL.into());
    let file = |path: &str, nodes, edges, references| GraphFile {
        path: path.into(),
        language: "typescript".into(),
        source: Some(MARKER.into()),
        nodes,
        edges,
        references,
        ..Default::default()
    };
    Snapshot {
        repo: "app".into(),
        revision: rev.into(),
        files: vec![
            file(
                a,
                vec![
                    node("file", a, "file", Some(true)),
                    node("A", a, "class", Some(true)),
                    node("m", a, "method", Some(false)),
                    node("dead", a, "function", Some(false)),
                    node("external", a, "function", Some(true)),
                    node("unknown", a, "function", None),
                    node("im", a, "import", None),
                ],
                vec![
                    edge("file", "A", "contains", 1),
                    edge("A", "m", "contains", 2),
                    edge("file", "im", "imports", 3),
                    edge("m", "T", "calls", 4),
                    edge("m", "T", "calls", 5),
                    edge("m", "T", "returns", 6),
                    edge("A", "dead", "contains", 7),
                ],
                vec![],
            ),
            file(b, vec![target], vec![edge("T", "C", "extends", 2)], vec![]),
            file(
                c,
                vec![node("C", c, "class", None)],
                vec![edge("C", "m", "references", 3)],
                vec![],
            ),
            file(
                t,
                vec![node("test", t, "function", Some(false))],
                vec![],
                vec![Reference {
                    from_node_id: "test".into(),
                    reference_kind: "calls".into(),
                    scip_symbol: Some(SYMBOL.into()),
                    line: 11,
                    column: 3,
                    ..Default::default()
                }],
            ),
        ],
    }
}
fn ask(g: &LocalGraph, op: &str, id: &str) -> Value {
    g.inspect(op, &json!({"id":id,"path":id})).unwrap()
}
fn ids(v: &Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_owned())
        .collect()
}
#[test]
fn same_view_reports_directed_cycles_context_and_site_counts_not_runtime_claims() -> Result<()> {
    let mut s = Store::memory()?;
    s.replace(&repo("one"))?;
    let g = s.read_view()?.local_graph("app")?;
    let ctx = ask(&g, "context", "m");
    assert_eq!(ctx["focal"]["id"], "m");
    assert_eq!(ids(&ctx, "ancestors"), ["A", "file"]);
    assert_eq!(ids(&ctx, "imports"), ["im"]);
    assert_eq!(ids(&ctx, "types"), ["T"]);
    assert_eq!(ctx["incomingRefs"][0]["node"]["id"], "C");
    assert_eq!(ctx["outgoingRefs"].as_array().unwrap().len(), 3);
    assert!(!ctx.to_string().contains(MARKER));
    assert_eq!(
        ask(&g, "metrics", "m"),
        json!({"incomingEdgeCount":2,"outgoingEdgeCount":3,"callCount":2,"callerCount":0,"childCount":0,"depth":2,"partial":false})
    );
    for p in ["src/a.ts", "src/b.ts", "src/c.ts", "tests/only.test.ts"] {
        for op in ["dependencies", "dependents"] {
            assert!(!ask(&g, op, p)["files"]
                .as_array()
                .unwrap()
                .contains(&json!(p)))
        }
    }
    assert_eq!(
        ask(&g, "dependencies", "src/a.ts")["files"],
        json!(["src/b.ts"])
    );
    assert_eq!(
        ask(&g, "dependents", "src/b.ts")["files"],
        json!(["src/a.ts", "tests/only.test.ts"])
    );
    assert_eq!(
        ask(&g, "cycles", "")["cycles"],
        json!([["src/a.ts", "src/b.ts", "src/c.ts"]])
    );
    assert_eq!(ask(&g, "cycles", "")["truncated"], false);
    assert_eq!(ids(&ask(&g, "unreferenced", ""), "nodes"), ["dead", "test"]);
    assert!(g
        .inspect("context", &json!({"id":"missing"}))
        .unwrap_err()
        .to_string()
        .contains("Node not found"));
    assert!(g
        .inspect("dependencies", &json!({"path":"missing.ts"}))
        .is_err());
    // The existing file inspector and affected API share the local SCIP dependent projection.
    assert_eq!(
        s.query(
            Some("app"),
            "node",
            &json!({"file":"src/b.ts","symbolsOnly":true})
        )?["localDependentFiles"],
        json!(["src/a.ts", "tests/only.test.ts"])
    );
    assert_eq!(
        s.query(
            Some("app"),
            "affected",
            &json!({"files":["src/b.ts"],"depth":1})
        )?["affectedTests"],
        json!(["tests/only.test.ts"])
    );
    Ok(())
}
#[test]
fn held_wal_view_stays_scoped_and_fresh_reads_drop_ambiguous_scip_and_removed_paths() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("graph.db");
    let mut w = Store::open(&db)?;
    w.replace(&repo("old"))?;
    let reader = Store::open_read_only(&db)?;
    let pinned = reader.read_view()?;
    let mut decoy = repo("other");
    decoy.repo = "foreign".into();
    w.replace(&decoy)?;
    assert_eq!(
        pinned
            .local_graph("app")?
            .incoming("T")
            .filter(|e| e.provenance == "scip")
            .count(),
        1
    );
    let ambiguous = reader_sibling(&db)?;
    assert_eq!(ambiguous.repo, "app");
    assert_eq!(
        ambiguous
            .incoming("T")
            .filter(|e| e.provenance == "scip")
            .count(),
        0
    );
    assert_eq!(
        ask(&ambiguous, "dependents", "src/b.ts")["files"],
        json!(["src/a.ts"])
    );
    let mut fresh = repo("new");
    fresh.files.pop();
    fresh.files[0]
        .diagnostics
        .push(json!({"code":"parse_recovery","partial":true,"secret":MARKER}).to_string());
    w.replace(&fresh)?;
    let v = reader_sibling(&db)?;
    assert_eq!(v.revision, "new");
    assert!(v.partial());
    assert!(!v.nodes().contains_key("test"));
    assert_eq!(ask(&v, "unreferenced", "")["partial"], true);
    let old = pinned.local_graph("app")?;
    assert_eq!(old.revision, "old");
    assert!(old.nodes().contains_key("test"));
    assert!(!old.partial());
    Ok(())
}
fn reader_sibling(path: &std::path::Path) -> Result<LocalGraph> {
    Store::open_read_only(path)?.read_view()?.local_graph("app")
}
#[test]
fn multi_parent_and_containment_cycles_never_masquerade_as_unambiguous_depth() -> Result<()> {
    let mut s = Store::memory()?;
    let mut snap = repo("multi");
    snap.files[0].edges.push(edge("T", "m", "contains", 2));
    s.replace(&snap)?;
    let g = s.read_view()?.local_graph("app")?;
    for op in ["ancestors", "metrics", "context"] {
        assert!(g
            .inspect(op, &json!({"id":"m"}))
            .unwrap_err()
            .to_string()
            .contains("ambiguous containment"))
    }
    assert!(!ask(&g, "dependents", "src/a.ts")["files"]
        .as_array()
        .unwrap()
        .contains(&json!("src/b.ts")));
    snap.files[0].edges.pop();
    snap.files[0].edges.push(edge("m", "file", "contains", 4));
    s.replace(&snap)?;
    assert!(s
        .read_view()?
        .local_graph("app")?
        .inspect("ancestors", &json!({"id":"m"}))
        .unwrap_err()
        .to_string()
        .contains("cyclic containment"));
    Ok(())
}
#[test]
fn invalid_archives_legacy_values_and_oversize_fact_rows_fail_closed_but_retained_bytes_are_not_loaded(
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let mut s = Store::open(&path)?;
    let mut snap = repo("r");
    s.replace(&snap)?;
    let sql = rusqlite::Connection::open(&path)?;
    // The payload would exceed the graph's encoded input budget if source had been selected.
    sql.execute(
        "UPDATE file SET source=zeroblob(35000000) WHERE path='src/a.ts'",
        [],
    )?;
    assert_eq!(
        s.read_view()?.local_graph("app")?.node("T").unwrap().kind,
        "class"
    );
    sql.execute(
        "UPDATE file SET data=json_set(data,'$.source',?1) WHERE path='src/a.ts'",
        [MARKER],
    )?;
    assert!(s
        .read_view()?
        .local_graph("app")
        .err()
        .unwrap()
        .to_string()
        .contains("inline source"));
    sql.execute("UPDATE file SET data='not json' WHERE path='src/a.ts'", [])?;
    assert!(s.read_view()?.local_graph("app").is_err());
    sql.execute(
        "UPDATE file SET data=zeroblob(35000000) WHERE path='src/a.ts'",
        [],
    )?;
    assert!(s
        .read_view()?
        .local_graph("app")
        .err()
        .unwrap()
        .to_string()
        .contains("budget"));
    snap.files.push(GraphFile {
        path: "config.yaml".into(),
        language: "yaml".into(),
        nodes: vec![node("legacy", "config.yaml", "constant", None)],
        ..Default::default()
    });
    s.replace(&snap)?;
    assert!(s
        .read_view()?
        .local_graph("app")
        .err()
        .unwrap()
        .to_string()
        .contains("withheld"));
    Ok(())
}

#[test]
fn response_budget_rejects_repeated_long_labels_without_discarding_sites_or_small_metrics(
) -> Result<()> {
    let mut snap = repo("long");
    snap.files[1].nodes[0].qualified_name = "verylong".repeat(4_000);
    for line in 30..70 {
        snap.files[0].edges.push(edge("m", "T", "calls", line));
    }
    let mut s = Store::memory()?;
    s.replace(&snap)?;
    let v = s.read_view()?.local_graph("app")?;
    assert_eq!(v.inspect("metrics", &json!({"id":"m"}))?["callCount"], 42);
    let error = v.inspect("context", &json!({"id":"m"})).unwrap_err();
    assert!(error.to_string().contains("response exceeds byte budget"));
    assert_eq!(
        v.inspect("context", &json!({"id":"unknown"}))?["focal"]["id"],
        "unknown"
    );
    Ok(())
}

#[test]
fn bounded_cycle_witnesses_are_real_edges_and_dont_serialize_untrusted_evidence_labels(
) -> Result<()> {
    let mut snap = repo("many");
    snap.files.clear();
    for i in 0..130 {
        let a = format!("a{i}");
        let b = format!("b{i}");
        for (src, dst) in [(&a, &b), (&b, &a)] {
            let path = format!("{src}.ts");
            let mut site = edge(src, dst, "calls", 2);
            site.provenance = MARKER.into();
            snap.files.push(GraphFile {
                path: path.clone(),
                language: "typescript".into(),
                nodes: vec![node(src, &path, "function", Some(false))],
                edges: vec![site],
                ..Default::default()
            });
        }
    }
    let mut s = Store::memory()?;
    s.replace(&snap)?;
    let v = s.read_view()?.local_graph("app")?;
    let result = ask(&v, "cycles", "");
    let witnesses = result["cycles"].as_array().unwrap();
    assert_eq!(witnesses.len(), 128);
    assert_eq!(result["truncated"], true);
    for pair in witnesses {
        let list = pair.as_array().unwrap();
        assert_eq!(list.len(), 2);
        for (a, b) in [(&list[0], &list[1]), (&list[1], &list[0])] {
            assert_eq!(
                ask(&v, "dependencies", a.as_str().unwrap())["files"],
                json!([b])
            );
        }
    }
    let ctx = ask(&v, "context", "a0");
    assert!(!ctx.to_string().contains(MARKER));
    assert_eq!(ctx["outgoingRefs"][0]["edge"]["provenance"], "other");
    Ok(())
}

#[test]
fn short_edge_ids_must_not_expand_duplicated_long_paths_without_bound() -> Result<()> {
    // All stored endpoints and facts fit the compact preflight. Repeating two source
    // paths at thousands of real call sites must still respect the expanded budget.
    let prefix = format!("{}/", "a".repeat(90)).repeat(18);
    let from = format!("{prefix}consumer.ts");
    let to = format!("{prefix}library.ts");
    let make = |sites: u32| Snapshot {
        repo: "bounded".into(),
        revision: format!("r{sites}"),
        files: vec![
            GraphFile {
                path: from.clone(),
                language: "typescript".into(),
                nodes: vec![node("a", &from, "function", None)],
                edges: (1..=sites).map(|n| edge("a", "b", "calls", n)).collect(),
                ..Default::default()
            },
            GraphFile {
                path: to.clone(),
                language: "typescript".into(),
                nodes: vec![node("b", &to, "function", None)],
                ..Default::default()
            },
        ],
    };
    let mut store = Store::memory()?;
    store.replace(&make(8000))?;
    {
        let view = store.read_view()?;
        let e = view
            .local_graph("bounded")
            .err()
            .expect("expanded strings must be bounded");
        assert!(e
            .to_string()
            .contains("expanded local graph exceeds byte budget"));
        assert!(!e.to_string().contains(&prefix));
        assert_eq!(
            view.query(Some("bounded"), "status", &json!({}))?["counts"]["explicitEdges"],
            8000
        );
    }
    store.replace(&make(4))?;
    let view = store.read_view()?;
    let graph = view.local_graph("bounded")?;
    let endpoints: Vec<_> = graph
        .edges()
        .iter()
        .map(|e| (e.source.as_str(), e.target.as_str(), e.line))
        .collect();
    assert_eq!(
        endpoints,
        (1..=4).map(|n| ("a", "b", Some(n))).collect::<Vec<_>>()
    );
    assert_eq!(graph.incoming("b").count(), 4);
    assert_eq!(graph.outgoing("a").count(), 4);
    Ok(())
}
