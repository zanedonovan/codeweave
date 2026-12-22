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
