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
