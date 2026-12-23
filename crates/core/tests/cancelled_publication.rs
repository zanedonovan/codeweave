//! A cancelled, pinned SQLite request must not affect a publisher or another concurrent reader.
use anyhow::Result;
use cg_core::{GraphFile, Snapshot, Store};
use rusqlite::{Error as SqlError, ErrorCode};
use serde_json::json;
use std::{cell::Cell, sync::mpsc::channel, thread, time::Duration};
use tempfile::tempdir;
fn edition(repo: &str, rev: &str, count: usize) -> Snapshot {
    Snapshot {
        repo: repo.into(),
        revision: rev.into(),
        files: (0..count)
            .map(|i| GraphFile {
                path: format!("src/{i:04}.rs"),
                language: "rust".into(),
                content_hash: format!("{rev}:{i}"),
                source: (i == 0).then(|| format!("edition {rev}")),
                ..Default::default()
            })
            .collect(),
    }
}
#[test]
fn cancel_a_wal_reader_during_publish_and_reuse_its_connection_for_the_new_edition() -> Result<()> {
    let dir = tempdir()?;
    let db = dir.path().join("archive");
    let mut publisher = Store::open(&db)?;
    publisher.replace(&edition("app", "old", 1024))?;
    publisher.replace(&edition("peer", "separate", 1))?;
    let independent = Store::open_read_only(&db)?;
    let pinned = independent.read_view()?;
    let inspect = |v: &cg_core::ReadView<'_>, rev: &str| -> Result<()> {
        let r = v.query(Some("app"), "node", &json!({"file":"src/0000.rs"}))?;
        assert_eq!(r["revision"], rev);
        assert_eq!(r["code"]["text"], format!("1\tedition {rev}\n"));
        Ok(())
    };
    inspect(&pinned, "old")?;
    let (active, vm_reached) = channel();
    let (published, resume) = channel();
    let timeout = Duration::from_secs(20);
    let worker = thread::spawn(move || -> Result<()> {
        let s = Store::open_read_only(db)?;
        let polls = Cell::new(0);
        let err = s
            .query_cancellable(Some("app"), "files", &json!({"limit":1024}), move || {
                let n = polls.get();
                polls.set(n + 1);
                if n == 0 {
                    return false;
                } // Before starting the read transaction.
                if n == 1 {
                    // Now inside the VM for the file query, after read_view pinned an end mark.
                    // A disconnected or slow publisher cancels cooperatively, never hangs the suite.
                    let _ = active.send(());
                    let _ = resume.recv_timeout(timeout);
                }
                true
            })
            .expect_err("the active read must report cancellation rather than a partial file list");
        let failure = err
            .downcast_ref::<SqlError>()
            .and_then(SqlError::sqlite_error_code);
        assert_eq!(failure, Some(ErrorCode::OperationInterrupted), "{err:#}");
        // This read is long enough to poll any stale progress handler again.
        let listing = s.query(Some("app"), "files", &json!({"limit":1024,"format":"flat"}))?;
        assert_eq!(listing["revision"], "new");
        assert_eq!(listing["truncated"], false);
        assert_eq!(listing["files"].as_array().unwrap().len(), 768);
        let v = s.read_view()?;
        inspect(&v, "new")?;
        assert_eq!(
            v.query(Some("peer"), "status", &json!({}))?["revision"],
            "separate"
        );
        Ok(())
    });
    vm_reached.recv_timeout(timeout)?;
    publisher.replace_if_revision(&edition("app", "new", 768), Some("old"))?;
    inspect(&pinned, "old")?;
    published.send(())?;
    worker.join().expect("reader panicked")?;
    drop(pinned);
    inspect(&independent.read_view()?, "new")?;
    Ok(())
}

#[test]
fn wal_maintenance_preserves_pinned_old_and_new_editions_without_lock_waits() -> Result<()> {
    use cg_core::CheckpointMode;
    let work = tempdir()?;
    let p = work.path().join("graph");
    let mut writer = Store::open(&p)?;
    writer.set_wal_autocheckpoint(0)?;
    writer.replace(&edition("scope", "A", 512))?;
    writer.checkpoint_wal(CheckpointMode::Truncate)?;
    let mut reader = Store::open_read_only(&p)?;
    assert!(reader.set_wal_autocheckpoint(0).is_err());
    assert!(reader.checkpoint_wal(CheckpointMode::Truncate).is_err());
    assert!(reader.heal_oversized_wal(0).is_err());
    let saved = reader.read_view()?;
    writer.replace_if_revision(&edition("scope", "B", 640), Some("A"))?;
    let size = writer.wal_size_bytes()?;
    assert!(size > 64_000);
    let elapsed = std::time::Instant::now();
    let recovery = writer.heal_oversized_wal(1)?;
    assert!(!recovery.healed && recovery.after_bytes == size);
    let busy = writer.checkpoint_wal(CheckpointMode::Truncate)?;
    assert_ne!(busy.busy, 0);
    assert!(
        elapsed.elapsed() < Duration::from_secs(2),
        "a checkpoint must not exhaust the normal five-second SQLite busy timeout"
    );
    assert_eq!(writer.connection_info()?["busyTimeoutMs"], 5000);
    let lookup =
        |v: &cg_core::ReadView<'_>| v.query(Some("scope"), "node", &json!({"file":"src/0000.rs"}));
    assert_eq!(lookup(&saved)?["code"]["text"], "1\tedition A\n");
    assert_eq!(
        lookup(&writer.read_view()?)?["code"]["text"],
        "1\tedition B\n"
    );
    drop(saved);
    assert!(writer.heal_oversized_wal(1)?.healed);
    assert_eq!(writer.wal_size_bytes()?, 0);
    assert_eq!(lookup(&reader.read_view()?)?["revision"], "B");
    Ok(())
}

