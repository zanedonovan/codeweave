use anyhow::Result;
use cg_core::{GraphFile, Snapshot, Store};
use serde_json::{json, Value};
fn file(path: &str, text: Option<&str>) -> GraphFile {
    GraphFile {
        path: path.into(),
        source: text.map(String::from),
        ..Default::default()
    }
}
fn snapshot(repo: &str, rev: &str, files: Vec<GraphFile>) -> Snapshot {
    Snapshot {
        repo: repo.into(),
        revision: rev.into(),
        files,
    }
}
fn q(s: &Store, repo: &str, a: Value) -> Value {
    s.query(Some(repo), "text_search", &a).unwrap()
}
#[test]
fn captures_matches_and_original_unicode_coordinates() {
    let mut db = Store::memory().unwrap();
    db.replace(&snapshot(
        "a",
        "v1",
        vec![
            file(
                "src/a",
                Some("nada\n→Straße_API(%x)\n🚀данные\na\"b XXX\nSELECT * OR NOT\n"),
            ),
            file("src_other/b", Some("straße_api")),
        ],
    ))
    .unwrap();
    let v = q(&db, "a", json!({"query":"STRASSE_api","path":"src"}));
    assert_eq!(v["matches"].as_array().unwrap().len(), 1);
    let hit = &v["matches"][0];
    assert_eq!(hit["line"], 2);
    assert_eq!(hit["columnBytes"], 3);
    assert_eq!(hit["endColumnBytes"], 14);
    assert_eq!(hit["snippet"], "→Straße_API(%x)");
    assert_eq!(v["indexedSourceFiles"], 1);
    for needle in ["ДАННЫЕ", "(%x)", "a\"b", "* OR"] {
        let v = q(&db, "a", json!({"query":needle}));
        assert_eq!(v["matches"].as_array().unwrap().len(), 1, "{needle}");
    }
    assert!(db
        .query(Some("unknown"), "text_search", &json!({"query":"any"}))
        .is_err());
    for needle in ["ab", "🚀🚀", "a\nb", "a\0b"] {
        assert!(db
            .query(Some("a"), "text_search", &json!({"query":needle}))
            .is_err());
    }
    for path in ["/etc/passwd", "../src", "x/../../a"] {
        assert!(db
            .query(
                Some("a"),
                "text_search",
                &json!({"query":"abc","path":path})
            )
            .is_err());
    }
}
#[test]
fn literal_results_are_scoped_bounded_and_can_be_repinned() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("g.sqlite");
    let mut w = Store::open(&p).unwrap();
    w.replace(&snapshot(
        "a",
        "v1",
        vec![file("same", Some("needleOne\nneedleOne\n"))],
    ))
    .unwrap();
    w.replace(&snapshot(
        "b",
        "v2",
        vec![file("same", Some("needleTwo\n"))],
    ))
    .unwrap();
    let r = Store::open_read_only(&p).unwrap();
    let old = r.read_view().unwrap();
    let v = q(&w, "a", json!({"query":"needle","limit":1}));
    assert_eq!(v["matches"].as_array().unwrap().len(), 1);
    assert_eq!(v["truncated"], true);
    w.replace(&snapshot("a", "v3", vec![file("same", None)]))
        .unwrap();
    let v = old
        .query(Some("a"), "text_search", &json!({"query":"needleone"}))
        .unwrap();
    assert_eq!(v["matches"].as_array().unwrap().len(), 2);
    assert_eq!(v["revision"], "v1");
    drop(old);
    let v = q(&r, "a", json!({"query":"needle"}));
    assert_eq!(v["revision"], "v3");
    assert_eq!(v["indexedSourceFiles"], 0);
    assert_eq!(v["matches"], json!([]));
    assert_eq!(
        q(&r, "b", json!({"query":"needleone"}))["matches"],
        json!([])
    );
    w.drop_repo("b").unwrap();
    let raw = rusqlite::Connection::open(p).unwrap();
    assert_eq!(
        raw.query_row(
            "SELECT count(*) FROM text_fts WHERE text_fts MATCH '\"needle\"'",
            [],
            |row| row.get::<_, usize>(0)
        )
        .unwrap(),
        0
    );
}
#[test]
fn v2_writer_migrates_only_opted_in_sources_and_readers_never_migrate() -> Result<()> {
    let t = tempfile::tempdir()?;
    let p = t.path().join("legacy.db");
    let db = rusqlite::Connection::open(&p)?;
    db.execute_batch(include_str!("../src/schema.sql"))?;
    db.pragma_update(None, "application_id", 0x43475253)?;
    db.pragma_update(None, "user_version", 2)?;
    db.execute("INSERT INTO repo VALUES('old','v2',1)", [])?;
    db.execute("INSERT INTO file VALUES('old','README.rd','','{}','OneOptIn',0),('old','hidden.rd','','{}',NULL,1)",[])?;
    drop(db);
    assert!(Store::open_read_only(&p).is_err());
    let old = rusqlite::Connection::open(&p)?;
    let v: i64 = old.pragma_query_value(None, "user_version", |r| r.get(0))?;
    assert_eq!(v, 2);
    drop(old);
    Store::open(&p)?;
    let r = Store::open_read_only(&p)?;
    let v = q(&r, "old", json!({"query":"oneoptin"}));
    assert_eq!(v["indexedSourceFiles"], 1);
    assert_eq!(v["matches"][0]["file"], "README.rd");
    assert_eq!(v["revision"], "v2");
    Ok(())
}
#[test]
fn candidate_cap_is_transparent_not_claimed_complete() {
    let mut db = Store::memory().unwrap();
    let mut files = vec![];
    for i in 0..270 {
        files.push(file(&format!("t{i:03}"), Some("common-marker\n")));
    }
    db.replace(&snapshot("a", "1", files)).unwrap();
    let v = q(&db, "a", json!({"query":"marker","limit":100}));
    assert_eq!(v["matches"].as_array().unwrap().len(), 100);
    assert_eq!(v["truncated"], true);
    assert!(v["verifiedCandidateFiles"].as_u64().unwrap() <= 256);
    assert_eq!(v["matches"][0]["file"], "t000");
}
#[test]
fn literal_not_in_document_never_returned_and_late_long_line_returns_hit() {
    let mut db = Store::memory().unwrap();
    let line = format!("{}mAtCh_hereEND", "x".repeat(30000));
    db.replace(&snapshot(
        "repo",
        "v1",
        vec![file("src", Some(&line)), file("split", Some("abc\ndef"))],
    ))
    .unwrap();
    let v = q(&db, "repo", json!({"query":"match_here"}));
    let h = &v["matches"][0];
    assert_eq!(h["columnBytes"], 30000);
    assert_eq!(h["endColumnBytes"], 30010);
    assert!(h["snippet"].as_str().unwrap().len() < 200);
    assert!(h["snippet"].as_str().unwrap().contains("mAtCh_here"));
    assert_eq!(
        q(&db, "repo", json!({"query":"abcdef"}))["matches"],
        json!([])
    );
}
