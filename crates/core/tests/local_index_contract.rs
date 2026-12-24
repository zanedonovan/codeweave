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
    assert!(inspect(&reader, "large", inventory(&["missing.ts"]))
        .unwrap_err()
        .to_string()
        .contains("local SCIP pin census"));
    Ok(())
}

const SCIP_KEY: &str = "scip-ts npm sample 1.0.0 Target#";
const SCIP_VERSION: &str = "scip-ts npm sample 2.0.0 Target#";
const SCIP_CASE: &str = "scip-ts npm sample 1.0.0 target#";
const SCIP_MISSING: &str = "scip-ts npm other 1.0.0 Missing#";

fn pin(id: &str, path: &str, key: Option<&str>) -> Node {
    let mut n = node(id, id, "class", path);
    n.scip_symbol = key.map(str::to_owned);
    n
}
fn stored_ref(owner: &str, key: Option<&str>, kind: &str, line: u32) -> Reference {
    Reference {
        from_node_id: owner.into(),
        reference_kind: kind.into(),
        reference_name: "unused-name".into(),
        scip_symbol: key.map(str::to_owned),
        line,
        column: 7,
        source_file_path: Some("not-the-relational-owner.ts".into()),
        ..Default::default()
    }
}
fn scip_fixture(repo: &str, revision: &str) -> Snapshot {
    let a = "src/a.ts";
    let b = "src/ab.ts";
    let mut z = pin("z", a, Some(SCIP_VERSION));
    z.start_line = 1;
    Snapshot {
        repo: repo.into(),
        revision: revision.into(),
        files: vec![
            GraphFile {
                path: a.into(),
                language: "typescript".into(),
                source: Some("private-source-marker".into()),
                nodes: vec![
                    z,
                    pin("a", a, Some(SCIP_KEY)),
                    pin("local", a, Some("local 42")),
                    pin("short", a, Some("short")),
                    pin("plain", a, None),
                ],
                references: vec![
                    stored_ref("a", Some(SCIP_KEY), "calls", 8),
                    stored_ref("a", Some(SCIP_KEY), "calls", 8),
                    stored_ref("a", Some(SCIP_KEY), "calls", 10),
                    stored_ref("a", Some(SCIP_KEY), "type_ref", 7),
                    stored_ref("a", Some(SCIP_KEY), "overrides", 13),
                    stored_ref("a", Some(SCIP_VERSION), "calls", 11),
                    stored_ref("a", Some(SCIP_CASE), "calls", 6),
                    stored_ref("a", Some(SCIP_MISSING), "calls", 9),
                    stored_ref("local", Some("local 42"), "calls", 5),
                    stored_ref("short", Some("short"), "calls", 5),
                    stored_ref("plain", None, "calls", 5),
                ],
                ..Default::default()
            },
            GraphFile {
                path: b.into(),
                language: "typescript".into(),
                nodes: vec![pin("b", b, Some(SCIP_KEY)), pin("case", b, Some(SCIP_CASE))],
                references: vec![
                    stored_ref("b", Some(SCIP_KEY), "calls", 2),
                    // The stored owner is z in a.ts, not the GraphFile carrying
                    // this reference or its optional extracting-file label.
                    stored_ref("z", Some(SCIP_KEY), "calls", 3),
                ],
                ..Default::default()
            },
        ],
    }
}
fn inventory(paths: &[&str]) -> LocalIndexRequest {
    LocalIndexRequest::ScipInventory {
        paths: paths.iter().map(|p| (*p).to_owned()).collect(),
    }
}
fn group(path: &str, key: &str, kind: &str, records: u64, line: Option<u32>, pins: u64) -> Value {
    json!({"ownerFilePath":path,"symbolFull":key,"kind":kind,"storedRecordCount":records,
        "firstStoredLine":line,"localStoredPinCount":pins})
}

