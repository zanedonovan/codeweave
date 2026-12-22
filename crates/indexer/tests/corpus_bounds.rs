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
