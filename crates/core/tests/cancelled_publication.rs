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
