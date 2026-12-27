use cg_core::Store;
use cg_indexer::index;
use std::fs;
use tempfile::tempdir;
const SAMPLE: &str = include_str!("../../extract/tests/recovery-fixtures/type-import.ts");
#[test]
fn recovered_files_reported_on_first_and_cached_scan_without_storing_source() {
    let d = tempdir().unwrap();
    let marker = "unique-private-text-do-not-record";
    for i in 0..18 {
        fs::write(
            d.path().join(format!("f{i:02}.ts")),
            format!("{SAMPLE}\n// {marker}\n"),
        )
        .unwrap();
    }
    fs::write(d.path().join("valid.ts"), "export const healthy = 1;\n").unwrap();
    let mut st = Store::memory().unwrap();
    for fresh in [true, false] {
        let r = index(&mut st, d.path(), "t", &Default::default()).unwrap();
        assert_eq!(r.published, fresh);
        assert_eq!(r.parse_recovery_files, 18);
        assert_eq!(r.parse_recovery_paths.len(), 16);
        assert_eq!(r.parse_recovery_paths[0], "f00.ts");
        assert_eq!(r.parse_recovery_paths[15], "f15.ts");
        assert_eq!(r.extracted, if fresh { 19 } else { 0 });
        assert_eq!(r.reused, if fresh { 0 } else { 19 });
        assert!(!serde_json::to_string(&r).unwrap().contains(marker));
    }
    let snap = st.snapshot("t").unwrap().unwrap();
    let raw = st.raw_cache("t").unwrap();
    assert_eq!(raw.len(), 19);
    for f in snap.files.iter().chain(raw.iter().map(|(_, f)| f)) {
        assert!(f.source.is_none());
        assert!(!serde_json::to_string(f).unwrap().contains(marker));
        if f.path != "valid.ts" {
            assert!(f
                .diagnostics
                .iter()
                .any(|d| serde_json::from_str::<serde_json::Value>(d)
                    .is_ok_and(|v| v["code"] == "parse_recovery" && v["partial"] == true)));
        }
    }
    fs::write(d.path().join("bad.ts"), "const x: = 3;\n").unwrap();
    assert!(index(&mut st, d.path(), "t", &Default::default()).is_err());
    assert_eq!(st.snapshot("t").unwrap().unwrap().revision, snap.revision);
}

#[test]
fn partial_file_path_sample_is_bounded_by_characters_without_splitting_utf8() {
    let root = tempdir().unwrap();
    // Five 98-byte ASCII components leave room under macOS's 1024-byte limit
    // for the temporary directory. Put multibyte characters at the cut itself.
    let directories = format!("{}/", "a".repeat(98)).repeat(5);
    let prefix = format!("{directories}{}", "b".repeat(14));
    assert_eq!(prefix.len(), 509);
    let canonical = format!("{prefix}яяяя.ts");
    assert!(!canonical.is_char_boundary(512));
    let long = root.path().join(&canonical);
    fs::create_dir_all(long.parent().unwrap()).unwrap();
    fs::write(&long, SAMPLE).unwrap();
    let mut store = Store::memory().unwrap();
    let report = index(&mut store, root.path(), "t", &Default::default()).unwrap();
    assert_eq!(report.parse_recovery_files, 1);
    assert_eq!(report.parse_recovery_paths, [format!("{prefix}яяя")]);
    assert_eq!(report.parse_recovery_paths[0].chars().count(), 512);
    assert!(report.parse_recovery_paths[0].len() > 512);
    assert_eq!(
        store.snapshot("t").unwrap().unwrap().files[0].path,
        canonical
    );
}

#[test]
fn observed_provenance_failure_or_forged_binding_never_replaces_a_revision() {
    use cg_indexer::index_with_provenance;
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let f = root.join("app.ts");
    let mut s = cg_core::Store::memory().unwrap();
    std::fs::write(&f, "export const first=1;").unwrap();
    let a = cg_indexer::index(&mut s, root, "one", &Default::default())
        .unwrap()
        .revision;
    std::fs::write(&f, "export const next=2;").unwrap();
    for fail in [true, false] {
        let r = index_with_provenance(&mut s, root, None, "one", &Default::default(), || {
            if fail {
                anyhow::bail!("observation incomplete")
            }
            Ok(serde_json::json!({"_localCliRoot":"not authorized"}))
        });
        let error = r.err().unwrap().to_string();
        assert!(error.contains(if fail { "incomplete" } else { "held directory" }));
        let current = s.snapshot("one").unwrap().unwrap();
        assert_eq!(current.revision, a);
        assert!(current
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .any(|n| n.name == "first"));
    }
    let b = index_with_provenance(&mut s, root, None, "one", &Default::default(), || {
        Ok(serde_json::json!({"origin":"manual"}))
    })
    .unwrap();
    assert_ne!(a, b.revision);
    assert_eq!(
        s.query(Some("one"), "status", &serde_json::json!({}))
            .unwrap()["provenance"]["origin"],
        "manual"
    );
}

