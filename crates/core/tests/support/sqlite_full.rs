//! Real SQLite page-limit failures, without filling the machine's disk or injecting fake errors.
use super::Store;
use crate::{GraphFile, Snapshot};
use anyhow::Result;
use rusqlite::{Connection, ErrorCode};
use serde_json::json;
fn snapshot(rev: &str, body: &str) -> Snapshot {
    Snapshot {
        repo: "scope".into(),
        revision: rev.into(),
        files: vec![GraphFile {
            path: "artifact.rs".into(),
            language: "rust".into(),
            source: Some(body.into()),
            ..Default::default()
        }],
    }
}
fn set_pages(db: &Connection, extra: i64) -> Result<()> {
    let pages: i64 = db.pragma_query_value(None, "page_count", |r| r.get(0))?;
    let pages: i64 =
        db.pragma_update_and_check(None, "max_page_count", pages + extra, |r| r.get(0))?;
    assert!(pages > 0);
    Ok(())
}
fn full(e: &anyhow::Error) -> bool {
    e.downcast_ref::<rusqlite::Error>()
        .and_then(rusqlite::Error::sqlite_error_code)
        == Some(ErrorCode::DiskFull)
}
#[test]
fn full_database_rolls_back_retained_file_and_all_postings_then_accepts_a_retry() -> Result<()> {
    let mut s = Store::memory()?;
    let before = snapshot("one", "old-valid-marker");
    s.replace(&before)?;
    s.set_provenance("scope", "one", &json!({"origin":"valid"}))?;
    set_pages(&s.db, 2)?;
    let after = snapshot("two", &"new-marker example source; ".repeat(12000));
    let e = s.replace_if_revision(&after, Some("one")).unwrap_err();
    assert!(full(&e), "{e:#}");
    assert_eq!(s.snapshot("scope")?, Some(before));
    assert_eq!(
        s.query(
            Some("scope"),
            "text_search",
            &json!({"query":"old-valid-marker"})
        )?["matches"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        s.query(Some("scope"), "text_search", &json!({"query":"new-marker"}))?["matches"],
        json!([])
    );
    assert_eq!(
        s.query(Some("scope"), "status", &json!({}))?["provenance"]["origin"],
        "valid"
    );
    set_pages(&s.db, 4000)?;
    s.replace_if_revision(&after, Some("one"))?;
    assert_eq!(s.revision("scope")?.as_deref(), Some("two"));
    assert_eq!(
        s.query(
            Some("scope"),
            "text_search",
            &json!({"query":"old-valid-marker"})
        )?["matches"],
        json!([])
    );
    Ok(())
}
#[test]
fn full_fts_backfill_never_marks_a_legacy_archive_migrated_and_can_be_reopened() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let p = temp.path().join("archive");
    let db = Connection::open(&p)?;
    db.execute_batch(include_str!("../../src/schema.sql"))?;
    db.pragma_update(None, "application_id", 0x43475253)?;
    db.pragma_update(None, "user_version", 2)?;
    db.execute("INSERT INTO repo VALUES('scope','legacy',1)", [])?;
    // Distinct ASCII trigrams force real postings, not a single compressible token.
    let mut text = String::from("migrate-needle\n");
    for i in 0..50_000u32 {
        use std::fmt::Write;
        writeln!(text, "{:08x}", i.wrapping_mul(2654435761))?;
    }
    db.execute(
        "INSERT INTO file VALUES('scope','file','','{}',?1,0)",
        [&text],
    )?;
    set_pages(&db, 24)?;
    let result = Store::init(db, false, None);
    let e = match result {
        Ok(_) => panic!("constrained migration unexpectedly committed"),
        Err(e) => e,
    };
    assert!(full(&e), "{e:#}");
    let check = Connection::open(&p)?;
    assert_eq!(
        check.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?,
        2
    );
    assert_eq!(
        check.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name IN ('text_map','text_fts','provenance')",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        0
    );
    assert_eq!(
        check.query_row("SELECT length(source) FROM file", [], |r| r
            .get::<_, i64>(0))?,
        text.len() as i64
    );
    drop(check);
    let s = Store::open(&p)?;
    let r = s.query(
        Some("scope"),
        "text_search",
        &json!({"query":"migrate-needle"}),
    )?;
    assert_eq!(r["revision"], "legacy");
    assert_eq!(r["matches"][0]["file"], "file");
    Ok(())
}
