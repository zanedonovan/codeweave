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

#[test]
fn policy_limits_apply_before_the_inspector_can_approve_a_wider_rule_set() {
    use cg_indexer::ProjectPolicy;
    use serde_json::json;
    let parse = |v: serde_json::Value| ProjectPolicy::parse(&v.to_string());
    let blank = vec![""; 4096];
    assert_eq!(
        parse(json!({"include":blank,"unknownUnrelated":[false,7]}))
            .unwrap()
            .include
            .len(),
        4096
    );
    assert!(parse(json!({"include":blank,"exclude":["hidden/"]})).is_err());
    assert!(parse(json!({"includeIgnored":vec!["";4097]})).is_err());
    for r in [
        "never\n**",
        "outside\r",
        "secret\0",
        "a".repeat(4097).as_str(),
    ] {
        assert!(parse(json!({"include":[r]})).is_err());
    }
    let table = (0..257)
        .map(|i| (format!("suffix{i}"), json!("c")))
        .collect::<serde_json::Map<_, _>>();
    assert!(parse(json!({"extensions":table})).is_err());
    let mut at = table;
    at.remove("suffix256");
    assert_eq!(
        parse(json!({"extensions":at})).unwrap().extensions.len(),
        256
    );
    assert!(ProjectPolicy::parse(r#"{"extensions":{"h":"c",".H":"c"}}"#).is_err());
    assert!(
        !ProjectPolicy::parse(r#"{"extensions":{"h":"unknown-private-marker"}}"#)
            .unwrap_err()
            .to_string()
            .contains("unknown-private-marker")
    );
}

#[test]
fn skipped_repo_hints_are_capped_not_complete_or_permission_to_scan() {
    use cg_indexer::scope;
    let t = tempdir().unwrap();
    let root = t.path();
    // Metadata-only repo markers: no Git client or content lookup under skipped paths.
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join(".gitignore"), "blocked/\n").unwrap();
    for i in 0..101 {
        let p = root.join(format!("blocked/r{i:03}"));
        fs::create_dir_all(p.join(".git")).unwrap();
        fs::write(p.join("internal.py"), "def excluded(): pass").unwrap();
    }
    fs::write(root.join("visible.rs"), "fn checked(){}").unwrap();
    let v = scope(root, &[], true, None).unwrap();
    assert!(v.truncated);
    assert_eq!(v.skipped_repos.len(), 100);
    assert!(v.skipped_repos.contains("blocked/r000/"));
    assert!(!v.skipped_repos.contains("blocked/r100/"));
    assert!(v.embedded_roots.is_empty());
    assert_eq!(census(root, &[]).unwrap().indexable_files, 1);
    fs::write(
        root.join("spannercg.json"),
        r#"{"includeIgnored":["blocked/r100/"],"exclude":["blocked/r050/"]}"#,
    )
    .unwrap();
    let v = scope(root, &[], true, None).unwrap();
    assert!(!v.truncated);
    assert_eq!(v.skipped_repos.len(), 99);
    assert!(!v.skipped_repos.contains("blocked/r050/"));
    assert_eq!(
        v.embedded_roots.into_iter().collect::<Vec<_>>(),
        ["blocked/r100/"]
    );
    assert_eq!(census(root, &[]).unwrap().indexable_files, 2);
}

#[cfg(unix)]
#[test]
fn config_resolution_follows_the_selected_directory_handle_not_a_reused_checkout_name() {
    use cg_indexer::repo_id_held;
    let temp = tempdir().unwrap();
    let live = temp.path().join("checkout");
    fs::create_dir(&live).unwrap();
    fs::write(live.join("spannercg.json"), r#"{"repoId":"original"}"#).unwrap();
    let held = fs::File::open(&live).unwrap();
    let previous = temp.path().join("archived");
    fs::rename(&live, &previous).unwrap();
    fs::create_dir(&live).unwrap();
    fs::write(live.join("spannercg.json"), r#"{"repoId":"replacement"}"#).unwrap();
    assert_eq!(
        repo_id_held(held.try_clone().unwrap()).unwrap().as_deref(),
        Some("original")
    );
    assert_eq!(repo_id(&live).unwrap().as_deref(), Some("replacement"));
    let leaf = previous.join("spannercg.json");
    fs::remove_file(&leaf).unwrap();
    std::os::unix::fs::symlink(live.join("spannercg.json"), &leaf).unwrap();
    assert!(repo_id_held(held).is_err());
    assert_eq!(repo_id(&live).unwrap().as_deref(), Some("replacement"));
}
