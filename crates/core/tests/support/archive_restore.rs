use anyhow::Result;
use cg_core::{ArchivePathState::*, ReadOnlyArchive, Snapshot, Store};
use std::fs;
use std::path::Path;
fn write(p: &Path, rev: &str) -> Result<()> {
    Store::open(p)?.replace(&Snapshot {
        repo: "demo".into(),
        revision: rev.into(),
        files: vec![],
    })
}
#[test]
fn explicit_refresh_validates_before_swapping_and_preserves_old_read_on_failure() -> Result<()> {
    let t = tempfile::tempdir()?;
    let live = t.path().join("live");
    let old = t.path().join("old");
    fs::create_dir(&live)?;
    let path = live.join("db");
    write(&path, "one")?;
    let mut r = ReadOnlyArchive::open(&path)?;
    fs::rename(&live, &old)?;
    assert_eq!(r.path_state()?, Missing);
    assert!(!r.reopen_if_replaced()?);
    assert!(!live.exists());
    fs::create_dir(&live)?;
    let other = rusqlite::Connection::open(&path)?;
    other.execute_batch("CREATE TABLE unrelated(x); INSERT INTO unrelated VALUES(71)")?;
    drop(other);
    let bytes = fs::read(&path)?;
    assert_eq!(r.path_state()?, Replaced);
    assert!(r.reopen_if_replaced().is_err());
    assert_eq!(fs::read(&path)?, bytes);
    assert_eq!(r.store().revision("demo")?.as_deref(), Some("one"));
    fs::rename(&path, live.join("unrelated"))?;
    std::os::unix::fs::symlink(old.join("db"), &path)?;
    assert!(r.path_state().is_err());
    assert!(r.reopen_if_replaced().is_err());
    fs::remove_file(&path)?;
    write(&path, "two")?;
    fs::hard_link(&path, live.join("alias"))?;
    assert!(r.reopen_if_replaced().is_err());
    assert_eq!(r.store().revision("demo")?.as_deref(), Some("one"));
    fs::remove_file(live.join("alias"))?;
    assert!(r.reopen_if_replaced()?);
    assert_eq!(r.path_state()?, Same);
    assert!(!r.reopen_if_replaced()?);
    assert_eq!(r.store().revision("demo")?.as_deref(), Some("two"));
    Ok(())
}
#[test]
fn reader_refresh_distinguishes_ordinary_publication_from_new_archive() -> Result<()> {
    let t = tempfile::tempdir()?;
    let file = t.path().join("db");
    let mut w = Store::open(&file)?;
    w.replace(&Snapshot {
        repo: "demo".into(),
        revision: "one".into(),
        files: vec![],
    })?;
    let mut r = w.pinned_reader()?;
    let first = r.store().read_view()?;
    w.replace(&Snapshot {
        repo: "demo".into(),
        revision: "two".into(),
        files: vec![],
    })?;
    assert_eq!(first.snapshot_revision("demo")?, "one");
    drop(first);
    assert_eq!(r.store().revision("demo")?.as_deref(), Some("two"));
    assert_eq!(r.path_state()?, Same);
    assert!(!r.reopen_if_replaced()?);
    assert!(Store::memory()?.pinned_reader().is_err());
    Ok(())
}
