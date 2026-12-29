use cg_core::{GraphFile, Node, Snapshot, Store};
use serde_json::{json, Value};

#[test]
fn compact_json_limit_covers_utf8_escaping_ids_snippets_and_snapshot_metadata() {
    let mut store = Store::memory().unwrap();
    let mut files = vec![];
    for i in 0..12 {
        let path = format!("src/alpha{i}.rs");
        let body = format!("return \"{}\";", "雪\\☀".repeat(500));
        let name = if i == 10 {
            "alpha".to_owned()
        } else {
            format!("alpha{i}")
        };
        files.push(GraphFile {
            path: path.clone(),
            language: "rust".into(),
            content_hash: i.to_string(),
            source: Some(body),
            nodes: vec![Node {
                id: format!("stable-{}", i),
                name: name.clone(),
                qualified_name: name,
                kind: "function".into(),
                file_path: path,
                language: "rust".into(),
                signature: Some("x".repeat(765)),
                start_line: 1,
                end_line: 1,
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    store
        .replace(&Snapshot {
            repo: "scope".into(),
            revision: "revision-quoted\"☀".into(),
            files,
        })
        .unwrap();
    let result = store
        .query(
            Some("scope"),
            "explore",
            &json!({"query":"alpha","maxFiles":50}),
        )
        .unwrap();
    assert!(serde_json::to_vec(&result).unwrap().len() <= 19500);
    assert_eq!(result["outputByteBudget"], 19500);
    assert_eq!(result["sourceByteBudget"], 13000);
    assert_eq!(result["truncated"], true);
    let ns = result["nodes"].as_array().unwrap();
    assert_eq!(ns[0]["name"], "alpha");
    assert_eq!(ns[0]["filePath"], "src/alpha10.rs");
    assert!(ns[0]["code"]["text"].as_str().unwrap().contains('雪'));
    assert_eq!(
        ns.iter()
            .filter_map(|n| n["code"]["text"].as_str())
            .map(str::len)
            .sum::<usize>(),
        result["sourceBytes"].as_u64().unwrap() as usize
    );
    assert_eq!(result["revisions"]["scope"], "revision-quoted\"☀");
    let empty = store
        .query(Some("scope"), "explore", &json!({"query":"nothinglikeit"}))
        .unwrap();
    assert_eq!(empty["nodes"], Value::Array(vec![]));
    assert_eq!(empty["truncated"], false);
    assert_eq!(empty["sourceBytes"], 0);
}

#[test]
fn explicit_filename_promotes_exported_entry_points_before_private_members() {
    let mut store = Store::memory().unwrap();
    let path = "src/router.ts";
    let mut file = GraphFile {
        path: path.into(),
        language: "typescript".into(),
        content_hash: "hash".into(),
        source: Some(
            (0..19)
                .map(|i| format!("line {i}: entry point or member"))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        ..Default::default()
    };
    for i in 1..=16 {
        let public = i == 14 || i == 15;
        let name = format!("member_{i}");
        file.nodes.push(Node {
            id: name.clone(),
            name: name.clone(),
            qualified_name: name,
            kind: if i == 14 { "interface" } else { "function" }.into(),
            file_path: path.into(),
            language: "typescript".into(),
            start_line: i,
            end_line: i,
            metadata: if i == 15 {
                json!({"visibility":"public"})
            } else {
                json!({"isExported":public})
            },
            ..Default::default()
        });
    }
    store
        .replace(&Snapshot {
            repo: "scope".into(),
            revision: "one".into(),
            files: vec![file],
        })
        .unwrap();
    for q in ["router.ts", "src/router.ts"] {
        let result = store
            .query(Some("scope"), "explore", &json!({"query":q}))
            .unwrap();
        assert_eq!(result["nodes"][0]["id"], "member_15");
        assert_eq!(result["nodes"][1]["id"], "member_14");
    }
}

mod caller_sites {
    use super::*;
    use cg_core::Edge;

    fn file(id: &str, path: &str, calls: &[(&str, u32)]) -> GraphFile {
        GraphFile {
            path: path.into(),
            language: "typescript".into(),
            nodes: vec![Node {
                id: id.into(),
                name: id.into(),
                qualified_name: id.into(),
                file_path: path.into(),
                language: "typescript".into(),
                kind: "function".into(),
                start_line: 1,
                end_line: 100,
                ..Default::default()
            }],
            edges: calls
                .iter()
                .map(|(dst, c)| Edge {
                    source: id.into(),
                    target: (*dst).into(),
                    kind: "calls".into(),
                    line: Some(1),
                    column: Some(*c),
                    provenance: "tree-sitter".into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
    fn index(s: &mut Store, repo: &str, files: Vec<GraphFile>) {
        s.replace(&Snapshot {
            repo: repo.into(),
            revision: "snap".into(),
            files,
        })
        .unwrap();
    }
    fn get(s: &Store, q: &str) -> Value {
        s.query(Some("main"), "explore", &json!({"query":q}))
            .unwrap()
    }
    fn groups(out: &Value) -> &Vec<Value> {
        out["blastRadius"]["groups"].as_array().unwrap()
    }

    #[test]
    fn prose_explore_keeps_implementation_groups_and_test_witnesses() {
        let mut s = Store::memory().unwrap();
        let fixture = |include_second| {
            let mut files = vec![
                file("checkoutFlow", "src/checkout.ts", &[]),
                file("checkoutFlowTest", "src/checkout.test.ts", &[("checkoutFlow", 7)]),
            ];
            if include_second {
                files[1].edges.push(Edge {
                    source: "checkoutFlowTest".into(), target: "checkoutPayment".into(), kind: "calls".into(),
                    line: Some(1), column: Some(8), provenance: "tree-sitter".into(), ..Default::default()
                });
                files.push(file("checkoutPayment", "src/payment.ts", &[("checkoutFlow", 4)]));
            }
            files
        };
        let paths = |v: &Value| v["nodes"].as_array().unwrap().iter()
            .map(|n| n["filePath"].as_str().unwrap().to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        let expected = ["src/checkout.ts", "src/payment.ts"].into_iter().map(str::to_owned).collect();
        index(&mut s, "main", fixture(true));
        let out = get(&s, "checkout flow");
        assert_eq!(paths(&out), expected);
        assert!(groups(&out).iter().any(|g| g["testFileEvidence"].as_array().unwrap().iter().any(|v| v["file"] == "src/checkout.test.ts")));
        for query in ["checkout flow tests", "checkoutFlowTest", "checkout.test.ts", "name:checkoutFlowTest"] {
            assert!(paths(&get(&s, query)).contains("src/checkout.test.ts"), "{query}");
        }
        let mut path_fixture = fixture(true);
        path_fixture[1].path = "src/checkout_test.go".into();
        path_fixture[1].nodes[0].file_path = path_fixture[1].path.clone();
        index(&mut s, "main", path_fixture);
        assert!(paths(&get(&s, "path:src/checkout_test.go")).contains("src/checkout_test.go"));
        index(&mut s, "main", fixture(false));
        assert!(paths(&get(&s, "checkout flow")).contains("src/checkout.test.ts"));
        let mut metadata_fixture = fixture(false);
        let mut metadata = file("checkoutMetadata", "src/metadata.ts", &[]);
        metadata.nodes[0].name = "checkoutFlow".into();
        metadata.nodes[0].qualified_name = "checkoutFlow".into();
        metadata.nodes[0].kind = "file".into();
        metadata_fixture.push(metadata);
        index(&mut s, "main", metadata_fixture);
        assert!(paths(&get(&s, "checkout flow")).contains("src/checkout.test.ts"));
    }

    #[test]
    fn exact_call_chains_exclude_virtual_noncall_missing_locations_cycles_and_other_projects() {
        let mut s = Store::memory().unwrap();
        let mut other = file(
            "notCall",
            "tests/decoy.ts",
            &[
                ("target", 0),
                ("target", 1),
                ("target", 2),
                ("target", 3),
                ("target", 4),
            ],
        );
        other.edges[0].kind = "references".into();
        other.edges[1].line = None;
        other.edges[2].column = None;
        other.edges[3].line = Some(101);
        other.edges[4].provenance = "heuristic".into();
        other.edges[4].metadata = json!({"dispatch":"possible-virtual"});
        let mut notfn = file("classNode", "tests/receiver.ts", &[("target", 7)]);
        notfn.nodes[0].kind = "class".into();
        let mut files = vec![
            file("target", "src/target.ts", &[("middle", 4)]),
            file("middle", "src/middle.ts", &[("target", 9), ("target", 19)]),
            file("directTest", "test/one.ts", &[("target", 7)]),
            file("twoTest", "src/two.test.ts", &[("middle", 2)]),
            file("more", "src/more.ts", &[("middle", 3)]),
            file("thirdTest", "spec/more.ts", &[("more", 1)]),
            file("lateTest", "tests/late.ts", &[("thirdTest", 1)]),
            file("noCaller", "src/leaf.ts", &[]),
            other,
            notfn,
        ];
        index(
            &mut s,
            "foreign",
            vec![
                file("target", "foreign.ts", &[]),
                file("foreignCheck", "tests/foreign.ts", &[("target", 1)]),
            ],
        );
        index(&mut s, "main", std::mem::take(&mut files));
        let out = get(&s, "target");
        let gr = &groups(&out)[0];
        assert_eq!(gr["rootId"], "target");
        assert_eq!(gr["incomplete"], false);
        assert_eq!(gr["directCallSites"].as_array().unwrap().len(), 3);
        let tests = gr["testFileEvidence"].as_array().unwrap();
        assert_eq!(
            tests
                .iter()
                .map(|t| (t["file"].as_str().unwrap(), t["hops"].as_u64().unwrap()))
                .collect::<Vec<_>>(),
            vec![
                ("spec/more.ts", 3),
                ("src/two.test.ts", 2),
                ("test/one.ts", 1)
            ]
        );
        let calls = tests[1]["calls"].as_array().unwrap();
        assert_eq!(calls[0]["callerId"], "twoTest");
        assert_eq!(calls[0]["calleeId"], calls[1]["callerId"]);
        assert_eq!(calls[1]["calleeId"], "target");
        assert_eq!(calls[1]["column"], 9);
        assert_eq!(out["blastRadius"]["truncated"], false);
        assert!(groups(&get(&s, "noCaller")).is_empty());
    }
    #[test]
    fn busy_root_partial_evidence_is_never_an_exhaustive_negative() {
        let mut s = Store::memory().unwrap();
        let mut files = vec![file("focal", "src/main.ts", &[])];
        for i in 0..18 {
            files.push(file(
                &format!("x{i}"),
                &format!("src/{i}.ts"),
                &[("focal", 1)],
            ));
        }
        files.push(file("hiddenTest", "test/later.ts", &[("focal", 1)]));
        index(&mut s, "main", files);
        let out = get(&s, "focal");
        let g = &groups(&out)[0];
        assert_eq!(out["blastRadius"]["truncated"], true);
        assert_eq!(g["incomplete"], true);
        assert!(g["directCallSites"].as_array().unwrap().len() <= 12);
        assert!(g["testFileEvidence"].as_array().unwrap().is_empty());
    }
    #[test]
    fn opening_writer_and_republishing_other_repo_never_certifies_old_heuristics() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("two.sqlite");
        let facts = || {
            let mut caller = file("helper", "tests/check.ts", &[("focal", 6)]);
            caller.edges[0].provenance = "heuristic".into();
            vec![file("focal", "src/main.ts", &[]), caller]
        };
        {
            let mut store = Store::open(&db).unwrap();
            index(&mut store, "main", facts());
            index(&mut store, "other", facts());
            assert_eq!(groups(&get(&store, "focal")).len(), 1);
        }
        // Equivalent old schema: it cannot attest whether a heuristic edge
        // was direct or just a candidate from possible virtual dispatch.
        let raw = rusqlite::Connection::open(&db).unwrap();
        raw.execute_batch("DROP TABLE qualified_call_publication; DROP TABLE virtual_site; DROP TABLE contract_site; DROP TABLE redux_dispatch_site;")
            .unwrap();
        drop(raw);
        let old = Store::open_read_only(&db).unwrap();
        let old_answer = get(&old, "focal");
        assert_eq!(old_answer["blastRadius"]["heuristicSitesQualified"], false);
        assert!(groups(&old_answer).is_empty());
        drop(old);
        let mut writer = Store::open(&db).unwrap();
        index(&mut writer, "other", facts());
        assert!(groups(&get(&writer, "focal")).is_empty());
        index(&mut writer, "main", facts());
        assert_eq!(groups(&get(&writer, "focal")).len(), 1);
    }
    #[test]
    fn ambiguous_roots_and_a_wide_tree_share_finite_lookup_and_row_fuel() {
        let mut store = Store::memory().unwrap();
        let mut fs = vec![];
        for i in 0..7 {
            let id = format!("root{i}");
            let mut root = file(&id, &format!("root/{i}.ts"), &[]);
            root.nodes[0].name = "exactRoot".into();
            fs.push(root);
            fs.push(file(&format!("read{i}"), &format!("c/{i}.ts"), &[(&id, 3)]));
        }
        index(&mut store, "main", fs);
        let many = store
            .query(
                Some("main"),
                "explore",
                &json!({"query":"exactRoot","maxFiles":50}),
            )
            .unwrap();
        assert_eq!(groups(&many).len(), 4);
        assert_eq!(many["blastRadius"]["truncated"], true);
        for g in groups(&many) {
            assert_eq!(g["incomplete"], false);
            assert_eq!(g["directCallSites"][0]["calleeId"], g["rootId"]);
        }
        let mut tree = vec![file("needle", "src/root.ts", &[])];
        for i in 0..10 {
            let one = format!("first{i}");
            tree.push(file(&one, &format!("src/{i}.ts"), &[("needle", 4)]));
            for j in 0..8 {
                let two = format!("node{i}_{j}");
                tree.push(file(&two, &format!("l/{i}_{j}.ts"), &[(&one, 1)]));
            }
        }
        index(&mut store, "main", tree);
        let r = get(&store, "needle");
        assert_eq!(r["blastRadius"]["truncated"], true);
        assert_eq!(groups(&r)[0]["incomplete"], true);
        assert!(groups(&r)[0]["testFileEvidence"]
            .as_array()
            .unwrap()
            .is_empty());
    }
    #[test]
    fn large_identity_is_omitted_not_truncated_into_another_symbol() {
        let mut store = Store::memory().unwrap();
        let awkward = "x".repeat(1100);
        index(
            &mut store,
            "main",
            vec![
                file("focal", "src/f.ts", &[]),
                file(&awkward, "tests/c.ts", &[("focal", 0)]),
            ],
        );
        let out = get(&store, "focal");
        assert_eq!(out["blastRadius"]["truncated"], true);
        assert!(groups(&out).is_empty());
    }
    #[test]
    fn optional_location_evidence_never_displaces_body_or_breaks_byte_cap() {
        let mut s = Store::memory().unwrap();
        let mut root = file("focal", "src/root.ts", &[]);
        root.source = Some("return harmless;".into());
        let mut files = vec![root];
        for i in 0..8 {
            files.push(file(
                &format!("caller{}", i),
                &format!("tests/{}_{}.ts", "雪".repeat(300), i),
                &[("focal", 2)],
            ));
        }
        index(&mut s, "main", files);
        let out = get(&s, "focal");
        assert!(serde_json::to_vec(&out).unwrap().len() <= 19500);
        assert_eq!(out["blastRadius"]["truncated"], true);
        assert!(groups(&out).is_empty());
        assert!(out["nodes"][0]["code"]["text"]
            .as_str()
            .unwrap()
            .contains("harmless"));
    }
}

#[test]
fn same_named_files_in_two_repositories_have_independent_display_allowances() {
    use cg_core::Reference;
    let key = "rust cargo fixtures 1.0 ExternalTarget().";
    let file = |nodes: Vec<Node>, references| GraphFile {
        path: "src/lib.rs".into(),
        language: "rust".into(),
        source: Some("x".repeat(3500)),
        nodes,
        references,
        ..GraphFile::default()
    };
    let node = |id: &str, scip| Node {
        id: id.into(),
        name: id.into(),
        qualified_name: id.into(),
        kind: "function".into(),
        file_path: "src/lib.rs".into(),
        language: "rust".into(),
        start_line: 1,
        end_line: 1,
        scip_symbol: scip,
        ..Node::default()
    };
    let mut store = Store::memory().unwrap();
    let mut publish = |repo: &str, f| {
        store
            .replace(&Snapshot {
                repo: repo.into(),
                revision: "one".into(),
                files: vec![f],
            })
            .unwrap()
    };
    publish(
        "library",
        file(vec![node("ExternalTarget", Some(key.into()))], vec![]),
    );
    publish(
        "consumer",
        file(
            vec![node("ClientEntry", None)],
            vec![Reference {
                from_node_id: "ClientEntry".into(),
                reference_kind: "calls".into(),
                reference_name: "ExternalTarget".into(),
                scip_symbol: Some(key.into()),
                line: 1,
                column: 10,
                ..Reference::default()
            }],
        ),
    );
    let r = store
        .query(Some("consumer"), "explore", &json!({"query":"ClientEntry"}))
        .unwrap();
    assert_eq!(
        r["counts"],
        json!({"declarations":2,"nodes":2,"files":2,"filesWithSource":2})
    );
    assert_eq!(r["fileSourceByteBudget"], 4800);
    assert_eq!(r["sourceBytes"], 6400);
    assert_eq!(r["edges"][0]["provenance"], "scip");
}
