use super::*;
use crate::{ReadOnlyArchive, Store};
use std::fs::{File, OpenOptions};
const V: &str = "selected-test-current";
const B: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
fn fact(name: &str, hash: &str) -> GraphFile {
    GraphFile {
        path: name.into(),
        language: "yaml".into(),
        content_hash: hash.into(),
        ..Default::default()
    }
}
fn files() -> Vec<GraphFile> {
    vec![fact("app.yaml", B)]
}
fn paths() -> Vec<String> {
    vec!["app.yaml".into()]
}

#[test]
fn explicit_created_selected_and_warm_cas_preserve_pinned_reader_and_scope() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let parent = File::open(t.path()).unwrap();
    let main = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&p)
        .unwrap();
    let create = SelectedWriter::created(&p, &parent, &main, "r", B, V, &paths()).unwrap();
    let first = create.publish(files(), || Ok(())).unwrap();
    assert!(first.published);
    assert!(first.revision.starts_with("cg1-selected:v1:"));
    let old = ReadOnlyArchive::open(&p).unwrap();
    let admission = old.selected_admission("r", B, V, &paths()).unwrap();
    let reader = ReadOnlyArchive::open(&p).unwrap();
    let pinned = reader.store().read_view().unwrap();
    let writer = SelectedWriter::existing(&old, &admission).unwrap();
    let noop = writer.publish(files(), || Ok(())).unwrap();
    assert!(!noop.published);
    assert_eq!(noop.revision, first.revision);
    let old = ReadOnlyArchive::open(&p).unwrap();
    let a = old.selected_admission("r", B, V, &paths()).unwrap();
    let newfiles = vec![fact(
        "app.yaml",
        "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    )];
    let writer = SelectedWriter::existing(&old, &a).unwrap();
    let next = writer.publish(newfiles, || Ok(())).unwrap();
    assert!(next.published);
    assert_ne!(next.revision, first.revision);
    assert_eq!(pinned.snapshot_revision("r").unwrap(), first.revision);
    let fresh = ReadOnlyArchive::open(&p).unwrap();
    assert_eq!(fresh.store().revision("r").unwrap(), Some(next.revision));
    assert!(fresh
        .selected_admission("r", B, V, &["other.yaml".into()])
        .is_err());
}

#[test]
fn stale_sidecar_and_replaced_created_inode_refuse_before_sqlite_init() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let parent = File::open(t.path()).unwrap();
    let main = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&p)
        .unwrap();
    let side = t.path().canonicalize().unwrap().join("graph.sqlite-wal");
    std::fs::write(&side, b"stale").unwrap();
    assert!(SelectedWriter::created(&p, &parent, &main, "r", B, V, &paths()).is_err());
    assert_eq!(std::fs::read(&side).unwrap(), b"stale");
    assert_eq!(main.metadata().unwrap().len(), 0);
    std::fs::remove_file(side).unwrap();
    let moved = t.path().canonicalize().unwrap().join("old.sqlite");
    std::fs::rename(&p, &moved).unwrap();
    std::fs::write(&p, b"not an authorized database").unwrap();
    assert!(SelectedWriter::created(&p, &parent, &main, "r", B, V, &paths()).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"not an authorized database");
    assert_eq!(std::fs::metadata(&moved).unwrap().len(), 0);
}

#[test]
fn malformed_marker_peer_and_transaction_fence_refuse_without_writes() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let mut s = Store::open(&p).unwrap();
    let empty = s.create_repository("target").unwrap();
    let peer = s.create_repository("peer").unwrap();
    s.db.execute_batch(crate::context_rank::PROJECT_RANK_HINT_SQL)
        .unwrap();
    s.db.execute(
        "INSERT INTO project_rank_hint VALUES('target',?,NULL,NULL)",
        [&empty],
    )
    .unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    assert!(r.selected_admission("target", B, V, &paths()).is_err());
    drop(r);
    let s = Store::open_existing_writer(&p).unwrap();
    s.db.execute("DELETE FROM project_rank_hint WHERE repo='target'", [])
        .unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    let a = r.selected_admission("target", B, V, &paths()).unwrap();
    let writer = SelectedWriter::existing(&r, &a).unwrap();
    assert!(writer
        .publish(files(), || anyhow::bail!("actual final fence refusal"))
        .is_err());
    let fresh = ReadOnlyArchive::open(&p).unwrap();
    assert_eq!(fresh.store().revision("target").unwrap(), Some(empty));
    assert_eq!(fresh.store().revision("peer").unwrap(), Some(peer));
    assert!(fresh
        .store()
        .snapshot("target")
        .unwrap()
        .unwrap()
        .files
        .is_empty());
}

