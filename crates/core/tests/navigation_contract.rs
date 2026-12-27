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

#[test]
fn explicit_repository_lifecycle_preserves_old_readers_and_scope() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("graph.sqlite3");
    let mut store = Store::open(&db)?;
    let first = store.create_repository("r")?;
    assert!(first.starts_with("cg-unindexed:v1:"));
    assert!(store.create_repository("r").is_err());
    let reader = Store::open_read_only(&db)?;
    let empty = reader.read_view()?;
    assert!(empty.unindexed("r")?);
    assert_eq!(empty.published_at_iso_optional("r")?, None);
    assert!(empty.published_at_iso("r").is_err());
    assert_eq!(empty.published_scan("r")?, None);
    assert!(empty.unindexed("unknown").is_err());
    assert_eq!(empty.snapshot_revision("r")?, first);
    assert_eq!(
        empty.query(Some("r"), "status", &json!({}))?["index"]["state"],
        "unindexed"
    );
    assert!(empty.query(Some("unknown"), "status", &json!({})).is_err());

    let mut qualified = edge("n", "helper", "calls", 1);
    qualified.provenance = "heuristic".into();
    qualified.metadata = json!({"dispatch":"possible-virtual"});
    let mut snap = fixture(
        vec![node("n", "function"), node("helper", "function")],
        vec![qualified],
        Some("fn n() { helper(); } // unique_clear_marker\n".into()),
    );
    use sha2::{Digest, Sha256};
    snap.files[0].content_hash = format!(
        "{:x}",
        Sha256::digest(snap.files[0].source.as_ref().unwrap())
    );
    snap.files[0].references.push(cg_core::Reference {
        from_node_id: "n".into(),
        reference_name: "external".into(),
        reference_kind: "calls".into(),
        line: 1,
        column: 7,
        ..Default::default()
    });
    let raw = vec![("old-cache-key".into(), snap.files[0].clone())];
    let scan = cg_core::ScanAccounting::from_counts(1, 2, 0, 0, 0)?;
    let forged = Snapshot {
        revision: first.clone(),
        ..snap.clone()
    };
    assert!(store.replace_if_revision(&forged, Some(&first)).is_err());
    assert!(store
        .set_provenance("r", &first, &json!({"commit":"unavailable"}))
        .is_err());
    store.replace_with_scan_evidence(
        &snap,
        Some(&first),
        &raw,
        &json!({"health":{}}),
        Some(&json!({"commit":"old"})),
        &scan,
    )?;
    assert!(empty.unindexed("r")?);
    assert_eq!(empty.published_scan("r")?, None);
    drop(empty);
    let mut peer = snap.clone();
    peer.repo = "peer".into();
    store.replace(&peer)?;
    let old = reader.read_view()?;
    assert_eq!(old.published_scan("r")?, Some(scan.clone()));
    assert_eq!(
        old.query(Some("r"), "status", &json!({}))?["index"]["state"],
        "complete"
    );
    assert!(old.published_at_iso_optional("r")?.is_some());
    assert!(store.clear_repository("r", &first).is_err());
    let trigger = rusqlite::Connection::open(&db)?;
    for table in [
        "file",
        "node",
        "edge",
        "ref",
        "raw_cache",
        "provenance",
        "text_map",
        "publication_scan",
        "derivation_evidence",
        "qualified_call_publication",
        "virtual_site",
    ] {
        let n: u64 = trigger.query_row(
            &format!("SELECT count(*) FROM {table} WHERE repo='r'"),
            [],
            |r| r.get(0),
        )?;
        assert!(n > 0, "positive scope missing in {table}");
    }
    trigger.execute_batch("CREATE TRIGGER reject_clear BEFORE INSERT ON repo WHEN NEW.id='r' AND NEW.revision LIKE 'cg-unindexed:%' BEGIN SELECT RAISE(ABORT,'test fault'); END;")?;
    assert!(store.clear_repository("r", "one").is_err());
    assert_eq!(store.revision("r")?.as_deref(), Some("one"));
    assert_eq!(old.published_scan("r")?, Some(scan.clone()));
    trigger.execute_batch("DROP TRIGGER reject_clear;")?;
    let fresh = store.clear_repository("r", "one")?;
    assert_ne!(fresh, first);
    assert_eq!(old.snapshot_revision("r")?, "one");
    assert!(
        matches!(old.indexed_source("r","model.rs")?,cg_core::IndexedSource::Available{retained:Some(ref t),..} if t.contains("unique_clear_marker"))
    );
    for table in [
        "file",
        "node",
        "edge",
        "ref",
        "raw_cache",
        "provenance",
        "text_map",
        "publication_scan",
        "derivation_evidence",
        "qualified_call_publication",
        "virtual_site",
        "contract_site",
        "redux_dispatch_site",
    ] {
        let n: u64 = trigger.query_row(
            &format!("SELECT count(*) FROM {table} WHERE repo='r'"),
            [],
            |r| r.get(0),
        )?;
        assert_eq!(n, 0, "scope left in {table}");
    }
    assert!(store.raw_cache("r")?.is_empty());
    assert_eq!(
        trigger.query_row::<u64, _, _>("SELECT count(*) FROM names", [], |r| r.get(0))?,
        2
    );
    assert_eq!(old.published_scan("r")?, Some(scan));
    assert_eq!(
        old.query(Some("peer"), "status", &json!({}))?["counts"]["nodes"],
        2
    );
    drop(old);
    let now = reader.read_view()?;
    assert!(now.unindexed("r")?);
    assert_eq!(now.published_at_iso_optional("r")?, None);
    assert!(matches!(
        now.indexed_source("r", "model.rs")?,
        cg_core::IndexedSource::NotIndexed
    ));
    assert_eq!(
        now.query(Some("r"), "search", &json!({"query":"helper"}))?["nodes"],
        json!([])
    );
    assert_eq!(
        now.query(Some("r"), "status", &json!({}))?["counts"]["files"],
        0
    );
    assert_eq!(
        now.query(Some("peer"), "status", &json!({}))?["counts"]["nodes"],
        2
    );
    assert!(store.clear_repository("r", "one").is_err());
    assert!(store.replace_if_revision(&snap, Some(&first)).is_err());
    drop(now);
    snap.revision = "two".into();
    store.replace_if_revision(&snap, Some(&fresh))?;
    let end = reader.read_view()?;
    assert!(!end.unindexed("r")?);
    assert_eq!(
        end.query(Some("r"), "status", &json!({}))?["index"]["state"],
        "publishedUnqualified"
    );
    assert_eq!(end.snapshot_revision("r")?, "two");
    Ok(())
}

