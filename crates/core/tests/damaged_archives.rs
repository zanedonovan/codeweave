//! Fault injection in fresh disposable SQLite archives. The service must not convert I/O,
//! data-integrity or content-decoding errors into empty/complete results or a partial publish.
use anyhow::Result;
use cg_core::{Edge, GraphFile, Node, Snapshot, Store};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

fn graph(repo: &str, rev: &str) -> Snapshot {
    let make = |path: &str, id: &str| GraphFile {
        path: path.into(),
        language: "rust".into(),
        source: Some(format!("fn {id}() {{}}")),
        nodes: vec![Node {
            id: id.into(),
            kind: "function".into(),
            name: id.into(),
            qualified_name: id.into(),
            file_path: path.into(),
            start_line: 1,
            end_line: 1,
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut a = make("caller.rs", "caller");
    a.edges.push(Edge {
        source: "caller".into(),
        target: "target".into(),
        kind: "calls".into(),
        provenance: "tree-sitter".into(),
        line: Some(1),
        ..Default::default()
    });
    Snapshot {
        repo: repo.into(),
        revision: rev.into(),
        files: vec![a, make("target.rs", "target")],
    }
}
fn prepare(p: &Path) -> Result<(Store, Connection)> {
    let mut s = Store::open(p)?;
    s.replace(&graph("r", "one"))?;
    let raw = Connection::open(p)?;
    Ok((s, raw))
}
fn q(s: &Store, tool: &str, args: Value) -> Result<Value> {
    s.query(Some("r"), tool, &args)
}
#[test]
fn damaged_node_payload_and_source_fail_without_downgrading_to_metadata_or_empty_neighbors(
) -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("archive");
    let (s, raw) = prepare(&p)?;
    // A real restore can contain schema-compatible rows with corrupt types/serialized payloads.
    raw.execute("UPDATE node SET data='[broken' WHERE id='target'", [])?;
    for (tool, args) in [
        ("callees", json!({"symbol":"caller"})),
        ("node", json!({"symbol":"target"})),
        ("node", json!({"file":"target.rs","symbolsOnly":true})),
    ] {
        let e = q(&s, tool, args).unwrap_err();
        assert!(
            e.downcast_ref::<rusqlite::Error>().is_some(),
            "{tool}: {e:#}"
        );
    }
    assert_eq!(
        q(&s, "node", json!({"file":"target.rs"}))?["code"]["available"],
        true
    );
    raw.execute("UPDATE file SET source=x'01FF' WHERE path='target.rs'", [])?;
    assert!(q(&s, "node", json!({"file":"target.rs"})).is_err());
    assert!(q(&s, "text_search", json!({"query":"target"})).is_err());
    assert!(s.snapshot("r").is_err());
    // Untouched scopes still work; the failed text search did not poison the connection.
    assert_eq!(
        q(
            &s,
            "text_search",
            json!({"query":"caller","path":"caller.rs"})
        )?["matches"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    Ok(())
}
#[test]
fn absent_file_table_is_reported_as_archive_damage_not_zero_impact_count_or_empty_context(
) -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("archive");
    let (s, raw) = prepare(&p)?;
    raw.execute_batch("PRAGMA foreign_keys=OFF; DROP TABLE file;")?;
    assert!(s.selected_file_count(Some("r")).is_err());
    for (tool, args) in [
        ("affected", json!({"files":["target.rs"]})),
        ("status", json!({})),
        ("explore", json!({"query":"target"})),
    ] {
        let e = q(&s, tool, args).unwrap_err();
        assert!(e.to_string().contains("file"), "{tool}: {e:#}");
    }
    assert_eq!(s.revision("r")?.as_deref(), Some("one"));
    Ok(())
}
#[test]
fn invalid_revision_never_publishes_over_snapshot_and_invalid_neighbour_path_is_not_skipped(
) -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("archive");
    let (mut s, raw) = prepare(&p)?;
    let v = q(&s, "node", json!({"file":"target.rs"}))?;
    assert_eq!(v["localDependentFiles"], json!(["caller.rs"]));
    raw.execute_batch("PRAGMA foreign_keys=OFF; UPDATE node SET path=x'FF' WHERE id='caller'; UPDATE repo SET revision=x'FF' WHERE id='r';")?;
    assert!(s.revision("r").is_err());
    assert!(s
        .replace_if_revision(&graph("r", "two"), Some("one"))
        .is_err());
    assert_eq!(
        raw.query_row("SELECT hex(revision) FROM repo WHERE id='r'", [], |r| {
            r.get::<_, String>(0)
        })?,
        "FF"
    );
    raw.execute("UPDATE repo SET revision='one' WHERE id='r'", [])?;
    assert!(q(&s, "node", json!({"file":"target.rs"})).is_err());
    raw.execute("UPDATE node SET path='caller.rs' WHERE id='caller'", [])?;
    assert_eq!(
        q(&s, "node", json!({"file":"target.rs"}))?["localDependentFiles"],
        json!(["caller.rs"])
    );
    raw.execute("INSERT INTO repo VALUES(x'FF','other',1)", [])?;
    assert!(s.repos().is_err());
    assert!(s.query(None, "status", &json!({})).is_err());
    assert_eq!(q(&s, "status", json!({}))?["revision"], "one");
    Ok(())
}
#[test]
fn invalid_cross_repo_revision_fails_entire_response_but_not_unrelated_local_reads() -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("cross");
    let mut s = Store::open(&p)?;
    let symbol = "scip-rust cargo lib 1 Target#";
    let mut consumer = graph("app", "a");
    consumer.files[0].references.push(cg_core::Reference {
        from_node_id: "caller".into(),
        reference_kind: "calls".into(),
        scip_symbol: Some(symbol.into()),
        line: 1,
        ..Default::default()
    });
    s.replace(&consumer)?;
    let mut library = graph("lib", "b");
    library.files[1].nodes[0].scip_symbol = Some(symbol.into());
    s.replace(&library)?;
    let args = json!({"symbol":"caller"});
    let pos = s.query(Some("app"), "callees", &args)?;
    assert_eq!(pos["revisions"]["lib"], "b");
    let raw = Connection::open(&p)?;
    raw.execute("UPDATE repo SET revision=x'D3' WHERE id='lib'", [])?;
    assert!(s.query(Some("app"), "callees", &args).is_err());
    assert_eq!(s.query(Some("app"), "status", &json!({}))?["revision"], "a");
    Ok(())
}
#[test]
fn duplicate_path_publication_fails_atomically_including_old_postings() -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("archive");
    let (mut s, _) = prepare(&p)?;
    let mut new = graph("r", "two");
    new.files.push(new.files[1].clone());
    assert!(s.replace_if_revision(&new, Some("one")).is_err());
    assert_eq!(s.snapshot("r")?, Some(graph("r", "one")));
    assert_eq!(
        q(&s, "text_search", json!({"query":"caller"}))?["indexedSourceFiles"],
        2
    );
    Ok(())
}