#[test]
fn actual_same_target_revision_external_commit_invalidates_reader_admission() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let mut s = Store::open(&p).unwrap();
    let target = s.create_repository("target").unwrap();
    drop(s);
    let reader = ReadOnlyArchive::open(&p).unwrap();
    let admission = reader.selected_admission("target", B, V, &paths()).unwrap();
    let unrelated = ReadOnlyArchive::open(&p).unwrap();
    assert!(unrelated.file.same(&admission.file));
    assert_eq!(
        data_version(&unrelated.store().db).unwrap(),
        admission.observed_version
    );
    assert!(SelectedWriter::existing(&unrelated, &admission).is_err());
    drop(unrelated);
    let mut other = Store::open_existing_writer(&p).unwrap();
    let peer = other.create_repository("peer").unwrap();
    drop(other);
    assert!(SelectedWriter::existing(&reader, &admission).is_err());
    let fresh = ReadOnlyArchive::open(&p).unwrap();
    assert!(fresh.file.same(&admission.file));
    assert_eq!(
        data_version(&fresh.store().db).unwrap(),
        admission.observed_version
    );
    assert!(SelectedWriter::existing(&fresh, &admission).is_err());
    assert_eq!(fresh.store().revision("target").unwrap(), Some(target));
    assert_eq!(fresh.store().revision("peer").unwrap(), Some(peer));
}

#[test]
fn counterfeit_schema_and_prior_raw_disagreement_refuse_without_repair() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let mut s = Store::open(&p).unwrap();
    let marker = s.create_repository("r").unwrap();
    s.db.execute_batch("CREATE VIEW untrusted_extra AS SELECT id FROM repo")
        .unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    assert!(r.selected_admission("r", B, V, &paths()).is_err());
    drop(r);
    let s = Store::open_existing_writer(&p).unwrap();
    s.db.execute_batch("DROP VIEW untrusted_extra").unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    let a = r.selected_admission("r", B, V, &paths()).unwrap();
    let writer = SelectedWriter::existing(&r, &a).unwrap();
    let first = writer.publish(files(), || Ok(())).unwrap();
    assert_ne!(marker, first.revision);
    drop(r);
    let s = Store::open_existing_writer(&p).unwrap();
    s.db.execute(
        "UPDATE raw_cache SET data=json_set(data,'$.contentHash','bad') WHERE repo='r'",
        [],
    )
    .unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    assert!(r.selected_admission("r", B, V, &paths()).is_err());
    assert_eq!(r.store().revision("r").unwrap(), Some(first.revision));
}

#[test]
fn selected_status_refuses_counterfeit_full_scan_and_fts_payload() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let mut s = Store::open(&p).unwrap();
    s.create_repository("r").unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    let a = r.selected_admission("r", B, V, &paths()).unwrap();
    let mut f = fact("app.yaml", B);
    f.nodes.push(crate::Node {
        id: "local-key".into(),
        kind: "constant".into(),
        name: "x".into(),
        qualified_name: "x".into(),
        file_path: "app.yaml".into(),
        language: "yaml".into(),
        start_line: 1,
        end_line: 1,
        start_column: 0,
        end_column: 1,
        signature: Some("x".into()),
        metadata: json!({"configKeyOrigin":"structural-v1"}),
        ..Default::default()
    });
    let w = SelectedWriter::existing(&r, &a).unwrap();
    let result = w.publish(vec![f], || Ok(())).unwrap();
    drop(r);
    let s = Store::open_existing_writer(&p).unwrap();
    let snap = s.snapshot("r").unwrap().unwrap();
    assert_eq!(
        s.query(Some("r"), "status", &json!({})).unwrap()["index"]["state"],
        "publishedUnqualified"
    );
    crate::repository::record_scan(
        &s.db,
        &snap,
        &crate::ScanAccounting::from_counts(1, 0, 0, 0, 0).unwrap(),
    )
    .unwrap();
    assert!(s.query(Some("r"), "status", &json!({})).is_err());
    s.db.execute("DELETE FROM publication_scan WHERE repo='r'", [])
        .unwrap();
    assert_eq!(
        s.query(Some("r"), "status", &json!({})).unwrap()["index"]["scope"]["kind"],
        "fileLocalSelected"
    );
    s.db.execute(
        "UPDATE names SET name=? WHERE rowid=(SELECT sid FROM node WHERE repo='r')",
        ["Z".repeat(1_048_577)],
    )
    .unwrap();
    drop(s);
    let r = ReadOnlyArchive::open(&p).unwrap();
    assert!(r.selected_admission("r", B, V, &paths()).is_err());
    assert_eq!(r.store().revision("r").unwrap(), Some(result.revision));
}