#[test]
fn exact_scip_inventory_stored_owner_keys_multiplicity_and_nulls() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("inventory.sqlite");
    let mut w = Store::open(&db)?;
    w.replace(&scip_fixture("r", "old"))?;
    w.replace(&scip_fixture("peer", "p"))?;
    let conn = rusqlite::Connection::open(&db)?;
    // SQL permits absent lines in stored references. The public publication
    // model uses u32, so use actual relational NULLs for this archive control.
    assert_eq!(
        conn.execute(
            "UPDATE ref SET line=NULL WHERE repo='r' AND src='a' AND kind='calls' AND line=10",
            []
        )?,
        1
    );
    assert_eq!(
        conn.execute(
            "UPDATE ref SET line=NULL WHERE repo='r' AND scip=?",
            [SCIP_MISSING]
        )?,
        1
    );
    let r = Store::open_read_only(&db)?;
    let request: LocalIndexRequest = serde_json::from_value(
        json!({"operation":"scipInventory","paths":["src/a.ts","src/a.ts","src/no.ts","SRC/a.ts"]}),
    )?;
    let actual = inspect(&r, "r", request)?;
    assert_eq!(
        actual,
        json!({"repo":"r","revision":"old","operation":"scipInventory",
        "pins":[
            {"ownerFilePath":"src/a.ts","nodeId":"a","kind":"class","symbolFull":SCIP_KEY,"startLine":2},
            {"ownerFilePath":"src/a.ts","nodeId":"z","kind":"class","symbolFull":SCIP_VERSION,"startLine":1}
        ],"referenceGroups":[
            group("src/a.ts",SCIP_MISSING,"calls",1,None,0),
            group("src/a.ts",SCIP_KEY,"calls",4,Some(3),2),
            group("src/a.ts",SCIP_KEY,"overrides",1,Some(13),2),
            group("src/a.ts",SCIP_KEY,"type_ref",1,Some(7),2),
            group("src/a.ts",SCIP_CASE,"calls",1,Some(6),1),
            group("src/a.ts",SCIP_VERSION,"calls",1,Some(11),1)
        ]})
    );
    assert!(!actual.to_string().contains("private-source-marker"));
    assert!(!actual.to_string().contains("not-the-relational-owner"));
    let both = inspect(&r, "r", inventory(&["src/ab.ts", "src/a.ts"]))?;
    assert_eq!(both["pins"].as_array().unwrap().len(), 4);
    assert_eq!(
        both["referenceGroups"][6],
        group("src/ab.ts", SCIP_KEY, "calls", 1, Some(2), 2)
    );
    for paths in [&[][..], &["src/no.ts"][..], &["SRC/A.ts"][..]] {
        assert_eq!(
            inspect(&r, "r", inventory(paths))?,
            json!({"repo":"r","revision":"old","operation":"scipInventory","pins":[],"referenceGroups":[]})
        );
    }
    for p in [
        "../outside",
        "/absolute",
        "src//a.ts",
        "src/./a.ts",
        "src\\a.ts",
    ] {
        assert!(inspect(&r, "r", inventory(&[p])).is_err());
    }
    assert!(inspect(&r, "r", inventory(&["src/a.ts"; 65])).is_err());
    assert!(inspect(&r, "r", inventory(&[&"x".repeat(2049), &"x".repeat(2049)])).is_err());
    assert!(inspect(&r, "absent", inventory(&["src/a.ts"])).is_err());
    assert!(
        serde_json::from_value::<LocalIndexRequest>(json!({"operation":"scipInventory"})).is_err()
    );
    assert!(serde_json::from_value::<LocalIndexRequest>(
        json!({"operation":"scipInventory","paths":[],"source":true})
    )
    .is_err());
    let stats = inspect(&r, "r", LocalIndexRequest::Stats)?;
    // The relationship anchor is a stored reference, not a synthesized edge.
    assert_eq!(stats["stats"]["referenceSites"], 13);
    assert_eq!(stats["stats"]["explicitEdges"], 0);
    assert_eq!(stats["stats"]["nodes"], 7);
    Ok(())
}

