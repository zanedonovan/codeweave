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
