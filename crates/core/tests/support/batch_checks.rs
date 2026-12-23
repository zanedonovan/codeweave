use super::*;
use cg_core::{CheckpointMode, ReadOnlyArchive};
use rusqlite::Connection;
use std::sync::atomic::{AtomicUsize, Ordering};

fn populated(repo: &str, rev: &str, count: usize) -> Snapshot {
    let mut s = fixture(repo, rev);
    s.files[0].nodes = (0..count)
        .map(|i| {
            let mut n = node(&format!("n{i}"), rev, "src/lib.rs", 1);
            n.docstring = Some("PRIVATE_DOC_PAYLOAD".into());
            n.metadata = json!({"opaque":"PRIVATE_METADATA_PAYLOAD"});
            n
        })
        .collect();
    s.files[0].edges.clear();
    s
}
#[test]
fn scoped_exact_id_batches_remain_one_generation_while_another_writer_commits() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("store");
    let mut writer = Store::open(&path).unwrap();
    writer.replace(&populated("r", "one", 1500)).unwrap();
    writer
        .replace(&populated("unrelated", "elsewhere", 2))
        .unwrap();
    let reader = Store::open_read_only(&path).unwrap();
    let view = reader.read_view().unwrap();
    // ReadView pins SQLite at creation, not when each SQL parameter chunk is issued.
    writer.replace(&populated("r", "two", 1500)).unwrap();
    let mut ids: Vec<_> = (0..1500).map(|n| format!("n{n}")).collect();
    ids.extend(["n1".into(), "missing".into()]);
    let rows = view.nodes_by_ids("r", &ids).unwrap();
    assert_eq!(rows.len(), 1500);
    assert!(rows.values().all(|n| n.name == "one"));
    assert!(!rows.contains_key("missing"));
    assert!(!serde_json::to_string(&rows).unwrap().contains("PRIVATE_"));
    assert_eq!(view.nodes_by_ids("unrelated", &ids).unwrap().len(), 2);
    assert!(view.nodes_by_ids("unknown", &[]).is_err());
    assert!(view.nodes_by_ids("r", &[]).unwrap().is_empty());
    drop(view);
    assert!(reader
        .read_view()
        .unwrap()
        .nodes_by_ids("r", &ids)
        .unwrap()
        .values()
        .all(|n| n.name == "two"));
}
#[test]
fn node_batch_rejects_bad_inputs_and_corrupt_rows_without_poisoning_reader() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("store");
    let mut writer = Store::open(&path).unwrap();
    writer.replace(&populated("r", "one", 4)).unwrap();
    let reader = Store::open_read_only(&path).unwrap();
    let ask = |ids: &[String]| reader.read_view().unwrap().nodes_by_ids("r", ids);
    assert!(ask(&["".into()]).is_err());
    assert!(ask(&["x".repeat(4097)]).is_err());
    assert!(ask(&vec!["x".into(); 4097]).is_err());
    assert!(ask(&vec!["x".repeat(4000); 263]).is_err());
    let mut raw = Connection::open(&path).unwrap();
    // Break only the actual archive fields, not a fictional "decorators" column.
    for damage in [
        "not JSON-PRIVATE_MARKER",
        r#"{"id":"other","filePath":"src/lib.rs"}"#,
    ] {
        raw.execute(
            "UPDATE node SET data=? WHERE repo='r' AND id='n3'",
            [damage],
        )
        .unwrap();
        let err = ask(&["n0".into(), "n3".into()]).unwrap_err().to_string();
        assert!(!err.contains("PRIVATE_MARKER"));
        assert!(err.contains("invalid indexed node"));
        assert_eq!(ask(&["n0".into()]).unwrap()["n0"].name, "one");
    }
    writer.replace(&populated("r", "ok", 4)).unwrap();
    raw.execute(
        "UPDATE node SET name='OTHER_PRIVATE_MARKER' WHERE repo='r' AND id='n3'",
        [],
    )
    .unwrap();
    let err = ask(&["n3".into()]).unwrap_err().to_string();
    assert!(err.contains("invalid indexed node") && !err.contains("PRIVATE_MARKER"));
    writer.replace(&populated("r", "clean", 4)).unwrap();
    raw.pragma_update(None, "foreign_keys", false).unwrap();
    raw.execute("UPDATE node SET path='gone',data=json_set(data,'$.filePath','gone') WHERE repo='r' AND id='n3'",[]).unwrap();
    assert!(ask(&["n3".into()])
        .unwrap_err()
        .to_string()
        .contains("file ownership"));
    raw.execute(
        "UPDATE node SET path='src/lib.rs' WHERE repo='r' AND id='n3'",
        [],
    )
    .unwrap();
    writer.replace(&populated("r", "clean2", 4)).unwrap();
    raw.execute(
        "UPDATE node SET data=json_set(data,'$.metadata.bulk',?1) WHERE repo='r' AND id='n3'",
        ["opaque".repeat(200_000)],
    )
    .unwrap();
    assert!(ask(&["n3".into()])
        .unwrap_err()
        .to_string()
        .contains("invalid indexed node"));
    let before = writer.revision("r").unwrap();
    let mut broken = populated("r", "attempt", 3);
    broken.files[0].edges.push(edge("n0", "absent"));
    assert!(writer.replace(&broken).is_err());
    assert_eq!(writer.revision("r").unwrap(), before);
    writer.replace(&populated("r", "repair", 4)).unwrap();
    // Large result from individually valid indexed rows: no partial map even
    // when the first row fits. Readers still work after an explicit rollback.
    let tx = raw.transaction().unwrap();
    tx.execute(
        "UPDATE node SET name=?1,data=json_set(data,'$.name',?1) WHERE repo='r'",
        ["X".repeat(600000)],
    )
    .unwrap();
    tx.commit().unwrap();
    assert!(ask(&["n0".into(), "n1".into(), "n2".into(), "n3".into()])
        .unwrap_err()
        .to_string()
        .contains("output exceeds"));
    writer.replace(&populated("r", "done", 4)).unwrap();
    assert_eq!(ask(&["n3".into()]).unwrap()["n3"].name, "done");
}
#[cfg(unix)]
#[test]
fn contention_cancellation_and_damaged_replacement_never_rebind_the_reader() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("store");
    let mut w = Store::open(&p).unwrap();
    w.replace(&populated("r", "before", 1500)).unwrap();
    let mut reader = ReadOnlyArchive::open(&p).unwrap();
    let checks = AtomicUsize::new(0);
    let cancel = reader
        .store()
        .query_cancellable(Some("r"), "status", &json!({}), move || {
            checks.fetch_add(1, Ordering::Relaxed) > 0
        });
    assert!(cancel.is_err());
    assert!(cancel
        .unwrap_err()
        .chain()
        .any(|e| e.to_string().contains("interrupt")));
    assert_eq!(
        reader
            .store()
            .read_view()
            .unwrap()
            .nodes_by_ids("r", &["n5".into()])
            .unwrap()["n5"]
            .name,
        "before"
    );
    let conn = Connection::open(&p).unwrap();
    conn.execute_batch("BEGIN IMMEDIATE").unwrap();
    let pending = w.checkpoint_wal(CheckpointMode::Truncate).unwrap();
    assert_ne!(pending.busy, 0);
    conn.execute_batch("ROLLBACK").unwrap();
    drop(conn);
    assert_eq!(w.checkpoint_wal(CheckpointMode::Truncate).unwrap().busy, 0);
    // Close writer before replacing name. Only a genuinely valid replacement
    // may become the explicit SDK reader. Failed reopen preserves old handle.
    drop(w);
    std::fs::rename(&p, d.path().join("original")).unwrap();
    std::fs::write(&p, b"not a sqlite archive").unwrap();
    assert!(reader.reopen_if_replaced().is_err());
    assert_eq!(
        reader.store().revision("r").unwrap().as_deref(),
        Some("before")
    );
    assert_eq!(std::fs::read(&p).unwrap(), b"not a sqlite archive");
}

