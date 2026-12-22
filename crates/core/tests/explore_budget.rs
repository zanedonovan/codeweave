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