#[cfg(unix)]
#[test]
fn wal_maintenance_refuses_aliases_and_does_not_checkpoint_an_archive_at_a_reused_name(
) -> Result<()> {
    use std::{fs, os::unix::fs::symlink};
    let temp = tempdir()?;
    let here = temp.path().join("root");
    fs::create_dir(&here)?;
    let path = here.join("graph");
    let mut writer = Store::open(&path)?;
    writer.replace(&edition("account", "original", 1))?;
    let moved = temp.path().join("moved");
    fs::rename(&here, &moved)?;
    fs::create_dir(&here)?;
    let mut replacement = Store::open(&path)?;
    replacement.set_wal_autocheckpoint(0)?;
    replacement.replace(&edition("other", "independent", 10))?;
    let before = replacement.wal_size_bytes()?;
    assert!(before > 0);
    assert!(writer
        .heal_oversized_wal(0)
        .unwrap_err()
        .to_string()
        .contains("replaced"));
    assert_eq!(replacement.wal_size_bytes()?, before);
    assert_eq!(
        replacement.revision("other")?.as_deref(),
        Some("independent")
    );
    drop(writer); // Closing the old, displaced handle cannot reclaim the new archive's WAL.
    assert_eq!(replacement.wal_size_bytes()?, before);
    drop(replacement);
    assert_eq!(
        Store::open_read_only(moved.join("graph"))?
            .revision("account")?
            .as_deref(),
        Some("original")
    );
    assert_eq!(
        Store::open_read_only(&path)?.revision("other")?.as_deref(),
        Some("independent")
    );
    let target = temp.path().join("sentinel");
    fs::write(&target, b"must stay unchanged")?;
    let alias = temp.path().join("alias");
    symlink(&path, &alias)?;
    assert!(Store::open(&alias).is_err());
    fs::hard_link(&path, temp.path().join("hard"))?;
    assert!(Store::open(&path).is_err());
    let fake = temp.path().join("new-archive");
    for ext in ["-wal", "-shm", "-journal"] {
        let s = temp.path().join(format!("new-archive{ext}"));
        symlink(&target, &s)?;
        assert!(Store::open(&fake).is_err());
        fs::remove_file(&s)?;
        fs::hard_link(&target, &s)?;
        assert!(Store::open(&fake).is_err());
        fs::remove_file(s)?;
        assert!(!fake.exists());
        assert_eq!(fs::read(&target)?, b"must stay unchanged");
    }
    Ok(())
}