#[test]
fn scip_inventory_pinned_retraction_and_independent_fresh() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("inventory.sqlite");
    let mut w = Store::open(&db)?;
    let original = scip_fixture("r", "old");
    let peer = scip_fixture("peer", "p");
    w.replace(&original)?;
    w.replace(&peer)?;
    let reader = Store::open_read_only(&db)?;
    let old = reader.read_view()?;
    let q = inventory(&["src/a.ts"]);
    let before = serde_json::to_value(old.inspect_index("r", &q)?)?;
    assert_eq!(before["referenceGroups"][1]["localStoredPinCount"], 2);
    let mut current = original;
    current.revision = "new".into();
    current.files[1].nodes.retain(|n| n.id != "b");
    current.files[1]
        .references
        .retain(|r| r.from_node_id != "b");
    w.replace_if_revision(&current, Some("old"))?;
    assert_eq!(serde_json::to_value(old.inspect_index("r", &q)?)?, before);
    drop(old);
    let got = inspect(&reader, "r", inventory(&["src/a.ts"]))?;
    assert_eq!(got["revision"], "new");
    assert_eq!(got["referenceGroups"][1]["localStoredPinCount"], 1);
    let mut fresh = Store::open(dir.path().join("fresh.sqlite"))?;
    fresh.replace(&peer)?;
    fresh.replace(&current)?;
    assert_eq!(inspect(&fresh, "r", inventory(&["src/a.ts"]))?, got);
    // Republish identical stored input: inventory is read-only and repeatable.
    w.replace_if_revision(&current, Some("new"))?;
    assert_eq!(inspect(&reader, "r", inventory(&["src/a.ts"]))?, got);
    assert_eq!(
        inspect(&reader, "peer", inventory(&["src/a.ts"]))?["referenceGroups"][1]
            ["localStoredPinCount"],
        2
    );
    w.create_repository("pending")?;
    assert!(inspect(&reader, "pending", inventory(&[])).is_err());
    w.drop_repo("r")?;
    assert!(inspect(&reader, "r", inventory(&["src/a.ts"])).is_err());
    assert_eq!(
        inspect(&reader, "peer", inventory(&["src/a.ts"]))?["revision"],
        "p"
    );
    Ok(())
}

