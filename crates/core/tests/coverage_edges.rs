//! Boundary contracts exercised via the same published-snapshot API used by MCP.
use anyhow::Result;
use cg_core::{Edge, GraphFile, Node, Reference, Snapshot, Store};
use rusqlite::Connection;
use serde_json::{json, Value};

fn node(path: &str, id: &str, name: &str, kind: &str, line: u32) -> Node {
    Node {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        file_path: path.into(),
        language: "rust".into(),
        qualified_name: format!("crate::Outer::{name}"),
        start_line: line,
        end_line: line,
        ..Default::default()
    }
}
fn file(path: &str, nodes: Vec<Node>) -> GraphFile {
    GraphFile {
        path: path.into(),
        language: "rust".into(),
        nodes,
        ..Default::default()
    }
}
fn edge(src: &str, dst: &str, kind: &str) -> Edge {
    Edge {
        source: src.into(),
        target: dst.into(),
        kind: kind.into(),
        provenance: "tree-sitter".into(),
        line: Some(1),
        column: Some(0),
        ..Default::default()
    }
}
fn publish(store: &mut Store, id: &str, rev: &str, files: Vec<GraphFile>) -> Result<()> {
    store.replace(&Snapshot {
        repo: id.into(),
        revision: rev.into(),
        files,
    })
}
fn q(s: &Store, id: &str, tool: &str, args: Value) -> Value {
    s.query(Some(id), tool, &args).unwrap()
}
fn values<'a>(v: &'a Value, k: &str) -> Vec<&'a str> {
    v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n[k].as_str().unwrap())
        .collect()
}