// Match the existing actual CLI/extractor-certified three-file fixture.
// Here the source-derived facts are supplied to the core writer explicitly;
// this is archive admission coverage, not another extraction assertion.
fn projection_fixture() -> (Vec<GraphFile>, Vec<String>) {
    let mut files = [
        ("app.yaml", "yaml", "name: test\n"),
        ("application.properties", "properties", "server.port=8080\n"),
        ("view.twig", "twig", "{{ title }}\n"),
    ]
    .into_iter()
    .map(|(path, language, source)| GraphFile {
        path: path.into(),
        language: language.into(),
        content_hash: format!("{:x}", Sha256::digest(source.as_bytes())),
        ..Default::default()
    })
    .collect::<Vec<_>>();
    files[1].nodes.push(crate::Node {
        id: "selected.properties.server.port".into(),
        kind: "constant".into(),
        name: "port".into(),
        qualified_name: "server.port".into(),
        file_path: "application.properties".into(),
        language: "properties".into(),
        start_line: 1,
        end_line: 1,
        end_column: "server.port=8080".len() as u32,
        signature: Some("server.port".into()),
        metadata: json!({"configKeyOrigin":"structural-v1"}),
        ..Default::default()
    });
    let paths = files.iter().map(|f| f.path.clone()).collect();
    (files, paths)
}

// Preserve actual logical rows, not unstable WAL/main byte layout. These
// tables are tiny, owned synthetic facts, including the independent peer.
fn projection_rows(db: &Connection) -> Vec<Vec<String>> {
    [
        "SELECT json_array(id,revision,indexed_at) FROM repo ORDER BY id",
        "SELECT json_array(repo,path,language,data,source,ord) FROM file ORDER BY repo,path",
        "SELECT json_array(repo,key,data) FROM raw_cache ORDER BY repo,key",
        "SELECT json_array(sid,repo,id,path,name,qname,kind,language,start_line,end_line,scip,data) FROM node ORDER BY sid",
        "SELECT json_array(rowid,name,qname,path,segments) FROM names ORDER BY rowid",
        "SELECT json_array(repo,data) FROM provenance ORDER BY repo",
        "SELECT json_array(repo,data) FROM derivation_evidence ORDER BY repo",
        "SELECT json_array(repo,revision) FROM qualified_call_publication ORDER BY repo",
    ]
    .iter()
    .map(|sql| {
        let mut stmt = db.prepare(sql).unwrap();
        stmt.query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    })
    .collect()
}

