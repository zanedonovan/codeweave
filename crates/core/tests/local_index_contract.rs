//! Independent authored controls for exact local SDK metadata. These intentionally
//! exercise storage semantics that the real three-file source oracle cannot express.
use anyhow::Result;
use cg_core::{
    CatalogEdgeScope, CatalogNodeSelector, Edge, GraphFile, LocalIndexRequest, Node, Reference,
    Snapshot, Store,
};
use serde_json::{json, Value};
fn node(id: &str, name: &str, kind: &str, path: &str) -> Node {
    Node {
        id: id.into(),
        name: name.into(),
        qualified_name: format!("Owner::{name}"),
        kind: kind.into(),
        file_path: path.into(),
        language: "typescript".into(),
        start_line: 2,
        end_line: 3,
        start_column: 7,
        end_column: 2,
        ..Default::default()
    }
}
fn edge(a: &str, b: &str, kind: &str, line: Option<u32>, col: Option<u32>) -> Edge {
    Edge {
        source: a.into(),
        target: b.into(),
        kind: kind.into(),
        line,
        column: col,
        provenance: "heuristic".into(),
        metadata: Value::Null,
    }
}
fn fixture(repo: &str, revision: &str) -> Snapshot {
    let mut tag = edge("a", "b", "calls", Some(10), Some(3));
    tag.metadata = json!({"dispatch":"possible-virtual"});
    let mut duplicate_site = edge("a", "b", "calls", Some(10), Some(4));
    duplicate_site.metadata = json!({"note":"distinct stored evidence at same site"});
    let mut unknown = edge("a", "b", "references", Some(12), Some(1));
    unknown.provenance = "custom publisher".into();
    Snapshot {
        repo: repo.into(),
        revision: revision.into(),
        files: vec![
            GraphFile {
                path: "src/a.ts".into(),
                language: "typescript".into(),
                content_hash: "a".repeat(64),
                nodes: vec![
                    node("a", "Worker", "class", "src/a.ts"),
                    node("m", "work", "method", "src/a.ts"),
                    node("wild", "Worker%_𐀀", "class", "src/a.ts"),
                ],
                edges: vec![
                    tag.clone(),
                    edge("a", "b", "calls", Some(10), Some(4)),
                    duplicate_site,
                    edge("a", "b", "references", None, None),
                    edge("a", "a", "calls", Some(11), Some(0)),
                    unknown,
                    edge("m", "a", "function_ref", Some(9), Some(4)),
                ],
                references: vec![Reference {
                    from_node_id: "a".into(),
                    reference_kind: "calls".into(),
                    reference_name: "not_bound".into(),
                    line: 2,
                    column: 1,
                    ..Default::default()
                }],
                ..Default::default()
            },
            GraphFile {
                path: "src/ab.ts".into(),
                language: "typescript".into(),
                content_hash: "b".repeat(64),
                nodes: vec![node("b", "worker", "class", "src/ab.ts")],
                ..Default::default()
            },
        ],
    }
}
fn inspect(s: &Store, repo: &str, q: LocalIndexRequest) -> Result<Value> {
    Ok(serde_json::to_value(
        s.read_view()?.inspect_index(repo, &q)?,
    )?)
}
fn ids(v: &Value) -> Vec<&str> {
    v["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect()
}
fn n(sel: CatalogNodeSelector) -> LocalIndexRequest {
    LocalIndexRequest::Nodes { selector: sel }
}
fn e(ids: &[&str], scope: CatalogEdgeScope, kinds: &[&str]) -> LocalIndexRequest {
    LocalIndexRequest::Edges {
        ids: ids.iter().map(|s| s.to_string()).collect(),
        scope,
        kinds: kinds.iter().map(|s| s.to_string()).collect(),
    }
}
#[test]
fn exact_catalog_scope_literal_case_and_stats() -> Result<()> {
    let mut s = Store::memory()?;
    s.replace(&fixture("r", "old"))?;
    let mut peer = fixture("peer", "p");
    peer.files[0].nodes[0].name = "Other".into();
    s.replace(&peer)?;
    let stats = inspect(&s, "r", LocalIndexRequest::Stats)?;
    assert_eq!(stats["revision"], "old");
    assert_eq!(
        (
            stats["stats"]["nodes"].as_u64(),
            stats["stats"]["files"].as_u64(),
            stats["stats"]["explicitEdges"].as_u64(),
            stats["stats"]["referenceSites"].as_u64()
        ),
        (Some(4), Some(2), Some(7), Some(1))
    );
    assert_eq!(stats["stats"]["nodesByKind"]["class"], 3);
    assert_eq!(stats["stats"]["edgesByKind"]["calls"], 4);
    assert_eq!(stats["stats"]["filesByLanguage"]["typescript"], 2);
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::Names {
                names: vec!["Worker".into(), "Worker".into()]
            })
        )?),
        vec!["a"]
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "peer",
            n(CatalogNodeSelector::Names {
                names: vec!["Worker".into()]
            })
        )?),
        Vec::<&str>::new()
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::LowerName {
                name: "WORKER".into()
            })
        )?),
        vec!["a", "b"]
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::Prefix {
                prefix: "Worker".into()
            })
        )?),
        vec!["a", "wild"]
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::Prefix {
                prefix: "Worker%_𐀀".into()
            })
        )?),
        vec!["wild"]
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::Substring {
                literal: "%_".into()
            })
        )?),
        vec!["wild"]
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::Kind {
                kind: "class".into()
            })
        )?),
        vec!["a", "wild", "b"]
    );
    assert_eq!(
        ids(&inspect(
            &s,
            "r",
            n(CatalogNodeSelector::Files {
                paths: vec!["src/a.ts".into()]
            })
        )?),
        vec!["a", "m", "wild"]
    );
    let v = inspect(
        &s,
        "r",
        LocalIndexRequest::Files {
            paths: vec!["src/a.ts".into(), "src/no.ts".into()],
        },
    )?;
    assert_eq!(v["files"].as_array().unwrap().len(), 1);
    assert_eq!(v["files"][0]["path"], "src/a.ts");
    assert_eq!(v["files"][0]["nodeCount"], 3);
    assert_eq!(v["files"][0]["sourceRetained"], false);
    assert_eq!(v["files"][0]["contentHash"], "a".repeat(64));
    let v = inspect(
        &s,
        "r",
        LocalIndexRequest::NamesByFiles {
            paths: vec!["src/a.ts".into(), "src/ab.ts".into()],
        },
    )?;
    assert_eq!(v["names"], json!(["Worker", "Worker%_𐀀", "work", "worker"]));
    assert!(inspect(
        &s,
        "r",
        LocalIndexRequest::Files {
            paths: vec!["../outside".into()]
        }
    )
    .is_err());
    assert!(inspect(&s, "missing", LocalIndexRequest::Stats).is_err());
    Ok(())
}
#[test]
fn raw_adjacency_legs_induced_null_and_qualification() -> Result<()> {
    let mut s = Store::memory()?;
    s.replace(&fixture("r", "old"))?;
    s.replace(&fixture("peer", "peer"))?;
    let out = inspect(
        &s,
        "r",
        e(&["a", "b", "a", "missing"], CatalogEdgeScope::Both, &[]),
    )?;
    let rows = out["edges"].as_array().unwrap();
    // Six outgoing from a/b, seven incoming, including same self-loop once per leg
    // and both evidence rows that project onto the same relational call site.
    assert_eq!(rows.len(), 13);
    assert_eq!(rows.iter().filter(|x| x["leg"] == "outgoing").count(), 6);
    assert_eq!(rows.iter().filter(|x| x["leg"] == "incoming").count(), 7);
    let induced = inspect(&s, "r", e(&["a", "b"], CatalogEdgeScope::Induced, &[]))?;
    let rows = induced["edges"].as_array().unwrap();
    assert_eq!(rows.len(), 6);
    assert!(rows.iter().all(|x| x["leg"] == "induced"));
    assert_eq!(
        rows.iter()
            .filter(|x| x["line"].is_null() && x["column"].is_null())
            .count(),
        1
    );
    let calls = inspect(&s, "r", e(&["a"], CatalogEdgeScope::Outgoing, &["calls"]))?;
    let rows = calls["edges"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .map(|x| x["column"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![0, 3, 4, 4]
    );
    assert_eq!(rows[1]["semantics"], "possible-virtual");
    assert!(rows[2]["semantics"].is_null());
    assert!(rows[0]["semantics"].is_null());
    let refs = inspect(
        &s,
        "r",
        e(&["a"], CatalogEdgeScope::Incoming, &["function_ref"]),
    )?;
    assert_eq!(refs["edges"][0]["kind"], "function_ref");
    let refs = inspect(
        &s,
        "r",
        e(&["a"], CatalogEdgeScope::Outgoing, &["references"]),
    )?;
    assert!(refs["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["provenance"] == "unverified"));
    assert!(refs["edges"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["semantics"].is_null()));
    assert!(inspect(
        &s,
        "r",
        e(&["a"], CatalogEdgeScope::Outgoing, &["bad kind"])
    )
    .is_err());
    Ok(())
}
#[test]
fn pinned_catalog_source_retention_and_stale_qualifier() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("graph.sqlite");
    let mut w = Store::open(&db)?;
    let mut f = fixture("r", "old");
    f.files[0].source = Some("// private-source-sentinel".into());
    w.replace(&f)?;
    w.replace(&fixture("peer", "peer"))?;
    let reader = Store::open_read_only(&db)?;
    let old = reader.read_view()?;
    let q = LocalIndexRequest::Files {
        paths: vec!["src/a.ts".into()],
    };
    let v = serde_json::to_value(old.inspect_index("r", &q)?)?;
    assert_eq!(v["files"][0]["sourceRetained"], true);
    assert!(!v.to_string().contains("private-source-sentinel"));
    w.replace(&fixture("r", "new"))?;
    assert_eq!(serde_json::to_value(old.inspect_index("r", &q)?)?, v);
    drop(old);
    assert_eq!(
        inspect(&reader, "r", q)?["files"][0]["sourceRetained"],
        false
    );
    assert_eq!(
        inspect(&reader, "peer", LocalIndexRequest::Stats)?["revision"],
        "peer"
    );
    let conn = rusqlite::Connection::open(&db)?;
    conn.execute(
        "UPDATE qualified_call_publication SET revision='stale' WHERE repo='r'",
        [],
    )?;
    let got = inspect(
        &reader,
        "r",
        e(&["a"], CatalogEdgeScope::Outgoing, &["calls"]),
    )?;
    assert!(got["edges"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["semantics"].is_null()));
    conn.execute("UPDATE node SET data=json_set(data,'$.qualifiedName','counterfeit') WHERE repo='r' AND id='b'",[])?;
    assert!(inspect(
        &reader,
        "r",
        n(CatalogNodeSelector::Kind {
            kind: "class".into()
        })
    )
    .is_err());
    assert!(inspect(
        &reader,
        "r",
        e(&["a"], CatalogEdgeScope::Outgoing, &["calls"])
    )
    .is_err());
    assert_eq!(
        inspect(&reader, "peer", LocalIndexRequest::Stats)?["stats"]["nodes"],
        4
    );
    Ok(())
}
#[test]
fn complete_bounds_reject_instead_of_truncating() -> Result<()> {
    let mut s = Store::memory()?;
    s.replace(&fixture("r", "old"))?;
    assert!(inspect(
        &s,
        "r",
        LocalIndexRequest::Edges {
            ids: vec!["x".into(); 4097],
            scope: CatalogEdgeScope::Both,
            kinds: vec![]
        }
    )
    .is_err());
    let mut f = fixture("huge", "h");
    f.files.truncate(1);
    f.files[0].edges.clear();
    f.files[0].references.clear();
    f.files[0].nodes = (0..4097)
        .map(|i| node(&format!("n{i:04}"), "same", "function", "src/a.ts"))
        .collect();
    s.replace(&f)?;
    assert!(inspect(
        &s,
        "huge",
        n(CatalogNodeSelector::Names {
            names: vec!["same".into()]
        })
    )
    .is_err());
    let mut f = fixture("encoded", "enc");
    f.files.truncate(1);
    f.files[0].edges.clear();
    f.files[0].references.clear();
    let long = "\\\"".repeat(1900);
    f.files[0].nodes = (0..150)
        .map(|i| node(&format!("id{i}"), &long, "function", "src/a.ts"))
        .collect();
    s.replace(&f)?;
    assert!(inspect(
        &s,
        "encoded",
        n(CatalogNodeSelector::Kind {
            kind: "function".into()
        })
    )
    .is_err());
    assert_eq!(
        inspect(&s, "r", LocalIndexRequest::Stats)?["stats"]["nodes"],
        4
    );
    Ok(())
}

#[test]
fn histogram_and_same_repo_scan_refuse_before_unbounded_grouping() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("hist.sqlite");
    let mut w = Store::open(&db)?;
    w.replace(&fixture("r", "old"))?;
    w.replace(&fixture("peer", "p"))?;
    let conn = rusqlite::Connection::open(&db)?;
    // Independently forged relational string with tiny unchanged node JSON.
    conn.execute(
        "UPDATE node SET kind=? WHERE repo='r' AND id='a'",
        ["x".repeat(129)],
    )?;
    let reader = Store::open_read_only(&db)?;
    let err = inspect(&reader, "r", LocalIndexRequest::Stats).unwrap_err();
    assert!(err.to_string().contains("histogram scalar exceeds bound"));
    conn.execute("UPDATE node SET kind='class' WHERE repo='r' AND id='a'", [])?;
    conn.execute(
        "UPDATE file SET language=? WHERE repo='r' AND path='src/a.ts'",
        ["x".repeat(129)],
    )?;
    assert!(inspect(&reader, "r", LocalIndexRequest::Stats)
        .unwrap_err()
        .to_string()
        .contains("histogram scalar exceeds bound"));
    assert_eq!(
        inspect(&reader, "peer", LocalIndexRequest::Stats)?["stats"]["nodes"],
        4
    );
    // More rows in the selected repo than an unindexed scan may examine even
    // when the requested kind/substring has no match. A path count also refuses.
    let mut f = fixture("large", "l");
    f.files.truncate(1);
    f.files[0].edges.clear();
    f.files[0].references.clear();
    f.files[0].nodes = (0..32769)
        .map(|i| node(&format!("n{i:05}"), "f", "function", "src/a.ts"))
        .collect();
    w.replace(&f)?;
    assert!(inspect(
        &reader,
        "large",
        n(CatalogNodeSelector::Kind {
            kind: "class".into()
        })
    )
    .unwrap_err()
    .to_string()
    .contains("kind catalog scan exceeds node budget"));
    assert!(inspect(
        &reader,
        "large",
        n(CatalogNodeSelector::Substring {
            literal: "not-found".into()
        })
    )
    .unwrap_err()
    .to_string()
    .contains("literal substring scan exceeds node budget"));
    assert!(inspect(
        &reader,
        "large",
        LocalIndexRequest::Files {
            paths: vec!["src/a.ts".into()]
        }
    )
    .unwrap_err()
    .to_string()
    .contains("file node count exceeds scan budget"));
    Ok(())
}
