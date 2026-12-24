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
