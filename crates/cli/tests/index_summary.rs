//! Explicit human summary over a real local published archive.
#![cfg(unix)]
use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::tempdir;
fn cli(db: &Path, root: &Path, repo: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codeweave"))
        .current_dir(root)
        .arg("--db")
        .arg(db)
        .args(["--repo", repo])
        .args(args)
        .env_remove("SPANNERCG_REPO")
        .env_remove("SPANNERCG_DB")
        .env("SPANNERCG_NO_UPDATE_CHECK", "1")
        .env("SPANNERCG_NO_DAEMON", "1")
        .env("SPANNERCG_NO_WATCH", "1")
        .output()
        .unwrap()
}
fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
fn status(db: &Path, root: &Path, repo: &str) -> Value {
    serde_json::from_str(&success(cli(db, root, repo, &["status", "--json"]))).unwrap()
}
fn expected(s: &Value, action: &str, state: &str) -> String {
    assert_eq!(s["index"]["state"], state);
    format!(
        "Index {action} ({state}): {} symbols, {} relationships\n",
        s["counts"]["nodes"].as_u64().unwrap(),
        s["counts"]["explicitEdges"].as_u64().unwrap()
    )
}
fn fixture(root: &Path) {
    fs::create_dir(root).unwrap();
    // Exact original index-command.test.ts beforeEach source files.
    fs::write(root.join("a.ts"), "export function greet(name: string) { return hello(name); }\nexport function hello(n: string) { return 'hi ' + n; }\n").unwrap();
    fs::write(
        root.join("b.ts"),
        "import { greet } from './a';\nexport function main() { return greet('world'); }\n",
    )
    .unwrap();
}
#[test]
fn explicit_summary_reports_exact_published_counts_on_update_and_noop() {
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fixture(&root);
    let sibling = d.path().join("sibling");
    fs::create_dir(&sibling).unwrap();
    fs::write(
        sibling.join("other.ts"),
        "export function other() { return 1; }\n",
    )
    .unwrap();
    let db = d.path().join("graph.sqlite");
    success(cli(&db, &sibling, "other", &["index", "--json"]));
    let unrelated = status(&db, &sibling, "other");
    let first = success(cli(&db, &root, "scope", &["index", "--summary"]));
    let s = status(&db, &root, "scope");
    assert_eq!(s["counts"]["nodes"], 6);
    assert!(s["counts"]["explicitEdges"].as_u64().unwrap() > 0);
    assert_eq!(first, expected(&s, "updated", "complete"));
    assert_eq!(
        success(cli(
            &db,
            &root,
            "scope",
            &["index", "--summary", "--defer-wal"]
        )),
        expected(&s, "unchanged", "complete")
    );
    assert_eq!(status(&db, &root, "scope")["revision"], s["revision"]);
    assert_eq!(status(&db, &root, "scope")["counts"], s["counts"]);
    assert_eq!(
        status(&db, &sibling, "other")["revision"],
        unrelated["revision"]
    );
    assert_eq!(
        status(&db, &sibling, "other")["counts"],
        unrelated["counts"]
    );

    // Existing structured and quiet contracts remain independent modes.
    let pretty = success(cli(&db, &root, "scope", &["index"]));
    let compact = success(cli(&db, &root, "scope", &["index", "--json"]));
    assert!(pretty.contains("\n  \"repo\"") && compact.lines().count() == 1);
    let p: Value = serde_json::from_str(&pretty).unwrap();
    let c: Value = serde_json::from_str(&compact).unwrap();
    assert_eq!(p, c);
    assert_eq!(p["published"], false);
    assert_eq!(p["revision"], s["revision"]);
    assert_eq!(success(cli(&db, &root, "scope", &["index", "--quiet"])), "");
    let sync: Value = serde_json::from_str(&success(cli(&db, &root, "scope", &["sync"]))).unwrap();
    assert_eq!(sync["revision"], s["revision"]);
}
#[test]
fn summary_conflicts_and_failed_index_are_not_successful_output() {
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fixture(&root);
    let db = d.path().join("graph.sqlite");
    for args in [
        &["--json", "index", "--summary"][..],
        &["index", "--summary", "--json"][..],
        &["-j", "index", "--summary"][..],
        &["index", "--summary", "-j"][..],
        &["index", "--summary", "--quiet"][..],
        &["sync", "--summary"][..],
    ] {
        let o = cli(&db, &root, "scope", args);
        assert!(!o.status.success(), "{args:?}");
        assert!(o.stdout.is_empty(), "{args:?}");
        assert!(!db.exists(), "rejected arguments entered writer: {args:?}");
    }
    success(cli(&db, &root, "scope", &["index", "--summary"]));
    let before = status(&db, &root, "scope");
    fs::write(root.join("bad.ts"), "const x: = 3;\n").unwrap();
    for flags in [&["index", "--summary", "--strict"][..], &["index", "--quiet", "--strict"][..]] {
        let o = cli(&db, &root, "scope", flags);
        assert!(!o.status.success() && o.stdout.is_empty(), "{flags:?}");
        assert!(!o.stderr.is_empty());
    }
    let after = status(&db, &root, "scope");
    assert_eq!(before["revision"], after["revision"]);
    assert_eq!(before["counts"], after["counts"]);
}
#[test]
fn summary_reports_partial_even_when_the_partial_revision_is_reused() {
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fixture(&root);
    let db = d.path().join("graph.sqlite");
    fs::write(
        root.join("recovery.ts"),
        include_str!("../../extract/tests/recovery-fixtures/type-import.ts"),
    )
    .unwrap();
    let first = success(cli(&db, &root, "scope", &["index", "--summary"]));
    let s = status(&db, &root, "scope");
    assert_eq!(first, expected(&s, "updated", "partial"));
    assert!(s["index"]["scan"]["diagnosticFiles"].as_u64().unwrap() > 0);
    assert_eq!(
        success(cli(&db, &root, "scope", &["index", "--summary"])),
        expected(&s, "unchanged", "partial")
    );
    let after = status(&db, &root, "scope");
    assert_eq!(after["revision"], s["revision"]);
    assert_eq!(after["counts"], s["counts"]);
}

