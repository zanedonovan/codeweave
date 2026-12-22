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