#[test]
fn scan_receipts_are_revision_bound_atomic_and_validate_physical_schema() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("graph.sqlite3");
    let mut store = Store::open(&db)?;
    let raw = rusqlite::Connection::open(&db)?;
    let snap = fixture(vec![node("n", "function")], vec![], None);
    let valid = cg_core::ScanAccounting::from_counts(1, 2, 1, 1, 0)?;
    assert!(!valid.complete());
    assert_eq!(valid.considered_by_policy, 5);
    assert!(cg_core::ScanAccounting::from_counts(u64::MAX, 1, 0, 0, 0).is_err());
    assert!(cg_core::ScanAccounting::from_counts(0, 0, 0, 0, 1).is_err());
    let partial = cg_core::ScanAccounting::from_counts_with_parse_failures(1, 2, 0, 0, 0, 3)?;
    assert!(!partial.complete());
    assert_eq!(partial.considered_by_policy, 6);
    assert_eq!(partial.parse_failures, 3);
    assert!(partial.valid_for(1));
    assert!(!partial.valid_for(2));
    assert!(cg_core::ScanAccounting::from_counts_with_parse_failures(1, 0, 0, 0, 0, u64::MAX).is_err());
    let json = serde_json::to_value(&partial)?;
    assert_eq!(json["version"], 2);
    assert_eq!(json["parseFailures"], 3);
    assert!(serde_json::to_value(&valid)?.get("parseFailures").is_none());
    let mut invalid=json;
    invalid["version"]=json!(1);
    let invalid:cg_core::ScanAccounting=serde_json::from_value(invalid)?;
    assert!(!invalid.valid_for(1));

    store.replace(&snap)?;
    let read = Store::open_read_only(&db)?;
    assert_eq!(read.read_view()?.published_scan("r")?, None);
    let has_scan = || -> Result<bool> {
        Ok(raw.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='publication_scan')",
            [],
            |r| r.get(0),
        )?)
    };
    assert!(!has_scan()?);
    let mut next = snap.clone();
    next.revision = "next".into();
    let wrong = cg_core::ScanAccounting::from_counts(2, 0, 0, 0, 0)?;
    assert!(store
        .replace_with_scan_evidence(&next, Some("one"), &[], &json!({"health":{}}), None, &wrong)
        .is_err());
    assert_eq!(store.revision("r")?.as_deref(), Some("one"));
    assert!(!has_scan()?);
    raw.execute_batch("CREATE VIEW publication_scan AS SELECT 'unrelated' AS repo")?;
    assert!(store
        .replace_with_scan_evidence(&next, Some("one"), &[], &json!({"health":{}}), None, &valid)
        .is_err());
    assert_eq!(store.revision("r")?.as_deref(), Some("one"));
    raw.execute_batch("DROP VIEW publication_scan")?;
    store.replace_with_scan_evidence(
        &next,
        Some("one"),
        &[],
        &json!({"health":{}}),
        None,
        &valid,
    )?;
    assert_eq!(read.read_view()?.published_scan("r")?, Some(valid));
    assert_eq!(
        read.query(Some("r"), "status", &json!({}))?["index"]["state"],
        "partial"
    );
    let old = read.read_view()?;
    let pristine: String = raw.query_row(
        "SELECT data FROM publication_scan WHERE repo='r'",
        [],
        |r| r.get(0),
    )?;
    raw.execute(
        "UPDATE publication_scan SET revision='wrong' WHERE repo='r'",
        [],
    )?;
    assert!(old.published_scan("r")?.is_some());
    drop(old);
    assert!(read
        .read_view()?
        .published_scan("r")
        .unwrap_err()
        .to_string()
        .contains("revision mismatch"));
    raw.execute(
        "UPDATE publication_scan SET revision='next',data=? WHERE repo='r'",
        [" ".repeat(4097)],
    )?;
    assert!(read
        .read_view()?
        .published_scan("r")
        .unwrap_err()
        .to_string()
        .contains("budget"));
    raw.execute("UPDATE publication_scan SET data='{}' WHERE repo='r'", [])?;
    assert!(read.read_view()?.published_scan("r").is_err());
    raw.execute(
        "UPDATE publication_scan SET data=? WHERE repo='r'",
        [pristine],
    )?;
    assert!(read.read_view()?.published_scan("r")?.is_some());
    store.replace(&snap)?;
    assert_eq!(read.read_view()?.published_scan("r")?, None);
    assert_eq!(
        raw.query_row::<u64, _, _>("SELECT count(*) FROM publication_scan", [], |r| r.get(0))?,
        0
    );
    Ok(())
}