#[test]
fn partial_legacy_backfill_rolls_back_migration_and_retry_restores_all_retained_sources(
) -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("legacy");
    let db = Connection::open(&p)?;
    db.execute_batch(include_str!("../src/schema.sql"))?;
    db.pragma_update(None, "application_id", 0x43475253)?;
    db.pragma_update(None, "user_version", 2)?;
    db.execute_batch("INSERT INTO repo VALUES('old','v2',1); INSERT INTO file VALUES('old','a','','{}','findeme',0),('old','b','','{}',x'ffff',1);")?;
    drop(db);
    assert!(Store::open(&p).is_err());
    let db = Connection::open(&p)?;
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?,
        2
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name IN ('text_map','text_fts','provenance')",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        0
    );
    db.execute("UPDATE file SET source='findeme too' WHERE path='b'", [])?;
    drop(db);
    let s = Store::open(&p)?;
    let hit = s.query(Some("old"), "text_search", &json!({"query":"findeme"}))?;
    assert_eq!(hit["matches"].as_array().unwrap().len(), 2);
    assert_eq!(hit["revision"], "v2");
    Ok(())
}

#[test]
fn suffix_lookup_rejects_a_malformed_utf8_path_instead_of_hiding_ambiguous_restored_files(
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (store, db) = prepare(&dir.path().join("archive"))?;
    db.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO file VALUES('r',cast(x'FF2F7461726765742E7273' AS TEXT),'rust','{}',NULL,2)")?;
    // The existing target.rs would otherwise look like a single, complete answer.
    assert!(q(&store, "node", json!({"file":"target.rs"})).is_err());
    assert_eq!(
        q(&store, "node", json!({"file":"caller.rs"}))?["file"],
        "caller.rs"
    );
    Ok(())
}
#[test]
fn explicit_filename_private_constants_rank_after_hidden_implementations_even_without_source(
) -> Result<()> {
    let mut store = Store::memory()?;
    let mut g = graph("r", "one");
    g.files.remove(0);
    g.files[0].source = None;
    let private = g.files[0].nodes[0].clone();
    g.files[0].nodes.push(Node {
        id: "a".into(),
        kind: "constant".into(),
        name: "a".into(),
        qualified_name: "a".into(),
        ..private
    });
    store.replace(&g)?;
    let v = q(&store, "explore", json!({"query":"target.rs"}))?;
    assert_eq!(v["nodes"][0]["id"], "target");
    assert_eq!(v["nodes"][1]["id"], "a");
    assert_eq!(v["nodes"][0]["code"]["available"], false);
    Ok(())
}