#[test]
fn retry_classification_requires_actual_sqlite_contention_not_a_similar_message() -> Result<()> {
    use anyhow::Context;
    let root = tempdir()?;
    let path = root.path().join("archive");
    let owner = rusqlite::Connection::open(&path)?;
    owner.execute_batch("CREATE TABLE state(n); BEGIN IMMEDIATE; INSERT INTO state VALUES(3)")?;
    let other = rusqlite::Connection::open(&path)?;
    other.busy_timeout(Duration::ZERO)?;
    let blocked = other
        .execute_batch("BEGIN IMMEDIATE")
        .context("write blocked")
        .unwrap_err();
    assert!(cg_core::is_storage_contention(&blocked));
    let absent = other
        .execute_batch("SELECT * FROM unknown_table")
        .context("database is locked")
        .unwrap_err();
    assert!(!cg_core::is_storage_contention(&absent));
    assert!(!cg_core::is_storage_contention(&anyhow::anyhow!(
        "database is busy"
    )));
    owner.execute_batch("COMMIT")?;
    other.execute_batch("BEGIN IMMEDIATE; INSERT INTO state VALUES(4); COMMIT")?;
    assert_eq!(
        owner.query_row("SELECT SUM(n) FROM state", [], |row| row.get::<_, i64>(0))?,
        7
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn deferred_writer_restores_settings_and_never_weakens_pinned_snapshots() -> Result<()> {
    use cg_core::{wal_soft_mib, CheckpointMode};
    let d = tempdir()?;
    let path = d.path().join("archive");
    let mut w = Store::open(&path)?;
    w.set_wal_autocheckpoint(47)?;
    w.replace(&edition("app", "old", 64))?;
    w.replace(&edition("peer", "separate", 1))?;
    w.checkpoint_wal(CheckpointMode::Truncate)?;
    let mut r = Store::open_read_only(&path)?;
    assert!(r.with_wal_deferred::<()>(|_| unreachable!()).is_err());
    let view = r.read_view()?;
    w.with_wal_deferred(|writer| {
        assert_eq!(writer.wal_autocheckpoint()?, 0);
        assert!(writer.with_wal_deferred::<()>(|_| unreachable!()).is_err());
        writer.replace_if_revision(&edition("app", "new", 512), Some("old"))
    })?;
    assert_eq!(w.wal_autocheckpoint()?, 47);
    assert_eq!(view.snapshot_revision("app")?, "old");
    assert_eq!(w.revision("app")?.as_deref(), Some("new"));
    let busy = w.maintain_wal(0)?;
    assert!(!busy.healed && busy.after_bytes > 0);
    assert_eq!(view.snapshot_revision("peer")?, "separate");
    assert!(w
        .with_wal_deferred(|s| s.replace_if_revision(&edition("app", "bad", 4), Some("wrong")))
        .is_err());
    assert_eq!(w.wal_autocheckpoint()?, 47);
    assert_eq!(w.revision("app")?.as_deref(), Some("new"));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: Result<()> = w.with_wal_deferred(|_| panic!("owned fixture unwind"));
    }))
    .is_err());
    assert_eq!(w.wal_autocheckpoint()?, 47);
    assert_eq!(w.with_wal_deferred(|_| Ok(42))?, 42);
    drop(view);
    assert_eq!(r.read_view()?.snapshot_revision("app")?, "new");
    let shrink = w.maintain_wal(0)?;
    assert!(shrink.healed);
    assert_eq!(shrink.after_bytes, 0);
    let no_growth = w.maintain_wal(0)?;
    assert!(!no_growth.healed);
    assert_eq!(no_growth.before_bytes, 0);
    assert_eq!(wal_soft_mib(None, 5_000 * 1024 * 1024), 1250);
    assert_eq!(wal_soft_mib(Some("64.9"), u64::MAX), 64);
    assert_eq!(wal_soft_mib(Some("NaN"), 0), 256);
    assert_eq!(wal_soft_mib(None, u64::MAX), 2048);
    Ok(())
}

#[test]
#[cfg(unix)]
fn exact_index_repair_rejects_bad_catalog_before_ddl_and_preserves_rows() -> Result<()> {
    let d = tempdir()?;
    let path = d.path().join("archive");
    assert!(Store::open_for_index_repair(&path).is_err());
    assert!(!path.exists());
    let mut w = Store::open(&path)?;
    w.replace(&edition("app", "before", 8))?;
    w.replace(&edition("peer", "unchanged", 3))?;
    let r = Store::open_read_only(&path)?;
    let pin = r.read_view()?;
    let sql = rusqlite::Connection::open(&path)?;
    sql.execute_batch(
        "DROP INDEX node_name; DROP INDEX edge_in; CREATE INDEX edge_in ON edge(repo,src,kind);",
    )?;
    drop(w);
    let mut repair = Store::open_for_index_repair(&path)?;
    assert!(repair.repair_builtin_indexes().is_err());
    let indexes = || -> Result<Vec<String>> {
        let mut stmt =
            sql.prepare("SELECT name FROM sqlite_schema WHERE type='index' ORDER BY name")?;
        let rows = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    };
    assert!(!indexes()?.iter().any(|n| n == "node_name"));
    sql.execute_batch("DROP INDEX edge_in;")?;
    let mut readonly = Store::open_read_only(&path)?;
    assert!(readonly.repair_builtin_indexes().is_err());
    assert!(!indexes()?.iter().any(|n| n == "edge_in"));
    assert_eq!(repair.repair_builtin_indexes()?, ["node_name", "edge_in"]);
    assert_eq!(pin.snapshot_revision("app")?, "before");
    assert_eq!(pin.snapshot_revision("peer")?, "unchanged");
    assert!(repair.repair_builtin_indexes()?.is_empty());
    assert_eq!(repair.snapshot("app")?, Some(edition("app", "before", 8)));
    assert_eq!(
        repair.snapshot("peer")?,
        Some(edition("peer", "unchanged", 3))
    );
    // A compatible version marker is not authority for an altered structural table.
    sql.execute_batch("DROP INDEX node_name; ALTER TABLE edge ADD COLUMN unexpected TEXT")?;
    assert!(repair.repair_builtin_indexes().is_err());
    assert!(!indexes()?.iter().any(|n| n == "node_name"));
    Ok(())
}