#[test]
fn containers_cost_zero_but_inheritance_is_impact_not_a_direct_caller() -> Result<()> {
    let mut store = Store::memory()?;
    let p = "src/model.rs";
    let mut f = file(
        p,
        vec![
            node(p, "cl", "Bank", "class", 1),
            node(p, "m", "pay", "method", 2),
            node(p, "helper", "run", "function", 3),
            node(p, "sub", "Retail", "class", 4),
        ],
    );
    f.edges = vec![
        edge("cl", "m", "contains"),
        edge("helper", "m", "function_ref"),
        edge("sub", "cl", "extends"),
    ];
    publish(&mut store, "models", "one", vec![f])?;
    let impacted = q(
        &store,
        "models",
        "impact",
        json!({"symbol":"Bank","depth":1}),
    );
    for (name, depth) in [("pay", 0), ("run", 1), ("Retail", 1)] {
        assert!(
            impacted["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["name"] == name && n["depth"] == depth),
            "{impacted}"
        );
    }
    assert!(
        q(&store, "models", "callers", json!({"symbol":"Bank"}))["edges"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let direct = q(
        &store,
        "models",
        "callers",
        json!({"symbol":"Outer.pay","file":"./src/model.rs"}),
    );
    assert_eq!(values(&direct, "id"), vec!["helper"]);
    assert_eq!(direct["edges"][0]["kind"], "references");
    assert_eq!(
        q(&store, "models", "node", json!({"symbol":"pay","line":99}))["nodes"],
        json!([])
    );
    Ok(())
}

#[test]
fn ambiguous_same_name_files_and_symbols_publish_explicit_output_caps() -> Result<()> {
    let mut store = Store::memory()?;
    let mut files = vec![];
    for i in 0..70 {
        let p = format!("p{i:02}/common.rs");
        let mut n = node(&p, &format!("n{i:02}"), "shared", "function", 1);
        n.signature = Some("ab🌍".repeat(300));
        let mut f = file(&p, vec![n]);
        f.source = Some("🌍".repeat(1350));
        files.push(f);
    }
    let p = "all.rs";
    let many = (0..257)
        .map(|i| node(p, &format!("many{i:03}"), "same_file", "function", i + 1))
        .collect();
    files.push(file(p, many));
    publish(&mut store, "scope", "one", files)?;
    let v = q(&store, "scope", "node", json!({"file":"common.rs"}));
    assert_eq!(v["ambiguous"], true);
    assert_eq!(v["truncated"], true);
    assert_eq!(v["files"].as_array().unwrap().len(), 64);
    let list = q(&store, "scope", "callers", json!({"symbol":"shared"}));
    assert_eq!(list["matches"].as_array().unwrap().len(), 64);
    assert_eq!(list["truncated"], true);
    let syms = q(
        &store,
        "scope",
        "node",
        json!({"symbol":"shared","includeCode":true}),
    );
    assert_eq!(syms["nodes"].as_array().unwrap().len(), 64);
    assert_eq!(syms["truncated"], true);
    assert!(syms["nodes"][0]["signature"].as_str().unwrap().len() <= 800);
    let symbols = q(
        &store,
        "scope",
        "node",
        json!({"file":"all.rs","symbolsOnly":true}),
    );
    assert_eq!(symbols["truncated"], true);
    assert_eq!(symbols["nodes"].as_array().unwrap().len(), 256);
    let context = q(
        &store,
        "scope",
        "explore",
        json!({"query":"shared","maxFiles":50}),
    );
    assert_eq!(context["truncated"], true);
    assert!(context["sourceBytes"].as_u64().unwrap() <= 24576);
    assert!(context["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["code"]["reason"] == "context byte budget"));
    let exact = q(
        &store,
        "scope",
        "node",
        json!({"file":"p00/common.rs","offset":20}),
    );
    assert_eq!(exact["code"]["text"], "");
    assert_eq!(exact["code"]["endLine"], Value::Null);
    Ok(())
}

#[test]
fn only_complete_unambiguous_scip_ids_link_across_repo_in_both_directions() -> Result<()> {
    let mut s = Store::memory()?;
    let p = "a.rs";
    let r = "b.rs";
    let ids = [
        "",
        "local x",
        " cargo p 1 a#",
        "x  p 1 a#",
        "x cargo  1 a#",
        "x cargo p  a#",
        "x cargo p 1",
        "x cargo p 1  ",
        "x . p 1 outer#",
        "x cargo p 1 Outer#",
    ];
    let defs = ids
        .iter()
        .enumerate()
        .map(|(i, key)| {
            let mut n = node(p, &format!("def{i}"), &format!("t{i}"), "function", 1);
            n.scip_symbol = Some(key.to_string());
            n
        })
        .collect();
    publish(&mut s, "supplier", "1", vec![file(p, defs)])?;
    let mut consumer = file(r, vec![node(r, "c", "consume", "function", 1)]);
    consumer.references = ids
        .iter()
        .enumerate()
        .map(|(i, key)| Reference {
            from_node_id: "c".into(),
            reference_kind: "calls".into(),
            scip_symbol: Some(key.to_string()),
            line: i as u32 + 1,
            column: 0,
            ..Default::default()
        })
        .collect();
    publish(&mut s, "consumer", "2", vec![consumer])?;
    let called = q(&s, "consumer", "callees", json!({"symbol":"consume"}));
    assert_eq!(values(&called, "id"), vec!["def9"]);
    for i in 0..ids.len() {
        let incoming = q(
            &s,
            "supplier",
            "callers",
            json!({"symbol":format!("def{i}")}),
        );
        assert_eq!(
            values(&incoming, "name"),
            if i == 9 { vec!["consume"] } else { vec![] }
        );
    }
    let mut fork = s.snapshot("supplier")?.unwrap();
    fork.repo = "duplicate".into();
    s.replace(&fork)?;
    for repo in ["supplier", "duplicate"] {
        assert_eq!(
            q(&s, repo, "callers", json!({"symbol":"def9"}))["nodes"],
            json!([])
        );
    }
    assert_eq!(
        q(&s, "consumer", "callees", json!({"symbol":"consume"}))["nodes"],
        json!([])
    );
    Ok(())
}

#[test]
fn migration_rolls_back_after_backfill_error_and_preserves_a_future_schema() -> Result<()> {
    let t = tempfile::tempdir()?;
    let db = t.path().join("v2");
    let conn = Connection::open(&db)?;
    conn.execute_batch(include_str!("../src/schema.sql"))?;
    conn.execute_batch("PRAGMA user_version=2; INSERT INTO repo VALUES('old','r',1); INSERT INTO file VALUES('old','a','','{}','retained',0),('old','b','','{}',X'FF',1);")?;
    conn.pragma_update(None, "application_id", 0x43475253u32)?;
    assert!(Store::open(&db).is_err());
    assert!(Store::open_read_only(&db).is_err());
    let version = || conn.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0));
    assert_eq!(version()?, 2);
    let residual: i32 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_schema WHERE name IN ('text_map','text_fts','provenance')",
        [],
        |r| r.get(0),
    )?;
    assert_eq!(residual, 0);
    conn.execute("UPDATE file SET source=NULL WHERE path='b'", [])?;
    let migrated = Store::open(&db)?;
    assert_eq!(
        q(&migrated, "old", "text_search", json!({"query":"reta"}))["indexedSourceFiles"],
        1
    );
    drop(migrated);
    assert_eq!(version()?, 4);
    conn.pragma_update(None, "user_version", 923)?;
    assert!(Store::open(&db).is_err());
    assert!(Store::open_read_only(&db).is_err());
    assert_eq!(version()?, 923);
    Ok(())
}

#[test]
fn invalid_persisted_metadata_errors_instead_of_becoming_an_empty_hit() -> Result<()> {
    let t = tempfile::tempdir()?;
    let db = t.path().join("graph");
    let mut s = Store::open(&db)?;
    let p = "lib.rs";
    let f = file(p, vec![node(p, "core", "pin", "function", 1)]);
    s.replace_with_cache(
        &Snapshot {
            repo: "bad".into(),
            revision: "one".into(),
            files: vec![f.clone()],
        },
        None,
        &[("key".into(), f.clone())],
    )?;
    publish(&mut s, "good", "two", vec![f])?;
    let writer = Connection::open(&db)?;
    writer.execute_batch("UPDATE file SET data='not JSON' WHERE repo='bad'; UPDATE raw_cache SET data='not JSON' WHERE repo='bad'; UPDATE node SET data='null' WHERE repo='bad'")?;
    assert!(s.snapshot("bad").is_err());
    assert!(s.raw_cache("bad").is_err());
    assert!(s
        .query(Some("bad"), "search", &json!({"query":"pin"}))
        .is_err());
    assert_eq!(
        q(&s, "good", "search", json!({"query":"pin"}))["nodes"][0]["id"],
        "core"
    );
    assert_eq!(s.snapshot("good")?.unwrap().revision, "two");
    Ok(())
}

#[test]
fn disambiguates_structured_filters_generated_symbols_and_quoted_path() -> Result<()> {
    let mut s = Store::memory()?;
    let mut fs = vec![];
    for (i, p) in [
        "src/main logic.rs",
        "gen/mock_store.go",
        "gen/model.pb.ts",
        "gen/model_pb.js",
        "gen/model.gen.jsx",
        "gen/model.generated.ts",
        "gen/route.g.cs",
    ]
    .into_iter()
    .enumerate()
    {
        fs.push(file(
            p,
            vec![node(
                p,
                &format!("id{i}"),
                "parseHTTPHeaders",
                "function",
                1,
            )],
        ));
    }
    publish(&mut s, "code", "one", fs)?;
    let exact = q(&s, "code", "search", json!({"query":"parseHTTPHeaders"}));
    assert_eq!(exact["nodes"][0]["filePath"], "src/main logic.rs");
    assert_eq!(exact["nodes"].as_array().unwrap().len(), 7);
    let filtered = q(
        &s,
        "code",
        "search",
        json!({"query":"path:\"main logic\"  kind:function lang:rust HEADERS"}),
    );
    assert_eq!(values(&filtered, "id"), vec!["id0"]);
    let or = q(
        &s,
        "code",
        "search",
        json!({"query":"path:mock_store path:model.gen.jsx"}),
    );
    assert_eq!(or["nodes"].as_array().unwrap().len(), 2);
    assert_eq!(
        q(&s, "code", "search", json!({"query":"???"}))["nodes"],
        json!([])
    );
    let limited = q(&s, "code", "search", json!({"query":"HTTP","limit":0}));
    assert_eq!(limited["truncated"], true);
    assert_eq!(limited["nodes"], json!([]));
    Ok(())
}

#[test]
fn wide_affected_projection_distinguishes_direct_input_duplicates_from_omitted_rows() -> Result<()>
{
    let mut store = Store::memory()?;
    let p = "src/production.rs";
    let mut filenames = vec![file(p, vec![node(p, "target", "target", "function", 1)])];
    for i in 0..2051 {
        let n = format!("n{i:04}");
        let p = format!("tests/{n}.rs");
        let mut f = file(&p, vec![node(&p, &n, "exercise", "function", 1)]);
        f.edges.push(edge(&n, "target", "calls"));
        filenames.push(f);
    }
    publish(&mut store, "repo", "v1", filenames)?;
    let a = q(
        &store,
        "repo",
        "affected",
        json!({"files":[p,"./tests/n0000.rs",p]}),
    );
    assert_eq!(a["changedFiles"].as_array().unwrap().len(), 2);
    assert_eq!(a["truncated"], true);
    assert_eq!(a["totalDependentsTraversed"], 2048);
    assert_eq!(a["affectedTests"].as_array().unwrap().len(), 2049);
    // Three already-known earliest files consume SQL rows, not discovery budget.
    // Even the sentinel row would not fill the global capacity; there is a
    // real further row outside the SQL LIMIT that must never appear "complete".
    let lookahead = q(
        &store,
        "repo",
        "affected",
        json!({"files":[p,"tests/n0000.rs","tests/n0001.rs","tests/n0002.rs"]}),
    );
    assert_eq!(lookahead["truncated"], true);
    assert_eq!(lookahead["totalDependentsTraversed"], 2046);
    assert!(!lookahead["affectedTests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == "tests/n2050.rs"));
    // Without a duplicate direct input the global discovery budget, not the
    // raw SQL sentinel, must still record overflow.
    let full = q(&store, "repo", "affected", json!({"files":[p]}));
    assert_eq!(full["totalDependentsTraversed"], 2048);
    assert_eq!(full["truncated"], true);
    let mut exact = store.snapshot("repo")?.unwrap();
    exact.revision = "v2".into();
    exact.files.truncate(2050); // target plus precisely 2049 dependents
    store.replace(&exact)?;
    let cap = q(
        &store,
        "repo",
        "affected",
        json!({"files":[p,"tests/n0000.rs"]}),
    );
    assert_eq!(cap["totalDependentsTraversed"], 2048);
    assert_eq!(cap["truncated"], false);
    Ok(())
}

#[test]
fn literal_verification_budget_counts_real_retained_source_bytes_and_narrow_path_recovers_omitted_hit(
) -> Result<()> {
    let mut s = Store::memory()?;
    let mut files = vec![];
    let cap = 16 * 1024 * 1024;
    for i in 0..4 {
        let mut f = file(&format!("large/p{i}.rs"), vec![]);
        f.source = Some(format!(
            "marker\n{}",
            "x".repeat(cap / 4 - "marker\n".len())
        ));
        files.push(f);
    }
    let mut tiny = file("remaining/tiny.rs", vec![]);
    tiny.source = Some("MARKER\n".into());
    files.push(tiny);
    publish(&mut s, "index", "1", files)?;
    let bounded = q(
        &s,
        "index",
        "text_search",
        json!({"query":"marker","limit":100}),
    );
    assert_eq!(bounded["indexedSourceFiles"], 5);
    assert_eq!(bounded["verifiedSourceBytes"], cap);
    assert_eq!(bounded["verifiedCandidateFiles"], 4);
    assert_eq!(bounded["matches"].as_array().unwrap().len(), 4);
    assert_eq!(bounded["truncated"], true);
    let precise = q(
        &s,
        "index",
        "text_search",
        json!({"query":"marker","path":"./remaining/"}),
    );
    assert_eq!(precise["truncated"], false);
    assert_eq!(precise["matches"][0]["file"], "remaining/tiny.rs");
    Ok(())
}

#[test]
fn literal_queries_validate_types_and_boundaries_and_reset_after_sql_error() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let db = tmp.path().join("graph");
    let mut s = Store::open(&db)?;
    let mut f = file("unicode.rs", vec![]);
    let text = format!("{}Straße{}", "Ж".repeat(75), "Ю".repeat(75));
    f.source = Some(text.clone());
    publish(&mut s, "a", "r", vec![f])?;
    for a in [
        json!({"query":null}),
        json!({"query":"a".repeat(257)}),
        json!({"query":"Ж".repeat(128)+"a"}),
        json!({"query":"abc", "path":false}),
        json!({"query":"abc","path":"foo//bar"}),
        json!({"query":"abc","path":"x".repeat(4097)}),
        json!({"query":"abc","path":"./foo\\bar"}),
        json!({"query":"abc","limit":"1"}),
        json!({"query":"abc","limit":0}),
        json!({"query":"abc","limit":101}),
    ] {
        assert!(s.query(Some("a"), "text_search", &a).is_err(), "{a}");
    }
    let hit = &q(
        &s,
        "a",
        "text_search",
        json!({"query":"STRASSE","path":"unicode.rs"}),
    )["matches"][0];
    assert_eq!(hit["columnBytes"], 150);
    assert_eq!(hit["endColumnBytes"], 157);
    assert_eq!(hit["snippetStartColumnBytes"], 22);
    assert_eq!(
        hit["snippet"].as_str().unwrap().chars().count(),
        64 + 6 + 64
    );
    // A logically inconsistent archive (e.g. a bad restore) must not be reported
    // as a successful search with no results. Other query types must still run.
    let raw = Connection::open(db)?;
    raw.execute("UPDATE file SET source=NULL WHERE repo='a'", [])?;
    assert!(s
        .query(Some("a"), "text_search", &json!({"query":"STRASSE"}))
        .is_err());
    assert_eq!(q(&s, "a", "status", json!({}))["revision"], "r");
    Ok(())
}

#[test]
fn exact_held_file_scope_survives_concurrent_publication_and_rust_fallbacks() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("graph.sqlite");
    let mut writer = Store::open(&path)?;
    // An indexed file may hold no matching nodes at all. The path inventory,
    // not candidate rows, decides whether the selector is exact.
    let exact = "src/model.rs";
    let mirror = "mirror/src/model.rs";
    let mut target = node(mirror, "mirror-id", "run", "function", 7);
    target.metadata = json!({"declaredRustPath":"billing::run"});
    let nested = file(mirror, vec![target]);
    publish(
        &mut writer,
        "main",
        "old",
        vec![file(exact, vec![]), nested.clone()],
    )?;
    publish(
        &mut writer,
        "peer",
        "p",
        vec![file(
            exact,
            vec![node(exact, "peer-id", "run", "function", 7)],
        )],
    )?;
    let reader = Store::open_read_only(&path)?;
    let held = reader.read_view()?;
    let requests = [
        "run",
        "mirror-id",
        "crate::billing::run",
        "billing::run",
        "Outer::run",
    ];
    for symbol in requests {
        let miss = held.query(Some("main"), "node", &json!({"symbol":symbol,"file":exact}))?;
        assert_eq!(miss["revision"], "old");
        assert_eq!(miss["nodes"], json!([]), "{symbol}");
        let suffix = held.query(
            Some("main"),
            "node",
            &json!({"symbol":symbol,"file":"model.rs"}),
        )?;
        assert_eq!(values(&suffix, "id"), vec!["mirror-id"], "{symbol}");
    }
    let peer = held.query(Some("peer"), "node", &json!({"symbol":"run","file":exact}))?;
    assert_eq!(values(&peer, "id"), vec!["peer-id"]);
    // Replacing main removes the exact file; a new view can now resolve the
    // suffix. The pinned earlier view cannot be widened by that publication.
    publish(&mut writer, "main", "new", vec![nested])?;
    for symbol in requests {
        let args = json!({"symbol":symbol,"file":exact});
        let old = held.query(Some("main"), "node", &args)?;
        assert_eq!(old["revision"], "old");
        assert_eq!(old["nodes"], json!([]), "{symbol}");
    }
    drop(held);
    for symbol in requests {
        let live = q(
            &reader,
            "main",
            "node",
            json!({"symbol":symbol,"file":exact}),
        );
        assert_eq!(live["revision"], "new");
        assert_eq!(values(&live, "id"), vec!["mirror-id"], "{symbol}");
    }
    Ok(())
}
