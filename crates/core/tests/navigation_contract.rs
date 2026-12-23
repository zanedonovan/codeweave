//! Adversarial graph shapes and boundary-sized source documents through the public reader.
use anyhow::Result;
use cg_core::{Edge, GraphFile, Node, Snapshot, Store};
use serde_json::{json, Value};
fn node(id: &str, kind: &str) -> Node {
    Node {
        id: id.into(),
        kind: kind.into(),
        name: id.into(),
        qualified_name: format!("ctx::{id}"),
        language: "rust".into(),
        file_path: "model.rs".into(),
        start_line: 1,
        end_line: 1,
        ..Default::default()
    }
}
fn edge(a: &str, b: &str, kind: &str, line: u32) -> Edge {
    Edge {
        source: a.into(),
        target: b.into(),
        kind: kind.into(),
        provenance: "tree-sitter".into(),
        line: Some(line),
        ..Default::default()
    }
}
fn fixture(nodes: Vec<Node>, edges: Vec<Edge>, source: Option<String>) -> Snapshot {
    Snapshot {
        repo: "r".into(),
        revision: "one".into(),
        files: vec![GraphFile {
            path: "model.rs".into(),
            language: "rust".into(),
            nodes,
            edges,
            source,
            ..Default::default()
        }],
    }
}
fn q(s: &Store, tool: &str, args: Value) -> Result<Value> {
    s.query(Some("r"), tool, &args)
}
#[test]
fn shortest_impact_distance_survives_zero_cost_containment_and_cycles() -> Result<()> {
    let mut s = Store::memory()?;
    s.replace(&fixture(
        vec![
            node("Root", "class"),
            node("Section", "class"),
            node("Logic", "method"),
            node("Client", "function"),
        ],
        vec![
            edge("Root", "Section", "contains", 1),
            edge("Section", "Logic", "contains", 2),
            edge("Logic", "Root", "references", 3),
            edge("Client", "Logic", "calls", 4),
        ],
        None,
    ))?;
    let r = q(&s, "impact", json!({"symbol":"Root","depth":3}))?;
    let v = r["nodes"].as_array().unwrap();
    let find = |id: &str| {
        v.iter().find(|x| x["id"] == id).unwrap()["depth"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(find("Logic"), 0);
    assert_eq!(find("Section"), 0);
    assert_eq!(find("Client"), 1);
    assert_eq!(r["truncated"], false);
    assert_eq!(v.len(), 3);
    Ok(())
}
#[test]
fn repeated_call_sites_and_cycle_expose_edge_budget_separately_from_node_budget() -> Result<()> {
    let mut s = Store::memory()?;
    let mut es: Vec<_> = (1..=4)
        .map(|i| edge("neighbor", "start", "calls", i))
        .collect();
    es.push(edge("start", "neighbor", "calls", 5));
    s.replace(&fixture(
        vec![node("start", "function"), node("neighbor", "function")],
        es,
        None,
    ))?;
    let v = q(&s, "impact", json!({"symbol":"start","depth":3,"limit":1}))?;
    assert_eq!(v["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(v["edges"].as_array().unwrap().len(), 4);
    assert_eq!(v["truncated"], true);
    let all = q(&s, "impact", json!({"symbol":"start","depth":3,"limit":2}))?;
    assert_eq!(all["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(all["edges"].as_array().unwrap().len(), 5);
    assert_eq!(all["truncated"], false);
    Ok(())
}
#[test]
fn fixed_context_caps_have_honest_truncation_and_closed_edge_endpoints() -> Result<()> {
    let mut s = Store::memory()?;
    let mut nodes = Vec::new();
    let mut es = Vec::new();
    for i in 0..16 {
        let a = format!("seed{i:02}");
        nodes.push(node(&a, "function"));
        for j in 0..3 {
            let b = format!("related{i:02}_{j}");
            nodes.push(node(&b, "method"));
            es.push(edge(&a, &b, "calls", j));
        }
    }
    s.replace(&fixture(nodes, es, None))?;
    let v = q(&s, "explore", json!({"query":"seed","maxFiles":1}))?;
    let ns = v["nodes"].as_array().unwrap();
    let es = v["edges"].as_array().unwrap();
    assert_eq!(ns.len(), 32);
    assert_eq!(v["truncated"], true);
    assert!(!es.is_empty());
    for e in es {
        for side in ["from", "to"] {
            assert!(ns
                .iter()
                .any(|n| n["id"] == e[side]["id"] && n["repo"] == e[side]["repo"]));
        }
    }
    let first = "a".repeat(48 * 1024 - 3);
    for (text, cut) in [(first.clone(), false), (format!("{first}\nb"), true)] {
        s.replace(&fixture(vec![], vec![], Some(text)))?;
        let r = q(&s, "node", json!({"file":"model.rs","offset":1,"limit":2}))?;
        assert_eq!(r["code"]["text"].as_str().unwrap().len(), 48 * 1024);
        assert_eq!(r["code"]["endLine"], 1);
        assert_eq!(r["code"]["byteTruncated"], cut);
    }
    Ok(())
}
#[test]
fn search_treats_unknown_and_empty_fields_as_text_not_permission_to_list_everything() -> Result<()>
{
    let mut s = Store::memory()?;
    s.replace(&fixture(
        vec![
            node("other:pay", "function"),
            node("kind:", "method"),
            node("random", "function"),
        ],
        vec![],
        None,
    ))?;
    for (text, k, first) in [
        ("other:pay   ", "function", "other:pay"),
        ("kind:", "method", "kind:"),
    ] {
        let v = q(&s, "search", json!({"query":text,"kind":k}))?;
        assert_eq!(v["nodes"][0]["id"], first);
        assert!(!v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"] == "random"));
    }
    assert!(q(&s, "node", json!({"symbol":"random","line":"one"}))
        .unwrap_err()
        .to_string()
        .contains("integer"));
    Ok(())
}
#[test]
fn cancelled_and_corrupt_read_views_do_not_contaminate_other_repositories_or_next_revision(
) -> Result<()> {
    let t = tempfile::tempdir()?;
    let db = t.path().join("graph");
    let mut w = Store::open(&db)?;
    let snap = fixture(vec![node("n", "function")], vec![], None);
    w.replace(&snap)?;
    let mut peer = snap.clone();
    peer.repo = "peer".into();
    w.replace(&peer)?;
    w.set_provenance("r", "one", &json!({"commit":"c1"}))?;
    w.set_provenance("peer", "one", &json!({"commit":"independent"}))?;
    let raw = rusqlite::Connection::open(&db)?;
    raw.execute("UPDATE provenance SET data='not json' WHERE repo='r'", [])?;
    let s = Store::open_read_only(&db)?;
    assert!(s
        .query_cancellable(Some("r"), "status", &json!({}), || true)
        .unwrap_err()
        .to_string()
        .contains("cancelled"));
    assert!(s
        .query_cancellable(Some("r"), "status", &json!({}), || false)
        .is_err());
    assert_eq!(
        s.query_cancellable(Some("peer"), "status", &json!({}), || false)?["provenance"]["commit"],
        "independent"
    );
    let mut repaired = snap;
    repaired.revision = "two".into();
    w.replace_if_revision(&repaired, Some("one"))?;
    let r = s.query_cancellable(Some("r"), "status", &json!({}), || false)?;
    assert_eq!(r["revision"], "two");
    assert!(r["provenance"].is_null());
    Ok(())
}

/// Populate the physical retained-source index in one SQLite transaction instead of parsing
/// 200,000 identical generated documents through a language parser. This tests query budget /
/// isolation on real postings, not indexing throughput. No query plan or progress limit is patched.
#[test]
fn ubiquitous_text_exceeds_real_vm_budget_but_a_rare_literal_is_still_available() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("graph");
    let mut store = Store::open(&file)?;
    store.replace(&fixture(
        vec![],
        vec![],
        Some("unique receipt marker".to_owned()),
    ))?;
    let raw = rusqlite::Connection::open(&file)?;
    raw.execute_batch(r#"
    PRAGMA foreign_keys=ON;
    BEGIN;
    WITH RECURSIVE seq(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM seq WHERE i<200000)
    INSERT INTO file(repo,path,language,data,source,ord)
      SELECT 'r',printf('gen/f%06d.rs',i),'rust',json_object('path',printf('gen/f%06d.rs',i),'language','rust'),
             'common phrase',i FROM seq;
    INSERT INTO file(repo,path,language,data,source,ord) VALUES('r','zz-review/common.rs','rust','{"path":"zz-review/common.rs","language":"rust"}','common phrase',200001);
    INSERT INTO text_map(repo,path,bytes)
      SELECT repo,path,length(source) FROM file WHERE repo='r' AND path != 'model.rs';
    INSERT INTO text_fts(rowid,folded) SELECT sid,'common phrase' FROM text_map WHERE repo='r' AND path != 'model.rs';
    COMMIT;
    "#)?;
    let err = q(
        &store,
        "text_search",
        json!({"query":"common phrase","path":"zz-review"}),
    )
    .unwrap_err();
    assert!(err.to_string().contains("work budget"), "{err:#}");
    let narrow = q(&store, "text_search", json!({"query":"unique receipt"}))?;
    assert_eq!(narrow["matches"][0]["file"], "model.rs");
    assert_eq!(narrow["indexedSourceFiles"], 200002);
    Ok(())
}

#[test]
fn node_file_view_lists_distinct_incoming_files_with_a_truthful_cap() -> Result<()> {
    let mut store = Store::memory()?;
    let mut snap = fixture(vec![node("api", "function")], vec![], None);
    for i in 0..65 {
        let path = format!("clients/c{i:02}.rs");
        let mut n = node(&format!("c{i:02}"), "function");
        n.file_path = path.clone();
        let es = vec![
            edge(&n.id, "api", "calls", 1),
            edge(&n.id, "api", "calls", 2),
        ];
        snap.files.push(GraphFile {
            path,
            nodes: vec![n],
            edges: es,
            ..Default::default()
        });
    }
    store.replace(&snap)?;
    let v = q(
        &store,
        "node",
        json!({"file":"model.rs","symbolsOnly":true}),
    )?;
    assert_eq!(v["localDependentFiles"].as_array().unwrap().len(), 64);
    assert_eq!(v["localDependentFiles"][0], "clients/c00.rs");
    assert_eq!(v["localDependentFiles"][63], "clients/c63.rs");
    assert_eq!(v["dependentFilesTruncated"], true);
    snap.files.pop();
    store.replace(&snap)?;
    let w = q(&store, "node", json!({"file":"model.rs"}))?;
    assert_eq!(w["localDependentFiles"], v["localDependentFiles"]);
    assert_eq!(w["dependentFilesTruncated"], false);
    Ok(())
}

#[path = "support/local_graph_contract.rs"]
mod local_graph_observations;

#[test]
fn virtual_dispatch_is_a_site_qualifier_not_execution_or_a_mutable_rowid() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("graph");
    let mut possibility = edge("base", "impl", "calls", 4);
    possibility.provenance = "heuristic".into();
    possibility.metadata = json!({"dispatch":"possible-virtual","runtimeVerified":false});
    let direct = Edge {
        metadata: Value::Null,
        ..possibility.clone()
    };
    let exact = Edge {
        provenance: "scip".into(),
        ..possibility.clone()
    };
    let other = Edge {
        column: Some(0),
        ..direct.clone()
    };
    let nodes = vec![node("base", "method"), node("impl", "method")];
    let evidence = fixture(
        nodes.clone(),
        vec![possibility.clone(), direct.clone(), exact, other],
        None,
    );
    let mut w = Store::open(&db)?;
    w.replace(&evidence)?;
    let read = |s: &Store| s.query(Some("r"), "callers", &json!({"symbol":"impl","limit":32}));
    let assert_site = |s: &Store| -> Result<()> {
        let r = read(s)?;
        let es = r["edges"].as_array().unwrap();
        assert_eq!(es.len(), 3); // public trails group indistinguishable parallel facts at this exact site
        for e in es {
            if e["provenance"] == "heuristic" && e["column"].is_null() {
                assert_eq!(e["semantics"], "possible-virtual");
            } else {
                assert!(e.get("semantics").is_none());
            }
        }
        Ok(())
    };
    assert_site(&w)?;
    drop(w);
    rusqlite::Connection::open(&db)?.execute_batch("VACUUM")?;
    assert_site(&Store::open_read_only(&db)?)?;
    // A prior schema-v4 file remains readable. Absence of a recorded
    // qualifier is not evidence that a call actually executed.
    rusqlite::Connection::open(&db)?.execute_batch("DROP TABLE virtual_site")?;
    let old = Store::open_read_only(&db)?;
    assert!(read(&old)?["edges"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e.get("semantics").is_none()));
    drop(old);
    let mut w = Store::open(&db)?;
    assert!(read(&w)?["edges"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e.get("semantics").is_none()));
    w.replace(&evidence)?;
    assert_site(&w)?;
    w.replace(&fixture(nodes, vec![direct], None))?;
    assert!(read(&w)?["edges"].as_array().unwrap()[0]
        .get("semantics")
        .is_none());
    Ok(())
}

#[test]
fn structural_call_qualifier_is_retained_and_withdrawn_without_relabeling_compiler_sites(
) -> Result<()> {
    let mut store = Store::memory()?;
    let mut structural = edge("caller", "signature", "calls", 4);
    structural.provenance = "heuristic".into();
    structural.metadata = json!({"dispatch":"declared-signature","basis":"ts-callable-type-property","runtimeVerified":false});
    let exact = Edge {
        provenance: "scip".into(),
        ..structural.clone()
    };
    let unlabeled = Edge {
        column: Some(21),
        metadata: json!({"dispatch":"declared-signature","basis":"unrelated"}),
        ..structural.clone()
    };
    let nodes = vec![node("caller", "function"), node("signature", "method")];
    store.replace(&fixture(
        nodes.clone(),
        vec![structural, exact.clone(), unlabeled.clone()],
        None,
    ))?;
    let read = |s: &Store| s.query(Some("r"), "callers", &json!({"symbol":"signature"}));
    let g = read(&store)?;
    let es = g["edges"].as_array().unwrap();
    assert_eq!(3, es.len());
    for x in es {
        if x["provenance"] == "heuristic" && x["column"].is_null() {
            assert_eq!(x["semantics"], "declared-signature");
        } else {
            assert!(x.get("semantics").is_none());
        }
    }
    store.replace(&fixture(nodes, vec![exact, unlabeled], None))?;
    assert!(!read(&store)?.to_string().contains("declared-signature"));
    Ok(())
}

#[test]
fn kind_scan_keeps_one_wal_view_and_rejects_partial_results() -> Result<()> {
    use cg_core::ScanEnd;
    use std::ops::ControlFlow::{Break, Continue};
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("archive");
    let mut writer = Store::open(&path)?;
    let old = fixture(
        vec![
            node("alpha", "function"),
            node("beta", "function"),
            node("C", "class"),
        ],
        vec![],
        None,
    );
    writer.replace(&old)?;
    let mut foreign = fixture(
        vec![node("alpha", "function"), node("foreign", "function")],
        vec![],
        None,
    );
    foreign.repo = "other".into();
    writer.replace(&foreign)?;
    let mut reader = Store::open_read_only(&path)?;
    assert!(reader.optimize_planner().is_err());
    let view = reader.read_view()?;
    let mut observed = vec![];
    let mut new = fixture(vec![node("new", "function")], vec![], None);
    new.revision = "two".into();
    assert_eq!(
        view.visit_node_ids_by_kind("r", "function", 2, |id| {
            if observed.is_empty() {
                writer.replace_if_revision(&new, Some("one"))?;
            }
            let found = view.nodes_by_ids("r", &[id.to_owned()])?;
            observed.push(found.get(id).unwrap().name.clone());
            Ok(Continue(()))
        })?,
        ScanEnd::Complete
    );
    assert_eq!(observed, ["alpha", "beta"]);
    let mut clipped = vec![];
    assert_eq!(
        view.visit_node_ids_by_kind("r", "function", 1, |id| {
            clipped.push(id.to_owned());
            Ok(Continue(()))
        })?,
        ScanEnd::Limit
    );
    assert_eq!(clipped, ["alpha"]);
    assert_eq!(
        view.visit_node_ids_by_kind("r", "function", 3, |id| {
            assert_eq!(id, "alpha");
            Ok(Break(()))
        })?,
        ScanEnd::Stopped
    );
    assert!(view
        .visit_node_ids_by_kind("r", "function", 2, |_| anyhow::bail!("consumer stopped"))
        .is_err());
    assert_eq!(
        view.visit_node_ids_by_kind("r", "unknown", 1, |_| unreachable!())?,
        ScanEnd::Complete
    );
    assert!(view
        .visit_node_ids_by_kind("missing", "function", 1, |_| unreachable!())
        .is_err());
    for bad in [0, 100_001] {
        assert!(view
            .visit_node_ids_by_kind("r", "function", bad, |_| unreachable!())
            .is_err());
    }
    assert!(view
        .visit_node_ids_by_kind("r", "x\n", 1, |_| unreachable!())
        .is_err());
    writer.optimize_planner()?;
    drop(view);
    let next = reader.read_view()?;
    assert_eq!(next.snapshot_revision("r")?, "two");
    let mut names = vec![];
    next.visit_node_ids_by_kind("r", "function", 2, |id| {
        names.push(id.to_owned());
        Ok(Continue(()))
    })?;
    assert_eq!(names, ["new"]);
    assert_eq!(next.snapshot_revision("other")?, "one");
    Ok(())
}

#[test]
fn retained_observation_checks_identity_before_source_and_scope() -> Result<()> {
    use cg_core::IndexedSource::*;
    use sha2::{Digest, Sha256};
    let temp = tempfile::tempdir()?;
    let p = temp.path().join("archive");
    let mut db = Store::open(&p)?;
    let text = "fn legit() {}";
    let mut s = fixture(vec![], vec![], Some(text.into()));
    s.files[0].content_hash = format!("{:x}", Sha256::digest(text.as_bytes()));
    let mut secret = s.files[0].clone();
    secret.path = "secrets.yaml".into();
    s.files.push(secret);
    db.replace(&s)?;
    let old = db.read_view()?;
    assert!(matches!(old.indexed_source("r", "absent.rs")?, NotIndexed));
    assert!(matches!(old.indexed_source("r", "secrets.yaml")?, Withheld));
    assert!(old.indexed_source("absent", "model.rs").is_err());
    for bad in [
        "",
        "../model.rs",
        "/model.rs",
        "C:/model.rs",
        "model.rs\0",
        "dir\\file",
        "./model.rs",
    ] {
        assert!(old.indexed_source("r", bad).is_err());
    }
    let faults = rusqlite::Connection::open(&p)?;
    faults.execute(
        "UPDATE file SET source='DIFFERENT NONPUBLIC BODY' WHERE path='model.rs'",
        [],
    )?;
    assert!(
        matches!(old.indexed_source("r","model.rs")?,Available{retained:Some(t),..} if t==text)
    );
    drop(old);
    let error = format!(
        "{:#}",
        db.read_view()?.indexed_source("r", "model.rs").unwrap_err()
    );
    assert!(error.contains("indexed digest") && !error.contains("NONPUBLIC"));
    faults.execute("UPDATE file SET source=NULL WHERE path='model.rs'", [])?;
    assert!(matches!(
        db.read_view()?.indexed_source("r", "model.rs")?,
        Available { retained: None, .. }
    ));
    faults.execute(
        "UPDATE file SET data=json_set(data,'$.path','other.rs') WHERE path='model.rs'",
        [],
    )?;
    assert!(db.read_view()?.indexed_source("r", "model.rs").is_err());
    Ok(())
}