#[test]
fn initialized_markers_cannot_disguise_published_data_or_empty_publications() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("graph.sqlite3");
    let missing = dir.path().join("absent");
    assert!(Store::open_read_only(&missing)
        .err()
        .unwrap()
        .to_string()
        .contains("not initialized"));
    assert!(!missing.exists());
    let mut store = Store::open(&db)?;
    let mut ro = Store::open_read_only(&db)?;
    assert!(ro.create_repository("r").is_err());
    assert!(store.create_repository("   ").is_err());
    let marker = store.create_repository("r")?;
    let raw = rusqlite::Connection::open(&db)?;
    raw.execute("UPDATE repo SET indexed_at=1 WHERE id='r'", [])?;
    assert!(ro.read_view()?.unindexed("r").is_err());
    raw.execute(
        "UPDATE repo SET indexed_at=0,revision='cg-unindexed:v1:bad' WHERE id='r'",
        [],
    )?;
    assert!(store.revision("r").is_err());
    raw.execute("UPDATE repo SET revision=? WHERE id='r'", [&marker])?;
    raw.execute("INSERT INTO provenance VALUES('r','{}')", [])?;
    assert!(ro
        .read_view()?
        .unindexed("r")
        .unwrap_err()
        .to_string()
        .contains("published facts"));
    raw.execute("DELETE FROM provenance WHERE repo='r'", [])?;
    raw.execute(
        "INSERT INTO qualified_call_publication VALUES('r',?)",
        [&marker],
    )?;
    assert!(store.clear_repository("r", &marker).is_err());
    raw.execute("DELETE FROM qualified_call_publication WHERE repo='r'", [])?;
    raw.execute_batch("CREATE VIEW publication_scan AS SELECT 'r' AS repo")?;
    assert!(ro.read_view()?.unindexed("r").is_err());
    raw.execute_batch("DROP VIEW publication_scan")?;
    assert!(ro.read_view()?.unindexed("r")?);
    let snap = Snapshot {
        repo: "r".into(),
        revision: "empty-scan".into(),
        files: vec![],
    };
    store.replace_with_scan_evidence(
        &snap,
        Some(&marker),
        &[],
        &json!({"health":{}}),
        None,
        &cg_core::ScanAccounting::from_counts(0, 0, 0, 0, 0)?,
    )?;
    assert!(!ro.read_view()?.unindexed("r")?);
    let status = ro.query(Some("r"), "status", &json!({}))?;
    assert_eq!(status["index"]["state"], "complete");
    assert_eq!(status["counts"]["files"], 0);
    assert!(status["indexedAtUnix"].as_i64().unwrap() > 0);
    Ok(())
}