#[test]
fn everyday_full_index_tolerates_parse_errors_and_preserves_strict_scope() {
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fs::create_dir_all(root.join("src")).unwrap();
    // Exact pinned original full-pipeline.test.ts L187 fixture.
    fs::write(root.join("src/good1.ts"), "export function good1(): number { return 1; }\n").unwrap();
    fs::write(root.join("src/good2.ts"), "export function good2(): number { return 2; }\n").unwrap();
    fs::write(root.join("src/broken.ts"), "export function broken(\n  this is { not valid typescript at all\n").unwrap();
    fs::write(root.join("spannercg.json"), r#"{"include":["**/*.ts"],"exclude":[]}"#).unwrap();
    let db = d.path().join("graph.sqlite");
    assert!(!cli(&db,&root,"scope",&["index","--strict","--json"]).status.success());
    let text=success(cli(&db,&root,"scope",&["index","--summary"]));
    let before=status(&db,&root,"scope");
    assert_eq!(text,expected(&before,"updated","partial"));
    assert_eq!(before["index"]["scan"]["parseFailures"],1);
    for query in ["good1","good2"] {
        let found:Value=serde_json::from_str(&success(cli(&db,&root,"scope",&["query",query,"--json"]))).unwrap();
        assert!(found["nodes"].as_array().unwrap().iter().any(|n|n["name"]==query));
        assert_eq!(found["indexParseFailures"]["scope"],1);
    }
    let legacy=cli(&db,&root,"scope",&["query","good1","--path",".","--json"]);
    assert!(legacy.status.success(), "{}", String::from_utf8_lossy(&legacy.stderr));
    assert!(String::from_utf8_lossy(&legacy.stderr).contains("Index is partial"));
    assert!(serde_json::from_slice::<Value>(&legacy.stdout).unwrap().is_array());
    let md=success(cli(&db,&root,"scope",&["explore","good1 good2","--markdown"]));
    assert!(md.contains("Index is partial: malformed source files were omitted."));
    assert!(!cli(&db,&root,"scope",&["sync","--path","src/good1.ts","--strict"]).status.success());
    assert!(!cli(&db,&root,"scope",&["sync","--path","src/good1.ts"]).status.success());
    assert_eq!(status(&db,&root,"scope")["revision"],before["revision"]);
    let warm:Value=serde_json::from_str(&success(cli(&db,&root,"scope",&["sync","--json"]))).unwrap();
    assert_eq!(warm["published"],false);
    assert_eq!(warm["parseFailureFiles"],1);
    assert_eq!(warm["revision"],before["revision"]);
    let strict=cli(&db,&root,"scope",&["sync","--strict","--json"]);
    assert!(!strict.status.success());
    assert_eq!(status(&db,&root,"scope")["revision"],before["revision"]);
    let quiet=cli(&db,&root,"scope",&["index","--quiet"]);
    assert!(quiet.status.success() && quiet.stdout.is_empty());
    assert!(String::from_utf8_lossy(&quiet.stderr).contains("Index is partial"));
    fs::write(root.join("src/broken.ts"),"export const fixed = 3;\n").unwrap();
    assert!(cli(&db,&root,"scope",&["sync","--json"]).status.success());
    let complete=status(&db,&root,"scope");
    assert_eq!(complete["index"]["state"],"complete");
    assert!(complete["index"]["scan"].get("parseFailures").is_none());
}