#[cfg(unix)]
#[path = "support/archive_restore.rs"]
mod archive_restore;

#[test]
fn opaque_optional_annotations_do_not_override_authoritative_identity_or_poison_other_rows(
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = dir.path().join("archive");
    let (writer, db_raw) = prepare(&db)?;
    let reader = Store::open_read_only(&db)?;
    let ids = ["caller".to_string(), "target".to_string()];
    let pinned = reader.read_view()?;
    let original = pinned.nodes_by_ids("r", &ids)?;
    // Not a dedicated decorators column: a string in optional metadata is
    // legal even when its contents would not be a serialized JSON document.
    db_raw.execute(
        "UPDATE node SET data=json_set(data,'$.metadata',?) WHERE id='target'",
        ["{bad fixture annotation"],
    )?;
    let fresh = Store::open_read_only(&db)?;
    assert_eq!(
        fresh.read_view()?.nodes_by_ids("r", &ids)?["target"].name,
        "target"
    );
    assert!(!q(&fresh, "node", json!({"symbol":"target"}))?
        .to_string()
        .contains("bad fixture"));
    db_raw.execute(
        "UPDATE node SET data=json_set(data,'$.startLine',0), start_line=0 WHERE id='target'",
        [],
    )?;
    let mixed = fresh.read_view()?.nodes_by_ids("r", &ids).unwrap_err();
    assert!(mixed.to_string().contains("invalid node line range"));
    assert_eq!(
        pinned.nodes_by_ids("r", &ids)?["target"].start_line,
        original["target"].start_line
    );
    assert_eq!(
        fresh.read_view()?.nodes_by_ids("r", &ids[..1])?["caller"].name,
        "caller"
    );
    db_raw.execute("UPDATE node SET start_line=1 WHERE id='target'", [])?;
    let mismatch = fresh.read_view()?.nodes_by_ids("r", &ids).unwrap_err();
    assert!(mismatch.to_string().contains("invalid indexed node"));
    assert!(!mismatch.to_string().contains("bad fixture"));
    db_raw.execute(
        "UPDATE node SET data=json_set(data,'$.startLine',1) WHERE id='target'",
        [],
    )?;
    assert_eq!(fresh.read_view()?.nodes_by_ids("r", &ids)?.len(), 2);
    // The relational directory can still be counted; a malformed whole
    // GraphFile payload must not silently deserialize to a healthy snapshot.
    db_raw.execute("UPDATE file SET data='[broken' WHERE path='target.rs'", [])?;
    assert!(writer.snapshot("r").is_err());
    assert_eq!(
        fresh.read_view()?.nodes_by_ids("r", &ids[..1])?["caller"].start_line,
        1
    );
    Ok(())
}