#[test]
fn explicit_parse_tolerance_omits_only_failed_files_and_remains_partial() {
    // Exact pinned original full-pipeline.test.ts L187 fixture.
    let d = tempdir().unwrap();
    let src = d.path().join("src");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("good1.ts"), "export function good1(): number { return 1; }\n").unwrap();
    fs::write(src.join("good2.ts"), "export function good2(): number { return 2; }\n").unwrap();
    let broken = src.join("broken.ts");
    const BAD: &str = "export function broken(\n  this is { not valid typescript at all\n";
    fs::write(&broken, BAD).unwrap();
    fs::write(d.path().join("spannercg.json"), r#"{"include":["**/*.ts"],"exclude":[]}"#).unwrap();
    let mut store = Store::memory().unwrap();
    let tolerant = cg_indexer::IndexOptions { allow_parse_errors: true, ..Default::default() };
    assert!(index(&mut store, d.path(), "r", &Default::default()).is_err());
    let first = index(&mut store, d.path(), "r", &tolerant).unwrap();
    assert_eq!(first.files, 2);
    assert_eq!(first.parse_failure_files, 1);
    assert_eq!(first.parse_failure_paths, ["src/broken.ts"]);
    assert_eq!(first.extracted, 2);
    assert!(first.published);
    let status = store.query(Some("r"), "status", &serde_json::json!({})).unwrap();
    assert_eq!(status["index"]["state"], "partial");
    assert_eq!(status["index"]["scan"]["indexed"], 2);
    assert_eq!(status["index"]["scan"]["skippedUnsupported"], 1); // spannercg.json is not source
    assert_eq!(status["index"]["scan"]["consideredByPolicy"], 4);
    assert_eq!(status["index"]["scan"]["parseFailures"], 1);
    assert!(store.read_view().unwrap().local_graph("r").unwrap().partial());
    for name in ["good1", "good2"] {
        let result=store.query(Some("r"), "search", &serde_json::json!({"query":name})).unwrap();
        assert_eq!(result["indexParseFailures"]["r"], 1);
        assert!(result["nodes"].as_array().unwrap().iter().any(|n| n["name"]==name));
    }
    let raw = store.raw_cache("r").unwrap();
    assert!(raw.iter().all(|(_, f)| f.path != "src/broken.ts"));
    assert!(store.snapshot("r").unwrap().unwrap().files.iter().all(|f| f.path != "src/broken.ts"));
    let warm=index(&mut store,d.path(),"r",&tolerant).unwrap();
    assert!(!warm.published);
    assert_eq!(warm.revision,first.revision);
    assert_eq!(warm.parse_failure_files,1);
    assert_eq!(warm.reused,2);
    assert_eq!(warm.extracted,0);
    // Strict scan must still refuse despite warm good-file cache.
    assert!(index(&mut store,d.path(),"r",&Default::default()).is_err());
    assert_eq!(store.revision("r").unwrap(),Some(first.revision.clone()));
    // A changed malformed file must change the actual held revision.
    fs::write(&broken,format!("{BAD}// different held bytes\n")).unwrap();
    let changed=index(&mut store,d.path(),"r",&tolerant).unwrap();
    assert!(changed.published);
    assert_ne!(changed.revision,first.revision);
    assert_eq!(changed.parse_failure_files,1);
    // When fixed it is indexed normally, clears partial status and is findable.
    fs::write(&broken,"export function restored(): number { return 3; }\n").unwrap();
    let fixed=index(&mut store,d.path(),"r",&Default::default()).unwrap();
    assert_eq!(fixed.files,3);
    assert_eq!(fixed.parse_failure_files,0);
    assert_eq!(fixed.source_changes.added,["src/broken.ts"]);
    let status=store.query(Some("r"),"status",&serde_json::json!({})).unwrap();
    assert_eq!(status["index"]["state"],"complete");
    assert!(status["index"]["scan"].get("parseFailures").is_none());
    assert!(!store.read_view().unwrap().local_graph("r").unwrap().partial());
    // A subsequent malformed edit removes previous graph and raw symbols.
    fs::write(&broken,BAD).unwrap();
    let partial=index(&mut store,d.path(),"r",&tolerant).unwrap();
    assert_eq!(partial.source_changes.removed,["src/broken.ts"]);
    assert!(store.raw_cache("r").unwrap().iter().all(|(_,f)|f.path!="src/broken.ts"));
    let result=store.query(Some("r"),"search",&serde_json::json!({"query":"restored"})).unwrap();
    assert!(result["nodes"].as_array().unwrap().is_empty());
    assert_eq!(result["indexParseFailures"]["r"],1);
    // A real native parser-budget rejection is not an allowed syntax omission.
    let deep=src.join("deep.ts");
    fs::write(&deep,format!("export const value = {}1{};\n","(".repeat(150),")".repeat(150))).unwrap();
    let budget=index(&mut store,d.path(),"r",&tolerant).unwrap_err();
    assert!(format!("{budget:#}").contains("syntax tree exceeds traversal budget"));
    assert_eq!(store.revision("r").unwrap(),Some(partial.revision.clone()));
    fs::remove_file(deep).unwrap();
    // An all-malformed run is not successful, and invalid SCIP input stays fatal.
    fs::remove_file(src.join("good1.ts")).unwrap();
    fs::remove_file(src.join("good2.ts")).unwrap();
    assert!(index(&mut store,d.path(),"r",&tolerant).is_err());
    assert_eq!(store.revision("r").unwrap(),Some(partial.revision.clone()));
    let missing_scip=cg_indexer::IndexOptions { allow_parse_errors:true, scip:vec![d.path().join("missing.scip")], ..Default::default() };
    assert!(index(&mut store,d.path(),"r",&missing_scip).is_err());
    assert_eq!(store.revision("r").unwrap(),Some(partial.revision));
}

#[test]
fn only_native_rejected_parse_tree_is_classified_as_tolerable() {
    use cg_extract::ExtractError;
    assert!(cg_extract::extract("bad.ts","export function broken(\n","typescript").unwrap_err().is_rejected_parse_tree());
    for error in [
        ExtractError::Syntax("file exceeds 4 MiB parser budget".into()),
        ExtractError::Syntax("parser returned null tree".into()),
        ExtractError::Syntax("tree depth limit".into()),
        ExtractError::Unsupported("unknown".into()),
        ExtractError::Contract("parse tree contains syntax errors; no graph produced".into()),
    ] {
        assert!(!error.is_rejected_parse_tree(), "{error}");
    }
}
