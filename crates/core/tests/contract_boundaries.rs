//! End-to-end contracts for externally supplied filters, snapshots, and filesystem databases.
use anyhow::Result;
use cg_core::{GraphFile, Node, Snapshot, Store};
use serde_json::{json, Value};

fn named_file(path: &str, name: &str) -> GraphFile {
    GraphFile {
        path: path.into(),
        language: "rust".into(),
        nodes: vec![Node {
            file_path: path.into(),
            id: path.into(),
            name: name.into(),
            qualified_name: format!("company::ops::{name}"),
            language: "rust".into(),
            start_line: 1,
            end_line: 1,
            kind: "function".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}
fn snap(name: &str, files: Vec<GraphFile>) -> Snapshot {
    Snapshot {
        repo: name.into(),
        revision: "one".into(),
        files,
    }
}
fn q(s: &Store, tool: &str, a: Value) -> Result<Value> {
    s.query(None, tool, &a)
}

#[test]
fn rejected_snapshots_leave_graph_source_cache_and_provenance_intact() -> Result<()> {
    let repo = "app";
    let p = "src/file.rs";
    let mut store = Store::memory()?;
    let mut f = named_file(p, "Before");
    f.source = Some("before correction".into());
    let original = snap(repo, vec![f.clone()]);
    store.replace_with_cache(&original, None, &[("stable".into(), f.clone())])?;
    store.set_provenance(repo, "one", &json!({"origin":"fixture"}))?;
    let bad_paths = [
        "/abs",
        "./relative",
        "have/../escape",
        "bad//leaf",
        "bad\\leaf",
        "nul\0leaf",
    ];
    let mut proposals = Vec::new();
    for path in bad_paths {
        proposals.push((
            snap(repo, vec![named_file(path, "After")]),
            "invalid relative path",
        ));
    }
    for i in 0..4 {
        let mut bad = named_file(p, "After");
        match i {
            0 => bad.nodes[0].file_path = "elsewhere".into(),
            1 => bad.nodes[0].id.clear(),
            2 => bad.nodes[0].start_line = 0,
            _ => bad.nodes[0].end_line = 0,
        }
        proposals.push((snap(repo, vec![bad]), "invalid node"));
    }
    let mut empty_rev = original.clone();
    empty_rev.revision = "\t".into();
    proposals.push((empty_rev, "empty repo or revision"));
    proposals.push((snap(" ", vec![]), "empty repo or revision"));
    let c = store.raw_cache(repo)?;
    for (proposed, message) in proposals {
        let e = store
            .replace_if_revision(&proposed, Some("one"))
            .unwrap_err();
        assert!(
            e.to_string().contains(message),
            "unexpected {e} for {proposed:?}"
        );
        assert_eq!(store.snapshot(repo)?.as_ref(), Some(&original));
        assert_eq!(store.raw_cache(repo)?, c);
        assert_eq!(
            q(&store, "status", json!({}))?["provenance"]["origin"],
            "fixture"
        );
        assert_eq!(
            q(&store, "text_search", json!({"query":"before"}))?["matches"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    // Duplicate raw cache IDs are a late SQL failure, after the replacement graph is inserted.
    let proposed = snap(repo, vec![named_file("new.rs", "After")]);
    let dup = [("same".into(), f.clone()), ("same".into(), f)];
    assert!(store
        .replace_with_cache(&proposed, Some("one"), &dup)
        .is_err());
    assert_eq!(store.snapshot(repo)?.unwrap(), original);
    assert_eq!(store.raw_cache(repo)?, c);
    assert_eq!(
        q(&store, "status", json!({}))?["provenance"]["origin"],
        "fixture"
    );
    Ok(())
}

#[test]
fn file_listing_tracks_relative_depth_glob_scope_grouping_and_limit() -> Result<()> {
    let mut s = Store::memory()?;
    let files = [
        "root.go",
        "src/direct.rs",
        "src/nested/deeper/file.rs",
        "src/nested/only.toml",
        "src/nested/file.rs",
        "src-other/leak.rs",
    ];
    s.replace(&snap(
        "scope",
        files.iter().map(|p| named_file(p, "mark")).collect(),
    ))?;
    let plain = json!({"path":"/src/","maxDepth":0,"format":"flat","includeMetadata":false});
    let direct = q(&s, "files", plain)?;
    assert_eq!(direct["files"], json!(["src/direct.rs"]));
    assert!(direct.get("directories").is_none());
    assert!(direct.get("groups").is_none());
    let pattern = q(
        &s,
        "files",
        json!({"path":"src","maxDepth":1,"pattern":"file.rs","format":"grouped","includeMetadata":false}),
    )?;
    assert_eq!(pattern["groups"]["rust"], json!(["src/nested/file.rs"]));
    assert_eq!(pattern["truncated"], false);
    let absolute_glob = q(
        &s,
        "files",
        json!({"path":"src","pattern":"src/nested/file.rs","format":"tree","includeMetadata":true}),
    )?;
    assert_eq!(
        absolute_glob["directories"]["src/nested"][0],
        json!({"language":"rust","path":"src/nested/file.rs","nodeCount":1})
    );
    assert!(q(
        &s,
        "files",
        json!({"path":"src","pattern":"missing/only.toml"})
    )?["files"]
        .as_array()
        .unwrap()
        .is_empty());
    let capped = q(
        &s,
        "files",
        json!({"path":"src","format":"flat","limit":1,"includeMetadata":false}),
    )?;
    assert_eq!(capped["files"], direct["files"]);
    assert_eq!(capped["truncated"], true);
    for a in [
        json!({"format":"json"}),
        json!({"maxDepth":-1}),
        json!({"pattern":"["}),
        json!({"includeMetadata":"false"}),
        json!({"path":5}),
    ] {
        assert!(q(&s, "files", a.clone()).is_err(), "accepted {a}");
    }
    Ok(())
}

#[test]
fn affected_detects_test_conventions_without_classifying_ordinary_names() -> Result<()> {
    let names = [
        "src/widget.Test.Ts",
        "src/widget.spec.ts",
        "src/widget_test.go",
        "src/test_rules.py",
        "src/rules_test.py",
        "spec/scenario",
        "src/__tests__/plain",
        "src/e2e/smoke",
    ];
    let non = [
        "src/test_rules.rs",
        "src/widget_test.rs",
        "src/widget.testish.ts",
        "src/pretests/plain",
    ];
    let mut s = Store::memory()?;
    s.replace(&snap(
        "r",
        names
            .iter()
            .chain(non.iter())
            .map(|p| named_file(p, "body"))
            .collect(),
    ))?;
    let paths = names.iter().chain(non.iter()).collect::<Vec<_>>();
    let v = q(&s, "affected", json!({"files":paths, "depth":0}))?;
    let mut expected = names;
    expected.sort_unstable();
    assert_eq!(v["affectedTests"], json!(expected));
    assert_eq!(v["missingFiles"], json!([]));
    assert_eq!(v["truncated"], false);
    let v = q(
        &s,
        "affected",
        json!({"files":[" ./src\\test_rules.py ","src/test_rules.py","missing_test.go","src/widget_test.rs"],"filter":"**/*.rs"}),
    )?;
    assert_eq!(v["affectedTests"], json!(["src/widget_test.rs"]));
    assert_eq!(
        v["changedFiles"],
        json!(["missing_test.go", "src/test_rules.py", "src/widget_test.rs"])
    );
    assert_eq!(v["missingFiles"], json!(["missing_test.go"]));
    for args in [
        json!({"files":[1]}),
        json!({"files":[" "]}),
        json!({"files":["/root"]}),
        json!({"files":["a".repeat(4097)]}),
        json!({"files":vec!["a";4097]}),
        json!({"files":[],"depth":11}),
        json!({"files":[],"depth":true}),
        json!({"files":[],"filter":true}),
        json!({"files":[],"filter":"["}),
    ] {
        assert!(q(&s, "affected", args).is_err());
    }
    Ok(())
}

#[test]
fn native_and_generated_search_ranks_are_independent_of_filename_order() -> Result<()> {
    let generated = [
        "00/mock_store.go",
        "00/x.generated.tsx",
        "00/x.gen.jsx",
        "00/x.pb.ts",
        "00/x_pb.js",
        "00/a.min.mjs",
        "00/aGrpc.java",
    ];
    let plain = ["zz/mock_smoke.rs", "aa/no_match.go"];
    let mut s = Store::memory()?;
    s.replace(&snap(
        "r",
        generated
            .iter()
            .chain(plain.iter())
            .map(|p| named_file(p, "ReadHTTPData"))
            .collect(),
    ))?;
    let found = q(&s, "search", json!({"query":"ReadHTTPData","limit":16}))?;
    let ns = found["nodes"].as_array().unwrap();
    let paths: Vec<_> = ns.iter().map(|n| n["filePath"].as_str().unwrap()).collect();
    assert_eq!(paths.len(), generated.len() + plain.len());
    assert!(
        paths[..plain.len()].iter().all(|p| plain.contains(p)),
        "{paths:?}"
    );
    assert!(paths[plain.len()..].iter().all(|p| generated.contains(p)));
    let qname = q(
        &s,
        "node",
        json!({"symbol":"ops::ReadHTTPData","file":"mock_store.go","includeCode":false}),
    )?;
    assert_eq!(qname["nodes"][0]["id"], generated[0]);
    assert!(qname["nodes"][0].get("code").is_none());
    let bad = q(
        &s,
        "node",
        json!({"symbol":"other::ReadHTTPData","file":"mock_store.go"}),
    )?;
    assert_eq!(bad["nodes"], json!([]));
    Ok(())
}

#[test]
fn scoped_typo_fallback_and_prelimit_generated_ranking() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("graph.db");
    let mut store = Store::open(&path)?;
    let mut files = vec![
        named_file("00/a.pb.go", "Authenticate"),
        named_file("01/b.pb.go", "Authenticate"),
        named_file("02/c.pb.go", "Authenticate"),
        named_file("app services/live.rs", "Authenticate"),
        named_file("app services/weaker.rs", "Authxnticbte"),
        named_file("app services/00-two.rs", "Autxnticbte"),
        named_file("irrelevant/outside.rs", "Authxnticate"),
        named_file("short.rs", "dog"),
        named_file("literal.rs", "invalid"),
    ];
    let mut foreign_kind = named_file("app services/declaration.rs", "Authxnticate");
    foreign_kind.nodes[0].kind = "class".into();
    files.push(foreign_kind);
    let mut foreign_lang = named_file("app services/decl.ts", "Authxnticate");
    foreign_lang.nodes[0].language = "typescript".into();
    foreign_lang.language = "typescript".into();
    files.push(foreign_lang);
    store.replace(&snap("one", files))?;
    store.replace(&snap(
        "other",
        vec![named_file("app services/foreigner.rs", "Authxnticate")],
    ))?;
    drop(store);
    let store = Store::open_read_only(&path)?;
    let run = |query: &str, limit| {
        store.query(Some("one"), "search", &json!({"query":query,"limit":limit}))
    };
    let exact = run("Authenticate", 1)?;
    assert_eq!(exact["nodes"][0]["filePath"], "app services/live.rs");
    assert_eq!(exact["truncated"], true);
    let hits = run(
        r#"AUTHxnticate PATH:"app services" lang:RUST kind:function"#,
        8,
    )?;
    let names: Vec<_> = hits["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().unwrap())
        .collect();
    // Both are one substitution away; deterministic source order breaks ties.
    assert_eq!(names, ["Authenticate", "Authxnticbte", "Autxnticbte"]);
    let strict = run("Authenticate kind:function", 8)?;
    assert!(strict["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|n| n["name"] == "Authenticate"));
    let fallback = run("dig", 8)?;
    assert_eq!(fallback["nodes"][0]["name"], "dog");
    for q in [
        "di",
        "dagx",
        "dig?",
        "dig php",
        "pkg.dig",
        "path:here !!!",
        "--",
    ] {
        assert_eq!(run(q, 8)?["nodes"], json!([]), "{q}");
    }
    assert_eq!(run("kind:invalid", 8)?["nodes"][0]["name"], "invalid");
    assert!(run("", 8).is_err());
    assert!(run(&"q".repeat(4097), 8).is_err());
    assert!(run(&"kind:function ".repeat(33), 8).is_err());
    assert_eq!(
        store.query(
            Some("one"),
            "search",
            &json!({"query":"kind:function Authenticate", "kind":"class"})
        )?["nodes"],
        json!([])
    );
    Ok(())
}

#[test]
fn bounded_utf16_distance_matches_small_full_matrix_and_saturates() {
    use cg_core::query_syntax::bounded_edit_distance;
    let corpus = [
        "", "a", "A", "b", "baa", "aabb", "abcd", "acbd", "é", "e\u{301}", "😀", "😁", "😀a",
        "中a", "😀😀",
    ];
    for a in corpus {
        for b in corpus {
            let b16: Vec<_> = b.encode_utf16().collect();
            let mut row: Vec<_> = (0..=b16.len()).collect();
            for a16 in a.encode_utf16() {
                let mut next = vec![row[0] + 1];
                for (j, &v) in b16.iter().enumerate() {
                    next.push(
                        (row[j] + usize::from(v != a16))
                            .min(next[j] + 1)
                            .min(row[j + 1] + 1),
                    );
                }
                row = next;
            }
            let exact = row[b16.len()];
            for cap in [0, 1, 2, 6, usize::MAX] {
                assert_eq!(
                    bounded_edit_distance(a, b, cap),
                    exact.min(cap.saturating_add(1)),
                    "{a:?}, {b:?}, cap={cap}"
                );
            }
        }
    }
}

#[test]
fn spelling_normalization_cannot_rewrite_filter_values_or_paths() {
    use cg_core::query_syntax::{normalize_query_spelling as normal, parse_query};
    assert_eq!(
        normal(r#"  PATH:"prefix logger:log/2" /home/dir/23\file  "#),
        r#"  PATH:"prefix logger:log/2" /home/dir/23\file  "#
    );
    assert_eq!(
        normal("name:abc/2 \t foo:run/2\nlib/src/2"),
        "name:abc/2 \t foo.run\nlib/src/2"
    );
    let p = parse_query(
        "KIND:Function LANG:\"RUST\" lang:future foo:\"hello world\" path:\"unclosed suffix",
    );
    assert_eq!(p.text, r#"KIND:Function lang:future foo:"hello world""#);
    assert_eq!(p.languages, ["rust"]);
    assert_eq!(p.path_filters, [r#""unclosed suffix"#]);
    assert!(parse_query("path:\"\"").path_filters.is_empty());
    assert_eq!(parse_query("main\u{feff}other").text, "main other");
}

#[test]
fn native_registration_filter_retains_type_and_scope() -> Result<()> {
    let mut s = Store::memory()?;
    let mut site = named_file("native.kt", "showDialog");
    site.nodes[0].kind = "native_registration_site".into();
    let mut method = named_file("view.rs", "showDialog");
    method.nodes[0].kind = "method".into();
    s.replace(&snap("demo", vec![site, method]))?;
    let typed = "native_registration_site";
    let args = json!({"query":"showDialog", "kind":typed});
    let inline = json!({"query":format!("kind:{typed} showDialog")});
    let a = q(&s, "search", args)?;
    assert_eq!(a, q(&s, "search", inline)?);
    assert_eq!(a["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(a["nodes"][0]["filePath"], "native.kt");
    Ok(())
}

#[test]
fn file_pages_distinguish_eof_and_unavailable_and_preserve_bounded_utf8() -> Result<()> {
    use cg_core::numbered_source;
    // LF-delimited, lossless Read-like windows: CR bytes are not silently discarded.
    let middle = numbered_source("a\r\n\n雪\n", 2, 2);
    assert_eq!(
        (middle["text"].as_str(), middle["totalLines"].as_u64()),
        (Some("2\t\n3\t雪\n"), Some(4))
    );
    assert_eq!(middle["endLine"], 3);
    assert_eq!(middle["complete"], false);
    assert_eq!(middle["pastEnd"], false);
    assert_eq!(numbered_source("a\r\n", 1, 2)["text"], "1\ta\r\n2\t\n");
    let empty = numbered_source("", 1, 20);
    assert_eq!(empty["complete"], true);
    assert_eq!(empty["text"], "1\t\n");
    let past = numbered_source("body", u64::MAX, 10);
    assert_eq!(past["pastEnd"], true);
    assert!(past["endLine"].is_null());
    assert_eq!(past["text"], "");
    let zero = numbered_source("a\nb", 1, 0);
    assert_eq!(zero["complete"], false);
    assert_eq!(zero["text"], "");
    assert_eq!(zero["pastEnd"], false);
    let long = format!("first\n{}\nlast", "雪".repeat(22000));
    let clipped = numbered_source(&long, 1, 3);
    assert_eq!(clipped["byteTruncated"], true);
    assert_eq!(clipped["complete"], false);
    assert_eq!(clipped["endLine"], 2);
    let shown = clipped["text"].as_str().unwrap();
    assert!(shown.len() <= 48 * 1024);
    assert!(shown.starts_with("1\tfirst\n2\t雪"));
    assert!(!shown.contains("last"));
    let mut store = Store::memory()?;
    let retained_empty = GraphFile {
        path: "empty.rs".into(),
        language: "rust".into(),
        source: Some(String::new()),
        ..Default::default()
    };
    store.replace(&snap(
        "demo",
        vec![
            retained_empty,
            named_file("first/f.rs", "one"),
            named_file("second/f.rs", "two"),
        ],
    ))?;
    let amb = q(&store, "node", json!({"file":"f.rs"}))?;
    assert_eq!(amb["ambiguous"], true);
    assert!(amb.get("code").is_none());
    let miss = q(&store, "node", json!({"file":"other.rs"}))?;
    assert_eq!(miss["found"], false);
    let empty = q(&store, "node", json!({"file":"empty.rs"}))?;
    assert_eq!(empty["code"]["available"], true);
    assert_eq!(empty["code"]["totalLines"], 1);
    assert_eq!(empty["code"]["text"], "1\t\n");
    assert_eq!(empty["code"]["origin"], "indexedSnapshot");
    let absent = q(&store, "node", json!({"file":"first/f.rs"}))?;
    assert_eq!(absent["code"]["available"], false);
    assert!(absent["code"].get("totalLines").is_none());
    Ok(())
}

#[test]
fn crate_anchored_symbol_requires_declared_rust_path_even_for_same_qualified_name() -> Result<()> {
    let mut files = vec![];
    for (p, lang, qualified) in [
        ("orphan.rs", "rust", "crate::billing::run"),
        ("decoy.ts", "typescript", "crate.billing.run"),
        ("script.ts", "typescript", "crate::billing::run"),
    ] {
        let mut f = named_file(p, "run");
        f.language = lang.into();
        f.nodes[0].language = lang.into();
        f.nodes[0].qualified_name = qualified.into();
        if p == "script.ts" {
            // An authored external snapshot can attach arbitrary metadata; a non-Rust
            // declaration does not become a Rust crate member by carrying this key.
            f.nodes[0].metadata = json!({"declaredRustPath":"billing::run"});
        }
        files.push(f);
    }
    let mut s = Store::memory()?;
    s.replace(&snap("demo", files))?;
    assert_eq!(
        q(&s, "node", json!({"symbol":"crate::billing::run"}))?["nodes"],
        json!([])
    );
    assert_eq!(
        q(&s, "node", json!({"symbol":"run"}))?["nodes"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    Ok(())
}

#[test]
fn bounded_graph_walks_preserve_distinct_sites_kind_filters_real_paths_and_owners() -> Result<()> {
    use cg_core::{Edge, LocalTraverseOptions, LocalWalkOrder};
    let mut store = Store::memory()?;
    let edges = [
        ("a", "b", "calls", 1),
        ("a", "b", "calls", 2),
        ("a", "b", "references", 3),
        ("a", "c", "calls", 4),
        ("b", "d", "calls", 5),
        ("d", "c", "calls", 6),
        ("a", "d", "imports", 7),
        ("leaf", "base", "extends", 8),
        ("sibling", "base", "extends", 9),
        ("child", "leaf", "implements", 10),
        ("leaf", "worker", "calls", 11),
        ("worker", "a", "references", 12),
        ("orphan", "other", "contains", 13),
    ]
    .into_iter()
    .map(|(a, b, k, l)| Edge {
        source: a.into(),
        target: b.into(),
        kind: k.into(),
        line: Some(l),
        provenance: "test-graph".into(),
        ..Default::default()
    })
    .collect();
    let nodes = [
        "a", "b", "c", "d", "leaf", "base", "sibling", "child", "worker", "orphan", "other",
    ]
    .into_iter()
    .map(|id| Node {
        id: id.into(),
        kind: if id == "base" { "class" } else { "function" }.into(),
        name: id.into(),
        qualified_name: id.into(),
        file_path: "sample.ts".into(),
        language: "typescript".into(),
        start_line: 1,
        end_line: 1,
        ..Default::default()
    })
    .collect();
    store.replace(&snap(
        "demo",
        vec![GraphFile {
            path: "sample.ts".into(),
            language: "typescript".into(),
            nodes,
            edges,
            ..Default::default()
        }],
    ))?;
    let view = store.read_view()?;
    let g = view.local_graph("demo")?;
    let run = |op: &str, a: Value| -> Result<Value> {
        let v = g.navigate(op, &a)?;
        assert_eq!(v["repo"], "demo");
        assert_eq!(v["revision"], "one");
        Ok(v["result"].clone())
    };
    let ids = |v: &Value| {
        v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let a = run("bfs", json!({"id":"a","options":{"maxDepth":1}}))?;
    assert_eq!(ids(&a), ["a", "b", "c", "d"]);
    assert_eq!(a["edges"].as_array().unwrap().len(), 5);
    assert_eq!(a["roots"], json!(["a"]));
    assert_eq!(a["truncated"], false);
    let b = run(
        "bfs",
        json!({"id":"a","options":{"limit":3,"edgeKinds":["calls"]}}),
    )?;
    let d = run(
        "dfs",
        json!({"id":"a","options":{"limit":3,"edgeKinds":["calls"]}}),
    )?;
    assert_eq!(ids(&b), ["a", "b", "c"]);
    assert_eq!(ids(&d), ["a", "b", "d"]);
    assert_eq!(b["truncated"], true);
    assert_eq!(d["truncated"], true);
    for walk in [&b, &d] {
        let present = ids(walk);
        assert!(walk["edges"].as_array().unwrap().iter().all(|e| present
            .contains(&e["source"].as_str().unwrap().to_owned())
            && present.contains(&e["target"].as_str().unwrap().to_owned())));
    }
    let both = run(
        "bfs",
        json!({"id":"a","options":{"direction":"both","maxDepth":2,"edgeKinds":["calls"]}}),
    )?;
    assert_eq!(
        both["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["source"] == "a" && e["target"] == "b")
            .count(),
        2
    );
    let incoming = run(
        "bfs",
        json!({"id":"a","options":{"direction":"incoming","maxDepth":1}}),
    )?;
    assert_eq!(ids(&incoming), ["a", "worker"]);
    let type_filtered = run(
        "bfs",
        json!({"id":"leaf","options":{"nodeKinds":["class"]}}),
    )?;
    assert_eq!(ids(&type_filtered), ["base", "leaf"]);
    let hidden = run(
        "bfs",
        json!({"id":"a","options":{"includeStart":false,"maxDepth":1}}),
    )?;
    assert_eq!(ids(&hidden), ["b", "c", "d"]);
    assert_eq!(hidden["edges"], json!([]));
    let zero = run("dfs", json!({"id":"a","options":{"limit":0}}))?;
    assert!(ids(&zero).is_empty());
    assert_eq!(zero["truncated"], true);
    assert_eq!(
        g.traverse_bounded(
            "none",
            LocalWalkOrder::BreadthFirst,
            &LocalTraverseOptions::default()
        )?["result"]["roots"],
        json!([])
    );
    assert!(run("bfs", json!({"id":"a","options":{"limit":4097}})).is_err());
    assert!(run("dfs", json!({"id":"a","options":{"madeUp":3}})).is_err());
    let path = run("path", json!({"id":"a","to":"c"}))?;
    assert_eq!(path.as_array().unwrap().len(), 2);
    assert!(path[0]["edge"].is_null());
    assert_eq!(path[1]["edge"]["line"], 4);
    assert_eq!(
        run("path", json!({"id":"b","to":"b"}))?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for (a, b) in [("c", "a"), ("something", "c"), ("a", "orphan")] {
        assert!(run("path", json!({"id":a,"to":b}))?.is_null());
    }
    assert!(run(
        "path",
        json!({"id":"a","to":"c","edgeKinds":["references"]})
    )?
    .is_null());
    let hierarchy = run("hierarchy", json!({"id":"leaf"}))?;
    assert_eq!(ids(&hierarchy), ["base", "child", "leaf"]);
    assert_eq!(hierarchy["edges"].as_array().unwrap().len(), 2);
    let cg = run("callGraph", json!({"id":"leaf","depth":1}))?;
    assert_eq!(ids(&cg), ["leaf", "worker"]);
    assert_eq!(cg["edges"][0]["kind"], "calls");
    assert_eq!(
        run("usages", json!({"id":"b"}))?["rows"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    Ok(())
}

#[test]
fn graph_site_cap_does_not_create_phantom_endpoint_or_hide_omission() -> Result<()> {
    use cg_core::Edge;
    let ns = ["a", "b", "z"]
        .into_iter()
        .map(|id| Node {
            id: id.into(),
            kind: "method".into(),
            name: if id == "a" {
                "display".repeat(140)
            } else {
                id.into()
            },
            qualified_name: id.into(),
            file_path: "x.java".into(),
            language: "java".into(),
            start_line: 1,
            end_line: 1,
            ..Default::default()
        })
        .collect();
    let mut es = (1..=8193)
        .map(|site| Edge {
            source: "a".into(),
            target: "b".into(),
            kind: "calls".into(),
            line: Some(site),
            provenance: "tree-sitter".into(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    es.push(Edge {
        source: "a".into(),
        target: "z".into(),
        kind: "calls".into(),
        line: Some(8194),
        provenance: "heuristic".into(),
        metadata: json!({"dispatch":"possible-virtual"}),
        ..Default::default()
    });
    // A real cycle plus a direct shorter edge. Do not lose the directed source witness.
    es.push(Edge {
        source: "b".into(),
        target: "a".into(),
        kind: "references".into(),
        ..Default::default()
    });
    let mut store = Store::memory()?;
    store.replace(&snap(
        "demo",
        vec![GraphFile {
            path: "x.java".into(),
            language: "java".into(),
            nodes: ns,
            edges: es,
            ..Default::default()
        }],
    ))?;
    let v = store.read_view()?;
    let g = v.local_graph("demo")?;
    let w = g.navigate("bfs", &json!({"id":"a","options":{"maxDepth":1}}))?;
    assert_eq!(w["result"]["truncated"], true);
    assert_eq!(w["result"]["edges"].as_array().unwrap().len(), 2048);
    assert!(!w["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["id"] == "z"));
    let p = g.navigate("path", &json!({"id":"a","to":"z"}))?;
    assert_eq!(p["result"].as_array().unwrap().len(), 2);
    assert_eq!(p["result"][1]["edge"]["semantics"], "possible-virtual");
    assert_eq!(p["result"][1]["edge"]["provenance"], "heuristic");
    assert!(g.navigate("path", &json!({"id":"z","to":"a"}))?["result"].is_null());
    let err = g.navigate("usages", &json!({"id":"b"})).unwrap_err();
    assert!(err.to_string().contains("exceeds byte budget"), "{err}");
    let site = g.navigate("usages", &json!({"id":"z"}))?;
    assert_eq!(
        site["result"]["rows"][0]["edge"]["semantics"],
        "possible-virtual"
    );
    Ok(())
}

#[test]
fn depth_bounded_dfs_reopens_vertex_when_later_path_is_shorter() -> Result<()> {
    use cg_core::Edge;
    let nodes = ["r", "a", "b", "d", "e"]
        .into_iter()
        .map(|id| Node {
            id: id.into(),
            kind: "function".into(),
            name: id.into(),
            qualified_name: id.into(),
            file_path: "x.ts".into(),
            language: "typescript".into(),
            start_line: 1,
            end_line: 1,
            ..Default::default()
        })
        .collect();
    let edges = [("r", "a"), ("a", "b"), ("b", "d"), ("r", "d"), ("d", "e")]
        .into_iter()
        .map(|(a, b)| Edge {
            source: a.into(),
            target: b.into(),
            kind: "calls".into(),
            ..Default::default()
        })
        .collect();
    let mut store = Store::memory()?;
    store.replace(&snap(
        "demo",
        vec![GraphFile {
            path: "x.ts".into(),
            language: "typescript".into(),
            nodes,
            edges,
            ..Default::default()
        }],
    ))?;
    let v = store.read_view()?;
    let g = v.local_graph("demo")?;
    for op in ["bfs", "dfs"] {
        let r = g.navigate(op, &json!({"id":"r","options":{"maxDepth":3}}))?;
        assert_eq!(r["result"]["truncated"], false);
        assert!(
            r["result"]["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["id"] == "e"),
            "{op}"
        );
        assert_eq!(r["result"]["edges"].as_array().unwrap().len(), 5);
    }
    Ok(())
}
