use cg_core::Store;
use cg_indexer::{census, index, repo_id};
use std::fs;
use tempfile::tempdir;
#[test]
fn exact_file_budget_and_config_are_confined_without_losing_valid_sources() {
    let dir = tempdir().unwrap();
    let cap = 4 * 1024 * 1024;
    let file = fs::File::create(dir.path().join("too_big.py")).unwrap();
    file.set_len(cap + 1).unwrap();
    let mut at = vec![b'x'; cap as usize];
    at[0] = b'#';
    fs::write(dir.path().join("at_limit.py"), at).unwrap();
    fs::write(dir.path().join("small.py"), "def useful(): return 1\n").unwrap();
    let c = census(dir.path(), &[]).unwrap();
    assert_eq!(c.skipped_oversized, 1);
    assert_eq!(c.indexable_files, 2);
    let mut st = Store::memory().unwrap();
    let rep = index(&mut st, dir.path(), "cap", &Default::default()).unwrap();
    assert_eq!((rep.files, rep.skipped_oversized), (2, 1));
    let snapshot = st.snapshot("cap").unwrap().unwrap();
    assert!(snapshot.files.iter().any(|f| f.path == "small.py"));
    assert!(snapshot.files.iter().all(|f| f.path != "too_big.py"));
    fs::write(dir.path().join("bad.py"), [0xc0, 0x80]).unwrap();
    let r = index(&mut st, dir.path(), "cap", &Default::default()).unwrap();
    assert_eq!(r.skipped_binary, 1);
    fs::write(dir.path().join("spannercg.json"), "{broken").unwrap();
    assert!(census(dir.path(), &[]).is_err());
    assert!(repo_id(dir.path()).is_err());
    assert_eq!(
        st.snapshot("cap").unwrap().unwrap().revision,
        snapshot.revision
    );
}

#[test]
fn ignored_discovery_shares_a_global_budget_and_does_not_read_ignored_leaf_sources() {
    use cg_indexer::scope;
    let d = tempdir().unwrap();
    let root = d.path();
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join(".gitignore"), "junk*/\n").unwrap();
    fs::write(
        root.join("spannercg.json"),
        r#"{"includeIgnored":["junk*/"]}"#,
    )
    .unwrap();
    // Two individually under-budget ignored roots together exceed the search allowance;
    // a third eligible checkout must not be discovered by another freshly reset budget.
    for top in ["junkA", "junkB"] {
        fs::create_dir(root.join(top)).unwrap();
        for n in 0..1100 {
            fs::create_dir(root.join(top).join(format!("{n:04}"))).unwrap();
        }
    }
    fs::create_dir_all(root.join("junkZ/.git")).unwrap();
    fs::write(root.join("junkZ/not-in-scope.py"), "def possible(): pass").unwrap();
    let result = scope(root, &[], false, None).unwrap();
    assert!(result.truncated);
    assert!(!result.embedded_roots.contains("junkZ/"));
    assert_eq!(census(root, &[]).unwrap().total_files, 0);
    // Turning off opt-in must prune at the top even with a malformed ignore file below.
    fs::write(root.join("spannercg.json"), "{}").unwrap();
    fs::write(root.join("junkA/.gitignore"), [0xff]).unwrap();
    let result = scope(root, &[], false, Some("junkZ/not-in-scope.py")).unwrap();
    assert_eq!(result.ignored, Some(true));
    assert!(!result.truncated);
}