#[test]
#[cfg(unix)]
fn damaged_parent_and_relocated_archive_do_not_implicitly_authorize_a_new_path() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    let live = d.path().join("live");
    std::fs::create_dir(&live).unwrap();
    let p = live.join("graph");
    assert!(ReadOnlyArchive::open(&p).is_err());
    assert!(!p.exists());
    std::fs::write(&p, b"ordinary file").unwrap();
    assert!(Store::open(p.join("child")).is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"ordinary file");
    std::fs::remove_file(&p).unwrap();
    let mut store = Store::open(&p).unwrap();
    store.replace(&populated("r", "one", 4)).unwrap();
    let old = ReadOnlyArchive::open(&p).unwrap();
    let other = d.path().join("relocated");
    std::fs::rename(&live, &other).unwrap();
    symlink(&other, &live).unwrap();
    let err = old.verify_current().unwrap_err().to_string();
    assert!(err.contains("archive directory is now a symlink"));
    assert_eq!(old.store().revision("r").unwrap().as_deref(), Some("one"));
    std::fs::remove_file(&live).unwrap();
    std::fs::rename(&other, &live).unwrap();
    old.verify_current().unwrap();
    drop(old);
    drop(store);
}

#[test]
fn aggregate_decode_limit_applies_across_parameter_chunks_before_large_hidden_metadata_is_parsed() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("archive");
    let mut store = Store::open(&p).unwrap();
    store.replace(&populated("r", "one", 320)).unwrap();
    let raw = Connection::open(&p).unwrap();
    raw.execute(
        "UPDATE node SET data=json_set(data,'$.metadata.private',?1) WHERE repo='r'",
        ["Z".repeat(56 * 1024)],
    )
    .unwrap();
    let reader = Store::open_read_only(&p).unwrap();
    let v = reader.read_view().unwrap();
    let ids: Vec<_> = (0..320).map(|i| format!("n{i}")).collect();
    assert!(v
        .nodes_by_ids("r", &ids)
        .unwrap_err()
        .to_string()
        .contains("decode exceeds budget"));
    let small = v.nodes_by_ids("r", &ids[..1]).unwrap();
    assert_eq!(small["n0"].name, "one");
    assert!(!serde_json::to_string(&small).unwrap().contains("ZZZ"));
}

#[cfg(unix)]
#[test]
fn a_new_untrusted_journal_invalidates_reader_authorization_until_its_name_is_restored() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("archive");
    let mut writer = Store::open(&p).unwrap();
    writer.replace(&populated("r", "authorized", 4)).unwrap();
    let old = writer.pinned_reader().unwrap();
    let pinned = old.store().read_view().unwrap();
    let private = d.path().join("private");
    let journal = d.path().join("archive-journal");
    std::fs::write(&private, b"untouched marker").unwrap();
    std::fs::hard_link(&private, &journal).unwrap();
    assert!(writer.verify_writer_identity().is_err());
    assert!(writer.pinned_reader().is_err());
    assert!(old.verify_current().is_err());
    assert_eq!(
        pinned.nodes_by_ids("r", &["n2".into()]).unwrap()["n2"].name,
        "authorized"
    );
    assert_eq!(std::fs::read(&private).unwrap(), b"untouched marker");
    std::fs::remove_file(journal).unwrap();
    old.verify_current().unwrap();
    assert!(old.same_archive(&writer.pinned_reader().unwrap()));
}