#[test]
fn scip_inventory_refuses_invalid_selected_owner_metadata_and_incomplete_key_census() -> Result<()>
{
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("inventory.sqlite");
    let mut w = Store::open(&db)?;
    w.replace(&scip_fixture("r", "old"))?;
    w.replace(&scip_fixture("peer", "p"))?;
    let c = rusqlite::Connection::open(&db)?;
    let r = Store::open_read_only(&db)?;
    let reject = || inspect(&r, "r", inventory(&["src/a.ts"])).is_err();
    // Selected relational and encoded owner need to agree.
    c.execute("UPDATE node SET data=json_set(data,'$.filePath','src/forged.ts') WHERE repo='r' AND id='a'",[])?;
    assert!(reject());
    c.execute(
        "UPDATE node SET data=json_set(data,'$.filePath','src/a.ts') WHERE repo='r' AND id='a'",
        [],
    )?;
    // Null-key selected rows still require valid kind/line/column.
    for (column, bad, good) in [
        ("line", "0", "5"),
        ("col", "-1", "7"),
        ("kind", "'bad kind'", "'calls'"),
    ] {
        assert_eq!(
            c.execute(
                &format!("UPDATE ref SET {column}={bad} WHERE repo='r' AND src='plain'"),
                []
            )?,
            1
        );
        assert!(reject(), "invalid selected reference {column}");
        c.execute(
            &format!("UPDATE ref SET {column}={good} WHERE repo='r' AND src='plain'"),
            [],
        )?;
    }
    c.execute(
        "UPDATE ref SET scip=x'ff' WHERE repo='r' AND src='plain'",
        [],
    )?;
    assert!(reject());
    c.execute(
        "UPDATE ref SET scip=NULL WHERE repo='r' AND src='plain'",
        [],
    )?;
    // Nonselected malformed keys cannot be silently ignored when counting all
    // local pins, even for an empty/missing selected path.
    for key in ["", "contains\ncontrol", &"x".repeat(4097)] {
        c.execute("UPDATE node SET scip=? WHERE repo='r' AND id='b'", [key])?;
        assert!(inspect(&r, "r", inventory(&["missing.ts"])).is_err());
    }
    c.execute("UPDATE node SET scip=x'ff' WHERE repo='r' AND id='b'", [])?;
    assert!(reject());
    c.execute(
        "UPDATE node SET scip=CAST(x'ff' AS TEXT) WHERE repo='r' AND id='b'",
        [],
    )?;
    assert!(reject());
    c.execute(
        "UPDATE node SET scip=? WHERE repo='r' AND id='b'",
        [SCIP_KEY],
    )?;
    assert!(inspect(&r, "r", inventory(&["src/a.ts"])).is_ok());
    // Keep an actual selected node with no local file even when a peer has
    // that exact path. No cross-repo substitute may make it look complete.
    c.execute_batch(
        "PRAGMA foreign_keys=OFF; DELETE FROM file WHERE repo='r' AND path='src/a.ts';",
    )?;
    assert!(reject());
    assert_eq!(
        inspect(&r, "peer", inventory(&["src/a.ts"]))?["pins"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    Ok(())
}

#[test]
fn scip_inventory_counts_null_records_before_projection_and_bounds_serialized_reply() -> Result<()>
{
    let mut w = Store::memory()?;
    let mut f = fixture("bounded", "old");
    f.files.truncate(1);
    f.files[0].edges.clear();
    f.files[0].references = vec![stored_ref("a", None, "calls", 2); 4093];
    w.replace(&f)?;
    let v = inspect(&w, "bounded", inventory(&["src/a.ts"]))?;
    assert_eq!(v["pins"], json!([]));
    assert_eq!(v["referenceGroups"], json!([]));
    f.files[0]
        .references
        .push(stored_ref("a", None, "calls", 2));
    w.replace(&f)?;
    assert!(inspect(&w, "bounded", inventory(&["src/a.ts"]))
        .unwrap_err()
        .to_string()
        .contains("exceeds budget"));
    f.files[0].references.clear();
    f.files[0].nodes = (0..4097)
        .map(|i| node(&format!("n{i:04}"), "f", "function", "src/a.ts"))
        .collect();
    w.replace(&f)?;
    assert!(inspect(&w, "bounded", inventory(&["src/a.ts"]))
        .unwrap_err()
        .to_string()
        .contains("exceeds budget"));
    f.files[0].nodes = vec![node("a", "f", "function", "src/a.ts")];
    let prefix = "scip-ts npm sample 1.0.0 ";
    let max_key = format!("{prefix}{}", "x".repeat(4096 - prefix.len()));
    // One small grouped reply cannot hide over 2 MiB of raw projected rows.
    f.files[0].references = vec![stored_ref("a", Some(&max_key), "calls", 2); 513];
    w.replace(&f)?;
    assert!(inspect(&w, "bounded", inventory(&["src/a.ts"]))
        .unwrap_err()
        .to_string()
        .contains("exceeds budget"));
    f.files[0].references.clear();
    let key = format!("scip-ts npm sample 1.0.0 {}#", "\\\"".repeat(1900));
    f.files[0].nodes = (0..100)
        .map(|i| pin(&format!("n{i:03}"), "src/a.ts", Some(&key)))
        .collect();
    w.replace(&f)?;
    assert!(inspect(&w, "bounded", inventory(&["src/a.ts"]))
        .unwrap_err()
        .to_string()
        .contains("serialized reply"));
    Ok(())
}

#[test]
fn scip_inventory_bounds_all_local_key_bytes_even_without_selected_rows() -> Result<()> {
    let mut w = Store::memory()?;
    let mut f = fixture("keybytes", "old");
    f.files.truncate(1);
    f.files[0].edges.clear();
    f.files[0].references.clear();
    let prefix = "scip-ts npm sample 1.0.0 ";
    let key = format!("{prefix}{}", "x".repeat(4096 - prefix.len()));
    // 8192*4096 is exactly the local key-byte cap, not the selected-row cap.
    f.files[0].nodes = (0..8192)
        .map(|i| pin(&format!("n{i:04}"), "src/a.ts", Some(&key)))
        .collect();
    w.replace(&f)?;
    assert_eq!(
        inspect(&w, "keybytes", inventory(&["missing.ts"]))?["pins"],
        json!([])
    );
    f.files[0]
        .nodes
        .push(pin("overflow", "src/a.ts", Some(SCIP_KEY)));
    w.replace(&f)?;
    assert!(inspect(&w, "keybytes", inventory(&["missing.ts"]))
        .unwrap_err()
        .to_string()
        .contains("local SCIP pin census"));
    Ok(())
}
