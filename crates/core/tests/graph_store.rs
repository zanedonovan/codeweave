use cg_core::{Edge, GraphFile, Node, Reference, Snapshot, Store};
use serde_json::{json, Value};
fn node(id: &str, name: &str, p: &str, line: u32) -> Node {
    Node {
        id: id.into(),
        kind: "function".into(),
        name: name.into(),
        qualified_name: format!("{p}::{name}"),
        file_path: p.into(),
        language: "rust".into(),
        start_line: line,
        end_line: line,
        ..Default::default()
    }
}
fn edge(f: &str, t: &str) -> Edge {
    Edge {
        source: f.into(),
        target: t.into(),
        kind: "calls".into(),
        line: Some(1),
        provenance: "heuristic".into(),
        ..Default::default()
    }
}
fn fixture(repo: &str, rev: &str) -> Snapshot {
    Snapshot {
        repo: repo.into(),
        revision: rev.into(),
        files: vec![GraphFile {
            path: "src/lib.rs".into(),
            source: Some(
                "fn alpha() { beta() }\nfn beta() { gamma() }\nfn gamma() { alpha() }\n".into(),
            ),
            language: "rust".into(),
            content_hash: "hash".into(),
            nodes: vec![
                node("a", "alpha", "src/lib.rs", 1),
                node("b", "beta", "src/lib.rs", 2),
                node("c", "gamma", "src/lib.rs", 3),
            ],
            edges: vec![edge("a", "b"), edge("b", "c"), edge("c", "a")],
            ..Default::default()
        }],
    }
}
fn q(s: &Store, r: &str, t: &str, a: Value) -> Value {
    s.query(Some(r), t, &a).unwrap()
}
#[test]
fn publish_read_replace_and_remove() {
    let mut db = Store::memory().unwrap();
    let s = fixture("one", "1");
    db.replace_if_revision(&s, None).unwrap();
    assert_eq!(db.snapshot("one").unwrap(), Some(s.clone()));
    let mut s2 = s.clone();
    s2.revision = "2".into();
    s2.files[0].nodes[0].name = "omega".into();
    assert!(db.replace_if_revision(&s2, Some("wrong")).is_err());
    assert_eq!(db.revision("one").unwrap().as_deref(), Some("1"));
    db.replace_if_revision(&s2, Some("1")).unwrap();
    assert_eq!(
        q(&db, "one", "search", json!({"query":"name:omega"}))["nodes"][0]["id"],
        "a"
    );
    assert_eq!(db.snapshot("one").unwrap(), Some(s2));
    assert!(db.drop_repo("one").unwrap());
    assert!(!db.drop_repo("one").unwrap());
    assert!(db.snapshot("one").unwrap().is_none())
}
#[test]
fn rollback_preserves_old_graph_even_after_delete_attempt() {
    let mut db = Store::memory().unwrap();
    let s = fixture("one", "1");
    db.replace(&s).unwrap();
    let mut broken = s.clone();
    broken.files[0].edges.push(edge("a", "missing"));
    assert!(db.replace(&broken).is_err());
    assert_eq!(db.snapshot("one").unwrap(), Some(s));
    assert_eq!(
        q(&db, "one", "callers", json!({"symbol":"beta"}))["nodes"][0]["name"],
        "alpha"
    )
}
#[test]
fn rediscovered_paths_never_leak_from_deleted_repos() {
    let mut db = Store::memory().unwrap();
    db.replace(&fixture("one", "1")).unwrap();
    db.replace(&fixture("two", "1")).unwrap();
    assert!(db.query(None, "status", &json!({})).is_err());
    db.drop_repo("one").unwrap();
    assert!(db
        .query(Some("one"), "search", &json!({"query":"alpha"}))
        .is_err());
    assert_eq!(
        q(&db, "two", "search", json!({"query":"alpha"}))["nodes"][0]["repo"],
        "two"
    );
    assert_eq!(
        db.query(None, "list_repos", &json!({})).unwrap()["repos"]
            .as_array()
            .unwrap()
            .len(),
        1
    )
}
#[test]
fn cycles_depth_fanout_and_per_line_source() {
    let mut db = Store::memory().unwrap();
    db.replace(&fixture("one", "1")).unwrap();
    let a = q(&db, "one", "impact", json!({"symbol":"gamma","depth":1}));
    assert_eq!(a["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(a["nodes"][0]["name"], "beta");
    let b = q(
        &db,
        "one",
        "impact",
        json!({"symbol":"gamma","depth":12,"limit":1}),
    );
    assert_eq!(b["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(b["truncated"], true);
    let c = q(
        &db,
        "one",
        "node",
        json!({"file":"lib.rs","offset":2,"limit":1}),
    );
    assert_eq!(c["code"]["text"], "2\tfn beta() { gamma() }\n");
    assert!(q(&db, "one", "node", json!({"file":"/etc/passwd"}))["found"] == false);
    let c = q(
        &db,
        "one",
        "node",
        json!({"symbol":"beta","includeCode":true}),
    );
    assert_eq!(c["nodes"][0]["code"]["startLine"], 2);
    assert_eq!(
        c["nodes"][0]["callers"]["edges"][0]["provenance"],
        "heuristic"
    );
    let e = q(&db, "one", "explore", json!({"query":"alpha beta"}));
    assert!(!e["nodes"].as_array().unwrap().is_empty());
    assert!(!e["edges"].as_array().unwrap().is_empty());
    assert!(e["sourceBytes"].as_u64().unwrap() <= 24576);
}
#[test]
fn explicit_ambiguity_with_file_qualifier() {
    let mut db = Store::memory().unwrap();
    let mut s = fixture("one", "1");
    s.files.push(GraphFile {
        path: "other/lib.rs".into(),
        nodes: vec![node("other", "alpha", "other/lib.rs", 1)],
        ..Default::default()
    });
    db.replace(&s).unwrap();
    let a = q(&db, "one", "callers", json!({"symbol":"alpha"}));
    assert_eq!(a["ambiguous"], true);
    assert_eq!(a["matches"].as_array().unwrap().len(), 2);
    let a = q(&db, "one", "node", json!({"file":"lib.rs"}));
    assert_eq!(a["ambiguous"], true);
    let a = q(
        &db,
        "one",
        "callees",
        json!({"symbol":"alpha","file":"src/lib.rs"}),
    );
    assert_eq!(a["nodes"][0]["id"], "b");
    let a = q(
        &db,
        "one",
        "search",
        json!({"query":"kind:function lang:rust path:other name:alpha"}),
    );
    assert_eq!(a["nodes"].as_array().unwrap().len(), 1)
}
#[test]
fn exact_cross_repo_scip_not_conflated_by_names_versions_or_forks() {
    let mut db = Store::memory().unwrap();
    let mut a = fixture("lib", "1");
    let key = "rust cargo package 1.0 entry().";
    a.files[0].nodes[0].scip_symbol = Some(key.into());
    let mut b = fixture("client", "1");
    b.files[0].references.push(Reference {
        from_node_id: "b".into(),
        reference_kind: "calls".into(),
        reference_name: "alpha".into(),
        line: 2,
        column: 3,
        scip_symbol: Some(key.into()),
        ..Default::default()
    });
    db.replace(&a).unwrap();
    db.replace(&b).unwrap();
    let contains_external = |db: &Store| {
        q(db, "client", "callees", json!({"symbol":"beta"}))["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["to"]["repo"] == "lib" && e["provenance"] == "scip")
    };
    assert!(contains_external(&db));
    let reverse = q(&db, "lib", "callers", json!({"symbol":"alpha"}));
    assert!(reverse["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["from"]["repo"] == "client"));
    let mut fork = a.clone();
    fork.repo = "fork".into();
    db.replace(&fork).unwrap();
    assert!(!contains_external(&db));
    for r in ["lib", "fork"] {
        let v = q(&db, r, "callers", json!({"symbol":"alpha"}));
        assert!(!v["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["from"]["repo"] == "client"));
    }
    db.drop_repo("fork").unwrap();
    assert!(contains_external(&db));
    a.files[0].nodes[0].scip_symbol = Some(key.replace("1.0", "2.0"));
    db.replace(&a).unwrap();
    assert!(!contains_external(&db));
    db.drop_repo("lib").unwrap();
    assert!(!contains_external(&db));
}
#[test]
fn missing_cached_source_is_not_silently_read_from_disk() {
    let mut db = Store::memory().unwrap();
    let mut s = fixture("one", "1");
    let raw = vec![("key".into(), s.files[0].clone())];
    s.files[0].source = None;
    db.replace_with_cache(&s, None, &raw).unwrap();
    assert!(db.raw_cache("one").unwrap()[0].1.source.is_none());
    assert_eq!(
        q(&db, "one", "node", json!({"file":"lib.rs"}))["code"]["available"],
        false
    );
    db.drop_repo("one").unwrap();
    assert!(db.raw_cache("one").unwrap().is_empty());
}

#[test]
fn repeated_call_sites_do_not_hide_distinct_callers() {
    let mut db = Store::memory().unwrap();
    let mut s = fixture("one", "1");
    s.files[0].edges = (1..30)
        .map(|i| Edge {
            line: Some(i),
            ..edge("a", "c")
        })
        .chain([edge("b", "c")])
        .collect();
    db.replace(&s).unwrap();
    let v = q(&db, "one", "callers", json!({"symbol":"gamma","limit":2}));
    assert_eq!(v["nodes"].as_array().unwrap().len(), 2);
    assert_eq!(v["truncated"], true);
}

#[test]
fn affected_traverses_reverse_files_and_stops_at_tests() {
    let mut db = Store::memory().unwrap();
    let mut s = fixture("one", "1");
    s.files.push(GraphFile {
        path: "src/runner.rs".into(),
        nodes: vec![node("run", "run", "src/runner.rs", 1)],
        edges: vec![edge("run", "a")],
        ..Default::default()
    });
    s.files.push(GraphFile {
        path: "tests/probe.rs".into(),
        nodes: vec![node("test", "test", "tests/probe.rs", 1)],
        edges: vec![edge("test", "run")],
        ..Default::default()
    });
    db.replace(&s).unwrap();
    let a = q(
        &db,
        "one",
        "affected",
        json!({"files":["./src/lib.rs","missing.rs"],"depth":2}),
    );
    assert_eq!(a["affectedTests"], json!(["tests/probe.rs"]));
    assert_eq!(a["missingFiles"], json!(["missing.rs"]));
    assert_eq!(a["totalDependentsTraversed"], 2);
    let b = q(
        &db,
        "one",
        "affected",
        json!({"files":["src/lib.rs"],"depth":1}),
    );
    assert_eq!(b["affectedTests"], json!([]));
}

#[test]
fn read_view_pins_sources_and_revisions_across_concurrent_publication() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("graph.sqlite");
    let mut w = Store::open(&path).unwrap();
    let old = fixture("one", "old");
    w.replace(&old).unwrap();
    let r = Store::open_read_only(&path).unwrap();
    let v = r.read_view().unwrap();
    assert_eq!(
        v.query(Some("one"), "status", &json!({})).unwrap()["revision"],
        "old"
    );
    let mut new = fixture("one", "new");
    new.files[0].source = Some("NEW\nNEW\nNEW\n".into());
    w.replace_if_revision(&new, Some("old")).unwrap();
    let held = v
        .query(Some("one"), "node", &json!({"file":"lib.rs","limit":1}))
        .unwrap();
    assert_eq!(held["revision"], "old");
    assert_eq!(held["code"]["text"], "1\tfn alpha() { beta() }\n");
    assert_eq!(held["revisions"]["one"], "old");
    drop(v);
    let live = r
        .query(Some("one"), "node", &json!({"file":"lib.rs","limit":1}))
        .unwrap();
    assert_eq!(live["revision"], "new");
    assert_eq!(live["code"]["text"], "1\tNEW\n");
}
#[test]
fn unrelated_sqlite_db_not_modified() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("other.db");
    let db = rusqlite::Connection::open(&p).unwrap();
    db.execute("CREATE TABLE unrelated(a INTEGER)", []).unwrap();
    drop(db);
    assert!(Store::open(&p).is_err());
    assert!(Store::open_read_only(&p).is_err());
    let db = rusqlite::Connection::open(&p).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM sqlite_schema WHERE name='repo'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}
#[test]
fn maintenance_keeps_full_text_row_ids_correct() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("graph.db");
    let mut s = Store::open(&p).unwrap();
    s.replace(&fixture("obsolete", "1")).unwrap();
    s.replace(&fixture("kept", "1")).unwrap();
    s.drop_repo("obsolete").unwrap();
    drop(s);
    let db = rusqlite::Connection::open(&p).unwrap();
    db.execute_batch("VACUUM").unwrap();
    drop(db);
    let s = Store::open_read_only(&p).unwrap();
    let response = q(&s, "kept", "search", json!({"query":"alp"}));
    assert_eq!(response["nodes"][0]["id"], "a");
}

#[test]
fn search_type_alias_and_handwritten_before_generated() {
    let mut db = Store::memory().unwrap();
    let mut s = fixture("one", "1");
    for (path, id) in [("a.pb.go", "g"), ("z.go", "h")] {
        let mut n = node(id, "Data", path, 1);
        n.kind = "type_alias".into();
        s.files.push(GraphFile {
            path: path.into(),
            nodes: vec![n],
            ..Default::default()
        })
    }
    db.replace(&s).unwrap();
    let v = q(&db, "one", "search", json!({"query":"Data","kind":"type"}));
    assert_eq!(v["nodes"][0]["id"], "h");
    assert_eq!(v["nodes"][1]["id"], "g");
}

#[test]
fn provenance_never_crosses_repo_or_revision_and_replacement_clears_it() {
    let mut store = Store::memory().unwrap();
    for repo in ["left", "right"] {
        store
            .replace(&Snapshot {
                repo: repo.into(),
                revision: "one".into(),
                ..Default::default()
            })
            .unwrap();
    }
    let p = serde_json::json!({"origin":"gitObject","commit":"marker"});
    assert!(store.set_provenance("missing", "one", &p).is_err());
    assert!(store.set_provenance("left", "past", &p).is_err());
    store.set_provenance("left", "one", &p).unwrap();
    let q = |s: &Store, r| {
        s.query(Some(r), "status", &serde_json::json!({})).unwrap()["provenance"].clone()
    };
    assert_eq!(q(&store, "left"), p);
    assert_eq!(q(&store, "right"), serde_json::Value::Null);
    store
        .replace(&Snapshot {
            repo: "left".into(),
            revision: "two".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(q(&store, "left"), serde_json::Value::Null);
    assert!(store.set_provenance("left", "one", &p).is_err());
}

#[test]
fn typed_tool_arguments_paths_and_limits_are_rejected_or_truncated_explicitly() {
    let mut store = Store::memory().unwrap();
    let mut snap = fixture("one", "1");
    snap.files.push(GraphFile {
        path: "test/alpha_spec.py".into(),
        language: "python".into(),
        nodes: vec![node("test", "smoke_test", "test/alpha_spec.py", 1)],
        ..Default::default()
    });
    store.replace(&snap).unwrap();
    let q = |name, params| store.query(Some("one"), name, &params);
    for (name, args) in [
        ("other", json!({})),
        ("status", json!([])),
        ("node", json!({})),
        ("search", json!({"query":7})),
        ("search", json!({"query":"x".repeat(4097)})),
        ("search", json!({"query":"  "})),
        ("search", json!({"query":"abc","limit":-1})),
        ("node", json!({"file":"lib.rs","symbolsOnly":"yes"})),
        ("files", json!({"format":"yaml"})),
        ("files", json!({"pattern":"["})),
        ("affected", json!({})),
        ("affected", json!({"files":[null]})),
        ("affected", json!({"files":["../x"]})),
        ("affected", json!({"files":[],"depth":11})),
        ("affected", json!({"files":[],"depth":"1"})),
        ("affected", json!({"files":[],"filter":7})),
    ] {
        assert!(
            q(name, args.clone()).is_err(),
            "unexpected acceptance: {name} {args}"
        );
    }
    let flat = q(
        "files",
        json!({"format":"flat","includeMetadata":false,"limit":1}),
    )
    .unwrap();
    assert_eq!(flat["files"], json!(["src/lib.rs"]));
    assert_eq!(flat["truncated"], true);
    let grouped = q(
        "files",
        json!({"format":"grouped","pattern":"*.py","maxDepth":2}),
    )
    .unwrap();
    assert_eq!(grouped["groups"]["python"][0]["path"], "test/alpha_spec.py");
    assert!(grouped["groups"]["rust"].is_null());
    let tree = q("files", json!({"path":"src","maxDepth":0})).unwrap();
    assert_eq!(tree["directories"]["src"][0]["path"], "src/lib.rs");
    assert_eq!(
        q("files", json!({"maxDepth":0})).unwrap()["files"],
        json!([])
    );
    let syms = q("node", json!({"file":"./src/lib.rs","symbolsOnly":true})).unwrap();
    assert_eq!(syms["nodes"].as_array().unwrap().len(), 3);
    assert!(syms.get("code").is_none());
    let a=q("affected",json!({"files":["./test/alpha_spec.py","test/alpha_spec.py","not-here"],"filter":"**/*spec.py"})).unwrap();
    assert_eq!(a["affectedTests"], json!(["test/alpha_spec.py"]));
    assert_eq!(a["missingFiles"], json!(["not-here"]));
    let empty = q("explore", json!({"query":"alpha","maxFiles":0})).unwrap();
    assert_eq!(empty["nodes"], json!([]));
    assert_eq!(empty["truncated"], true);
}
#[test]
fn malformed_snapshot_is_rolled_back_at_every_persistence_layer() {
    let mut store = Store::memory().unwrap();
    let good = fixture("one", "a");
    store.replace(&good).unwrap();
    for variant in 0..7 {
        let mut bad = fixture("one", "b");
        match variant {
            0 => bad.files[0].path = "../outside".into(),
            1 => bad.files[0].nodes[0].id.clear(),
            2 => bad.files[0].nodes[0].start_line = 0,
            3 => bad.files[0].nodes[1].end_line = 1,
            4 => bad.files[0].nodes[1].id = "a".into(),
            5 => bad.files[0].references.push(Reference {
                from_node_id: "no-such-source".into(),
                ..Default::default()
            }),
            _ => bad.files[0].edges.push(edge("a", "unstored")),
        }
        assert!(store.replace_if_revision(&bad, Some("a")).is_err());
        assert_eq!(store.snapshot("one").unwrap(), Some(good.clone()));
    }
    let raw = vec![
        ("repeated".into(), good.files[0].clone()),
        ("repeated".into(), good.files[0].clone()),
    ];
    assert!(store
        .replace_with_cache(&fixture("one", "b"), Some("a"), &raw)
        .is_err());
    assert!(store.raw_cache("one").unwrap().is_empty());
    assert_eq!(store.revision("one").unwrap().as_deref(), Some("a"));
}
#[test]
fn reader_cannot_mutate_v4_and_v3_migrates_without_fabricated_revision() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("graph");
    let mut db = Store::open(&path).unwrap();
    db.replace(&fixture("one", "1")).unwrap();
    drop(db);
    let v = rusqlite::Connection::open(&path).unwrap();
    v.execute_batch("DROP TABLE provenance; PRAGMA user_version=3;")
        .unwrap();
    drop(v);
    assert!(Store::open_read_only(&path).is_err());
    drop(Store::open(&path).unwrap());
    let mut reader = Store::open_read_only(&path).unwrap();
    assert!(reader.drop_repo("one").is_err());
    assert!(reader.replace(&fixture("one", "2")).is_err());
    assert!(reader.set_provenance("one", "1", &json!({})).is_err());
    assert_eq!(
        q(&reader, "one", "status", json!({}))["provenance"],
        Value::Null
    );
}

#[test]
fn exact_duplicate_edges_do_not_inflate_counts_or_force_false_truncation() {
    let mut db = Store::memory().unwrap();
    let mut input = fixture("duplicate", "before");
    let pair = edge("a", "b");
    let other = edge("a", "c");
    input.files[0].edges = vec![pair.clone(); 128];
    input.files[0].edges.push(other.clone());
    db.replace(&input).unwrap();
    let normalized = db.snapshot("duplicate").unwrap().unwrap();
    assert_eq!(normalized.files[0].edges, vec![pair.clone(), other]);
    assert_eq!(
        q(&db, "duplicate", "status", json!({}))["counts"]["explicitEdges"],
        2
    );
    let walk = q(&db, "duplicate", "callees", json!({"symbol":"a","limit":2}));
    assert_eq!(walk["truncated"], false);
    assert_eq!(walk["edges"].as_array().unwrap().len(), 2);
    let targets: std::collections::BTreeSet<_> = walk["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            assert_eq!(e["kind"], "calls");
            assert_eq!(e["from"], json!({"repo":"duplicate","id":"a"}));
            e["to"]["id"].as_str().unwrap()
        })
        .collect();
    assert_eq!(targets, ["b", "c"].into_iter().collect());
    // An actual FK error late in the new publication may not delete the previous normalized graph.
    input.revision = "bad".into();
    input.files[0].edges.push(edge("a", "missing"));
    assert!(db.replace_if_revision(&input, Some("before")).is_err());
    assert_eq!(db.snapshot("duplicate").unwrap(), Some(normalized));
}

#[test]
fn distinct_edge_evidence_scope_and_optional_coordinates_survive_repeat_publication() {
    let mut db = Store::memory().unwrap();
    let mut input = fixture("scope", "1");
    let e = edge("a", "b");
    let variants = vec![
        e.clone(),
        Edge {
            metadata: json!({"basis":"returns exact imported type"}),
            ..e.clone()
        },
        Edge {
            metadata: json!({"basis":"signature","at":1}),
            ..e.clone()
        },
        Edge {
            provenance: "scip".into(),
            ..e.clone()
        },
        Edge {
            line: None,
            ..e.clone()
        },
        Edge {
            line: Some(0),
            ..e.clone()
        },
        Edge {
            column: Some(0),
            ..e.clone()
        },
        Edge {
            kind: "references".into(),
            ..e.clone()
        },
        Edge {
            source: "c".into(),
            ..e.clone()
        },
        Edge {
            target: "c".into(),
            ..e.clone()
        },
    ];
    input.files[0].edges = variants
        .iter()
        .flat_map(|x| [x.clone(), x.clone()])
        .collect();
    // Same typed link attributed to a different contributing file remains separate.
    input.files.push(GraphFile {
        path: "registry.rs".into(),
        edges: vec![e.clone(), e],
        ..Default::default()
    });
    let mut peer = input.clone();
    peer.repo = "peer".into();
    db.replace(&peer).unwrap();
    for rev in ["1", "2"] {
        input.revision = rev.to_owned();
        db.replace(&input).unwrap();
        let stored = db.snapshot("scope").unwrap().unwrap();
        assert_eq!(stored.files[0].edges, variants);
        assert_eq!(stored.files[1].edges.len(), 1);
        assert_eq!(
            q(&db, "scope", "status", json!({}))["counts"]["explicitEdges"],
            variants.len() + 1
        );
    }
    assert_eq!(db.snapshot("peer").unwrap().unwrap().revision, "1");
    assert_eq!(
        q(&db, "peer", "status", json!({}))["counts"]["explicitEdges"],
        variants.len() + 1
    );
}

#[test]
fn ambiguous_neighbors_stay_rooted_and_share_a_total_budget() {
    let mut store = Store::memory().unwrap();
    let mut s = Snapshot {
        repo: "one".into(),
        revision: "one".into(),
        ..Default::default()
    };
    for i in 0..11 {
        let path = format!("area{i:02}/module.rs");
        let id = format!("root{i}");
        let mut f = GraphFile {
            path: path.clone(),
            language: "rust".into(),
            ..Default::default()
        };
        f.nodes.push(node(&id, "shared", &path, 1));
        for j in 0..4 {
            let from = format!("caller{i}_{j}");
            f.nodes.push(node(&from, &from, &path, j + 2));
            f.edges.push(edge(&from, &id));
        }
        s.files.push(f)
    }
    store.replace(&s).unwrap();
    let check = |limit: usize, ng: usize, nodes: usize| {
        let v = q(
            &store,
            "one",
            "callers",
            json!({"symbol":"shared","limit":limit}),
        );
        assert_eq!(v["ambiguous"], true);
        assert_eq!(v["groupsTruncated"], true);
        assert_eq!(v["matchesTruncated"], false);
        assert_eq!(v["truncated"], true);
        let groups = v["groups"].as_array().unwrap();
        assert_eq!(groups.len(), ng);
        let mut total = 0;
        for g in groups {
            let root = &g["root"];
            let ns = g["nodes"].as_array().unwrap();
            total += ns.len();
            assert!(ns.iter().all(|n| n["filePath"] == root["filePath"]));
            for e in g["edges"].as_array().unwrap() {
                assert_eq!(e["to"]["id"], root["id"]);
                assert!(ns.iter().any(|n| n["id"] == e["from"]["id"]));
            }
        }
        assert_eq!(total, nodes);
    };
    check(0, 0, 0);
    check(2, 2, 2);
    check(17, 8, 17);
    check(256, 8, 32);
    let no = q(
        &store,
        "one",
        "impact",
        json!({"symbol":"shared","file":"wrong.rs"}),
    );
    assert_eq!(no["found"], false);
    assert!(no["groups"].is_null());
}

#[test]
fn repository_file_prefixes_are_lexical_and_cannot_escape_or_leak_through_siblings() {
    let mut db = Store::memory().unwrap();
    let mut s = fixture("one", "1");
    s.files.extend(
        ["src-next/other.rs", "src/nested/more.rs", "t/smoke.rs"].map(|p| GraphFile {
            path: p.into(),
            ..Default::default()
        }),
    );
    db.replace(&s).unwrap();
    for p in ["", ".", "/", "//", ".//", "\\"] {
        assert_eq!(
            q(&db, "one", "files", json!({"path":p}))["files"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
    }
    for p in ["/src", "./src", "src/", "src\\.\\", "/src//"] {
        assert_eq!(
            q(
                &db,
                "one",
                "files",
                json!({"path":p,"format":"flat","includeMetadata":false})
            )["files"],
            json!(["src/lib.rs", "src/nested/more.rs"])
        );
    }
    for p in [
        "../src",
        "x/../../src",
        "./c:etc",
        "C:/win",
        "//host/share",
        "\\\\?\\c:\\a",
        "/..",
        "bad\nfile",
        "file:///etc",
        "./https://host/share",
    ] {
        assert!(
            db.query(Some("one"), "files", &json!({"path":p})).is_err(),
            "{p:?}"
        );
    }
}

#[path = "support/batch_checks.rs"]
mod batch_checks;

#[test]
fn task_context_stays_inside_selected_repo_even_when_a_scip_link_exists() {
    let mut store = Store::memory().unwrap();
    let mut sibling = fixture("other", "rev-vendor");
    let symbol = "rust cargo ext 2.0 candidate().";
    sibling.files[0].nodes[0].scip_symbol = Some(symbol.into());
    sibling.files[0].source =
        Some("fn alpha(){/* other_repository_marker */}\nfn beta(){}\nfn gamma(){}\n".into());
    let mut root = fixture("app", "rev-local");
    root.files[0].references.push(Reference {
        from_node_id: "b".into(),
        reference_kind: "calls".into(),
        reference_name: "alpha".into(),
        line: 2,
        column: 3,
        scip_symbol: Some(symbol.into()),
        ..Default::default()
    });
    store.replace(&sibling).unwrap();
    store.replace(&root).unwrap();
    let walk = q(&store, "app", "callees", json!({"symbol":"beta"}));
    assert!(walk["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["to"]["repo"] == "other" && e["provenance"] == "scip"));
    let v = q(
        &store,
        "app",
        "task_context",
        json!({"query":"beta","depth":2}),
    );
    assert!(v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["id"] == "b" && n["entryEvidence"].is_string()));
    assert!(v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|n| n["repo"] == "app"));
    assert!(v["edges"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["from"]["repo"] == "app" && e["to"]["repo"] == "app"));
    assert!(!v.to_string().contains("other_repository_marker"));
    assert_eq!(v["revisions"], json!({"app":"rev-local"}));
}

mod task_context_controls {
    use super::*;
    use std::collections::BTreeSet;

    const REPO: &str = "tasks";
    const ROOT: &str = "dispatchRoot";
    fn source_file(
        id: &str,
        name: &str,
        path: &str,
        source: Option<String>,
        to: &[&str],
    ) -> GraphFile {
        GraphFile {
            path: path.into(),
            language: "rust".into(),
            source,
            nodes: vec![node(id, name, path, 1)],
            edges: to.iter().map(|t| edge(id, t)).collect(),
            ..Default::default()
        }
    }
    fn store(files: Vec<GraphFile>) -> Store {
        let mut store = Store::memory().unwrap();
        store
            .replace(&Snapshot {
                repo: REPO.into(),
                revision: "triggered<&>".into(),
                files,
            })
            .unwrap();
        store
    }
    fn view(store: &Store, args: Value) -> Value {
        q(store, REPO, "task_context", args)
    }
    fn ids(view: &Value) -> BTreeSet<&str> {
        view["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["id"].as_str().unwrap())
            .collect()
    }
    fn assert_connected(view: &Value) {
        let key = |n: &Value| {
            (
                n["repo"].as_str().unwrap().to_string(),
                n["id"].as_str().unwrap().to_string(),
            )
        };
        let keys: BTreeSet<_> = view["nodes"].as_array().unwrap().iter().map(key).collect();
        let roots: BTreeSet<_> = view["entryPoints"]
            .as_array()
            .unwrap()
            .iter()
            .map(key)
            .collect();
        assert!(roots.is_subset(&keys));
        assert_eq!(
            roots,
            view["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|n| n["entryEvidence"].is_string())
                .map(key)
                .collect()
        );
        let pairs: Vec<_> = view["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| (key(&e["from"]), key(&e["to"])))
            .collect();
        assert!(pairs
            .iter()
            .all(|(f, t)| keys.contains(f) && keys.contains(t)));
        let mut reached = roots;
        loop {
            let count = reached.len();
            for (f, t) in &pairs {
                if reached.contains(f) {
                    reached.insert(t.clone());
                }
                if reached.contains(t) {
                    reached.insert(f.clone());
                }
            }
            if reached.len() == count {
                break;
            }
        }
        assert_eq!(
            reached, keys,
            "related code must retain a visible path from an entry"
        );
        assert!(serde_json::to_vec(view).unwrap().len() <= 25_000);
    }
    #[test]
    fn checkout_context_accepts_only_selected_digest_matched_source() {
        use cg_core::task_context::CheckoutSample;
        use sha2::{Digest, Sha256};
        let text="fn selectedCheckoutRoot() { /* MATCHED */ }\n";
        let hash=format!("{:x}",Sha256::digest(text.as_bytes()));
        let mut f=source_file("selected","selectedCheckoutRoot","selected.rs",None,&[]);
        f.content_hash=hash.clone();
        let db=store(vec![f]);
        let pinned=db.read_view().unwrap();
        let args=json!({"query":"selectedCheckoutRoot","maxCodeBlocks":1,"maxCodeBlockSize":120});
        let mut reads=0;
        let v=pinned.task_context_from_checkout(REPO,&args,|path,expected| {
            assert_eq!(path,"selected.rs");
            assert_eq!(expected,hash);
            reads+=1;
            Ok(CheckoutSample::Matched(text.into()))
        }).unwrap();
        assert_eq!(reads,1);
        assert_eq!(v["revision"],"triggered<&>");
        let n=v["nodes"].as_array().unwrap().iter().find(|n| n["id"]=="selected").unwrap();
        assert_eq!(n["code"]["origin"],"verifiedCheckout");
        assert_eq!(n["code"]["checkoutEvidence"],"matched");
        assert!(n["code"]["text"].as_str().unwrap().contains("MATCHED"));
        // The adapter cannot convert a nonmatching sample to a verified result.
        let error=pinned.task_context_from_checkout(REPO,&args,|_,_| {
            Ok(CheckoutSample::Matched(text.replace("MATCHED","CHANGED")))
        }).unwrap_err();
        assert!(error.to_string().contains("checkout sample differs from indexed digest"));
        for a in [
            json!({"query":"selectedCheckoutRoot","includeCode":false}),
            json!({"query":"selectedCheckoutRoot","maxNodes":0}),
            json!({"query":"selectedCheckoutRoot","maxCodeBlocks":0}),
            json!({"query":"selectedCheckoutRoot","maxCodeBlockSize":0}),
            json!({"query":"   "}),
        ] {
            pinned.task_context_from_checkout(REPO,&a,|_,_| panic!("source was requested")).unwrap();
        }
        let default=pinned.query(Some(REPO),"task_context",&args).unwrap();
        assert!(!default.to_string().contains("MATCHED"));
        assert!(pinned.query(Some(REPO),"task_context",&json!({
            "query":"selectedCheckoutRoot","checkoutSource":"/foreign"
        })).is_err());
    }

    #[test]
    fn task_context_real_depth_code_and_utf8_limits_are_independent() {
        let db = store(vec![
            source_file(
                "root",
                ROOT,
                "entry.rs",
                Some("/* 雪雪雪雪雪雪雪雪 */ fn dispatchRoot() { verifyPolicy(); }".into()),
                &["middle"],
            ),
            source_file(
                "middle",
                "verifyPolicy",
                "policy.rs",
                Some("fn verifyPolicy() { persistRecord(); }".into()),
                &["leaf"],
            ),
            source_file(
                "leaf",
                "persistRecord",
                "persistence.rs",
                Some("fn persistRecord() {}".into()),
                &[],
            ),
            source_file(
                "unrelated",
                "separateWidget",
                "widget.rs",
                Some("unrelated marker".into()),
                &[],
            ),
        ]);
        for (depth, expected) in [
            (0, vec!["root"]),
            (1, vec!["root", "middle"]),
            (2, vec!["root", "middle", "leaf"]),
        ] {
            let v = view(
                &db,
                json!({"query":ROOT,"depth":depth,"maxCodeBlocks":1,"maxCodeBlockSize":11}),
            );
            assert_eq!(ids(&v), expected.into_iter().collect());
            assert_eq!(v["depthLimit"], depth);
            let ns = v["nodes"].as_array().unwrap();
            let root = ns.iter().find(|n| n["id"] == "root").unwrap();
            assert_eq!(root["code"]["text"], "1\t/* 雪\n");
            assert_eq!(root["code"]["byteTruncated"], true);
            assert_eq!(root["code"]["origin"], "indexedSnapshot");
            assert_eq!(
                ns.iter()
                    .filter(|n| n["code"]["text"].as_str().is_some_and(|s| !s.is_empty()))
                    .count(),
                1
            );
            assert_eq!(v["truncated"], true);
            assert_connected(&v);
        }
        let no_code = view(&db, json!({"query":ROOT,"depth":2,"includeCode":false}));
        assert_eq!(
            ids(&no_code),
            ["root", "middle", "leaf"].into_iter().collect()
        );
        assert_eq!(no_code["includeCode"], false);
        assert!(no_code["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n.get("code").is_none()));
        assert_connected(&no_code);
        let capped = view(
            &db,
            json!({"query":ROOT,"depth":2,"maxNodes":1,"maxCodeBlocks":0}),
        );
        assert_eq!(ids(&capped), ["root"].into_iter().collect());
        assert_eq!(capped["edges"], json!([]));
        assert_eq!(capped["truncated"], true);
        assert_connected(&capped);
        let zero = view(&db, json!({"query":ROOT,"maxNodes":0,"maxCodeBlockSize":0}));
        assert_eq!(zero["nodes"], json!([]));
        assert_eq!(zero["entryPoints"], json!([]));
        assert_connected(&zero);
        for bad in [
            json!({"query":ROOT,"maxNodes":33}),
            json!({"query":ROOT,"depth":3}),
            json!({"query":ROOT,"maxCodeBlocks":9}),
            json!({"query":ROOT,"maxCodeBlockSize":4097}),
            json!({"query":ROOT,"maxCodeBlockSize":-1}),
            json!({"query":ROOT,"depth":1.5}),
            json!({"query":ROOT,"includeCode":"false"}),
            json!({"query":ROOT,"checkout":"."}),
        ] {
            assert!(db.query(Some(REPO), "task_context", &bad).is_err(), "{bad}");
        }
        assert!(db.query(Some(REPO), "task_context", &json!({})).is_err());
        let blank = view(&db, json!({"query":"  ","includeCode":true}));
        assert_eq!(blank["entryPoints"], json!([]));
        assert_eq!(blank["truncated"], false);
        assert!(cg_core::task_context::markdown(&blank)
            .unwrap()
            .contains("No displayable source blocks"));
    }

    #[test]
    fn task_context_rejects_unavailable_protected_and_oversized_retained_source() {
        let oversize = source_file(
            "large",
            "largePayload",
            "large.rs",
            Some(format!(
                "fn largePayload() {{ /* {} */ }}",
                "x".repeat(256 * 1024)
            )),
            &[],
        );
        let missing = source_file("missing", "unretainedPayload", "missing.rs", None, &[]);
        let mut protected = source_file(
            "secret",
            "settingKey",
            "settings.yaml",
            Some("settingKey: PRIVATE_CONFIG_TEST_VALUE".into()),
            &[],
        );
        protected.language = "yaml".into();
        protected.nodes[0].language = "yaml".into();
        protected.nodes[0].kind = "constant".into();
        protected.nodes[0].signature = Some("PRIVATE_CONFIG_TEST_VALUE".into());
        let mut long_id = source_file(
            "normal",
            "externalIdentity",
            "external.rs",
            Some("fn externalIdentity(){}".into()),
            &[],
        );
        long_id.nodes[0].id = "x".repeat(1025);
        // A legacy constant with no structural-key provenance blocks
        // navigation across the entire archive, even for an unrelated symbol.
        let legacy = store(vec![
            protected,
            source_file(
                "ordinary",
                "ordinarySymbol",
                "ordinary.rs",
                Some("fn ordinarySymbol() {}".into()),
                &[],
            ),
        ]);
        for query in ["settingKey", "ordinarySymbol"] {
            let error = legacy
                .query(Some(REPO), "task_context", &json!({"query":query}))
                .unwrap_err()
                .to_string();
            assert!(error.contains("navigation withheld: legacy unverified configuration keys"));
            assert!(!error.contains("PRIVATE_CONFIG_TEST_VALUE"));
        }
        let db = store(vec![oversize, missing, long_id]);
        for (query, id, reason) in [
            (
                "largePayload",
                "large",
                "indexed file exceeds context source limit",
            ),
            ("unretainedPayload", "missing", "source not retained"),
        ] {
            let v = view(&db, json!({"query":query}));
            let n = v["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == id)
                .unwrap();
            assert_eq!(n["code"], json!({"available":false,"reason":reason}));
            assert!(!v.to_string().contains("PRIVATE_CONFIG_TEST_VALUE"));
            let md = cg_core::task_context::markdown(&v).unwrap();
            assert!(md.contains("No displayable source blocks"));
            assert!(!md.contains("PRIVATE_CONFIG_TEST_VALUE"));
            assert_connected(&v);
        }
        let v = view(&db, json!({"query":"externalIdentity"}));
        assert_eq!(v["nodes"], json!([]));
        assert_eq!(v["truncated"], true);
        assert_connected(&v);
    }

    #[test]
    fn task_context_compact_budget_prunes_generated_metadata_without_orphan_links() {
        // Many same-named generated bindings with long type signatures are a
        // normal high-fanout retrieval stressor. Use real stored declarations.
        let mut files = Vec::new();
        for group in 0..4 {
            let path = format!("src/group{group}.rs");
            let mut rows = Vec::new();
            let mut links = Vec::new();
            let mut body = String::new();
            for i in 0..6 {
                let id = format!("binding{group}-{i}");
                let mut n = node(&id, "buildReport", &path, i + 1);
                n.qualified_name = format!(
                    "{}::group{group}::binding{i}::buildReport",
                    "LongNamespace::".repeat(60)
                );
                n.signature = Some(format!(
                    "buildReport({}) -> Result<(), Error>",
                    (0..30)
                        .map(|p| format!("arg{p}: LongGeneratedType"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                rows.push(n);
                if i > 0 {
                    links.push(edge(&format!("binding{group}-{}", i - 1), &id));
                }
                body.push_str(&format!(
                    "mod binding{i} {{ fn buildReport() {{ /* {} */ }} }}\n",
                    "雪\\\"".repeat(500)
                ));
            }
            files.push(GraphFile {
                path,
                language: "rust".into(),
                source: Some(body),
                nodes: rows,
                edges: links,
                ..Default::default()
            });
        }
        let db = store(files);
        let v = view(
            &db,
            json!({"query":"buildReport","depth":2,"maxNodes":32,"maxCodeBlocks":8,"maxCodeBlockSize":4096}),
        );
        let ns = v["nodes"].as_array().unwrap();
        assert!(!ns.is_empty());
        assert!(
            ns.len() < 24,
            "the actual metadata should exceed the compact cap before pruning"
        );
        assert!(ns
            .iter()
            .any(|n| n["code"]["reason"] == "context output limit"));
        assert!(ns.iter().all(|n| n["code"]["text"].as_str().is_none()));
        assert_eq!(v["truncated"], true);
        assert_connected(&v);
    }
}