fn refuses_projection_fault(label: &str, sql: &str, expected: &str, check_status: bool) {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().canonicalize().unwrap().join("graph.sqlite");
    let (facts, paths) = projection_fixture();
    let mut store = Store::open(&p).unwrap();
    store.create_repository("r").unwrap();
    let peer = store.create_repository("peer").unwrap();
    drop(store);
    let r = ReadOnlyArchive::open(&p).unwrap();
    let a = r.selected_admission("r", B, V, &paths).unwrap();
    let published = SelectedWriter::existing(&r, &a)
        .unwrap()
        .publish(facts, || Ok(()))
        .unwrap();
    assert!(published.published);
    assert_eq!(published.files, 3);
    assert_eq!(published.nodes, 1);
    drop(r);
    let r = ReadOnlyArchive::open(&p).unwrap();
    assert!(r.selected_admission("r", B, V, &paths).is_ok());
    let status = r.store().query(Some("r"), "status", &json!({})).unwrap();
    assert_eq!(status["index"]["scope"]["kind"], "fileLocalSelected");
    assert_eq!(status["index"]["scope"]["files"], 3);
    let pristine = projection_rows(&r.store().db);
    drop(r);

    // Every fault commits independently against the real, positive archive.
    let store = Store::open_existing_writer(&p).unwrap();
    assert_eq!(store.db.execute(sql, []).unwrap(), 1, "{label}");
    let altered = projection_rows(&store.db);
    assert_ne!(altered, pristine, "{label}");
    drop(store);

    let r = ReadOnlyArchive::open(&p).unwrap();
    let admission = r.selected_admission("r", B, V, &paths);
    let Err(error) = admission else {
        panic!("selected projection admission accepted: {label}");
    };
    assert!(error.to_string().contains(expected), "{label}: {error}");
    if check_status {
        let error = r
            .store()
            .query(Some("r"), "status", &json!({}))
            .unwrap_err();
        assert!(error.to_string().contains(expected), "{label}: {error}");
    }
    // Status's narrower file/proof presentation check is not a second
    // raw-cache/node-projection admission. Only writer admission is required
    // to reject those faults.
    assert_eq!(
        r.store().revision("r").unwrap(),
        Some(published.revision.clone()),
        "{label}"
    );
    assert_eq!(r.store().revision("peer").unwrap(), Some(peer), "{label}");
    assert_eq!(projection_rows(&r.store().db), altered, "{label}");
    drop(r);
    let reopened = ReadOnlyArchive::open(&p).unwrap();
    assert_eq!(projection_rows(&reopened.store().db), altered, "{label}");
}

#[test]
fn selected_file_projection_mismatch_refuses_admission_and_status_without_repair() {
    const EXPECT: &str = "selected file row disagrees with canonical facts";
    for (label, sql) in [
        (
            "path",
            "UPDATE file SET path='renamed.yaml' WHERE repo='r' AND path='app.yaml'",
        ),
        (
            "language",
            "UPDATE file SET language='properties' WHERE repo='r' AND path='app.yaml'",
        ),
        (
            // Last row remains last, so ordering alone cannot detect the gap.
            "ordinal",
            "UPDATE file SET ord=ord+10 WHERE repo='r' AND path='view.twig'",
        ),
        (
            "retained source",
            "UPDATE file SET source='owned-test-canary' WHERE repo='r' AND path='app.yaml'",
        ),
    ] {
        refuses_projection_fault(label, sql, EXPECT, true);
    }
}

#[test]
fn selected_raw_and_node_projection_mismatch_refuses_admission_without_repair() {
    for (label, sql, expected) in [
        (
            "missing raw key",
            "DELETE FROM raw_cache WHERE repo='r' AND key=(SELECT min(key) FROM raw_cache WHERE repo='r')",
            "missing selected raw facts",
        ),
        (
            "extra raw key",
            "INSERT INTO raw_cache(repo,key,data) SELECT repo,'unexpected-owned-test-key',data FROM raw_cache WHERE repo='r' ORDER BY key LIMIT 1",
            "unexpected selected raw fact row",
        ),
        (
            "node path with existing parent",
            "UPDATE node SET path='app.yaml' WHERE repo='r'",
            "selected node row disagrees with facts",
        ),
        (
            "node qualified name",
            "UPDATE node SET qname='other.port' WHERE repo='r'",
            "selected node row disagrees with facts",
        ),
        (
            "node line",
            "UPDATE node SET start_line=2 WHERE repo='r'",
            "selected node row disagrees with facts",
        ),
        (
            "node compiler symbol",
            "UPDATE node SET scip='owned-test-scip' WHERE repo='r'",
            "selected node row disagrees with facts",
        ),
        (
            "missing node",
            "DELETE FROM node WHERE repo='r'",
            "missing selected node facts",
        ),
    ] {
        refuses_projection_fault(label, sql, expected, false);
    }
}
