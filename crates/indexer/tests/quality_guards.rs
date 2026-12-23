//! Cross-branch tests drawn from LLVM's uncovered source-map locations.
//! Exercise public outcomes (classification + graph), not internal counters alone.
use cg_core::{Snapshot, Store};
use cg_indexer::{census, index, repo_id};
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn callees<'a>(s: &'a Snapshot, p: &str) -> Vec<&'a str> {
    let f = s.files.iter().find(|f| f.path == p).unwrap();
    let mut out = f
        .edges
        .iter()
        .filter(|e| e.kind == "calls")
        .filter_map(|e| {
            s.files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
        })
        .map(|n| n.file_path.as_str())
        .collect::<Vec<_>>();
    out.sort();
    out.dedup();
    out
}
#[test]
fn classification_includes_config_force_and_generated_test_fixture_precedence() {
    let d = tempdir().unwrap();
    assert!(repo_id(d.path()).unwrap().is_none());
    for (p, s) in [
        (
            "spannercg.json",
            r#"{"repoId":"root","extensions":{".DX":"python"},"include":["denied/one.dx"],"exclude":["skip/**"]}"#,
        ),
        (".ignore", "denied/\n"),
        ("denied/one.dx", "pass\n"),
        ("denied/two.dx", "pass\n"),
        ("skip/x.py", "pass\n"),
        ("vendor/foo.py", "pass\n"),
        ("bazel-out/foo.py", "pass\n"),
        ("cmake-build-native/x.py", ""),
        ("pkg.egg-info/lib.py", ""),
        ("TestFixtures/foo.pb.go", "package f\n"),
        ("x.generated.go", "package x\n"),
        ("tests/test_generated_pb2.py", ""),
        ("unittest_test.py", ""),
        ("types.spec.ts", "export const x = 1"),
        ("ServiceTest.java", "class ServiceTest {}"),
        ("project/flag.txt", "plain"),
        ("visible.py", "pass\n"),
    ] {
        put(d.path(), p, s)
    }
    assert_eq!(repo_id(d.path()).unwrap().as_deref(), Some("root"));
    let r = census(d.path(), &[]).unwrap();
    assert_eq!(
        (
            r.total_code,
            r.total_fixture,
            r.total_generated,
            r.total_test
        ),
        (2, 1, 2, 3)
    );
    assert!(r.recommended_excludes.contains(&"**/TestFixtures/".into()));
    assert_eq!(r.indexable_files, 8);
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "r", &Default::default()).unwrap();
    let s = st.snapshot("r").unwrap().unwrap();
    assert!(s
        .files
        .iter()
        .any(|f| f.path == "denied/one.dx" && f.language == "python"));
    assert!(!s.files.iter().any(|f| f.path == "denied/two.dx"));
}
#[test]
fn pnpm_literal_membership_and_subpath_cannot_escape_or_choose_excluded_decoy() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    for(p,s) in [("pnpm-workspace.yaml","# other options\npackages:\n  - 'packages/*' # include\n  - '!packages/ignored'\n  - '/absolute'\nother:\n  - 'decoys/*'\n"),
 ("packages/real/package.json",r#"{"name":"@local/a"}"#),("packages/ignored/package.json",r#"{"name":"@local/a"}"#),("decoys/x/package.json",r#"{"name":"@local/a"}"#),("packages/real/entry.mts","export function open(){}"),("packages/ignored/entry.mts","export function open(){}"),("decoys/x/entry.mts","export function open(){}"),("secret.ts","export function vault(){}"),
 ("client.ts","import {open} from '@local/a/entry.mjs';import {vault} from '@local/a/../../secret';export function run(){open();vault()}")]{put(d.path(),p,s)}
    index(&mut st, d.path(), "w", &Default::default()).unwrap();
    assert_eq!(
        callees(&st.snapshot("w").unwrap().unwrap(), "client.ts"),
        vec!["packages/real/entry.mts"]
    );
    // Config-only edit: the excluded candidate which exists in source becomes an ambiguous peer.
    put(
        d.path(),
        "pnpm-workspace.yaml",
        "packages:\n  - 'packages/*'\n",
    );
    let r = index(&mut st, d.path(), "w", &Default::default()).unwrap();
    assert!(r.published);
    assert_eq!(r.extracted, 1, "only pnpm-workspace.yaml content changed");
    assert_eq!(r.reused + r.extracted, r.files);
    assert!(callees(&st.snapshot("w").unwrap().unwrap(), "client.ts").is_empty());
}
#[test]
fn diagnostics_for_invalid_repo_configuration_leave_previous_graph() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    put(d.path(), "main.py", "def f(): return 1\n");
    index(&mut st, d.path(), "r", &Default::default()).unwrap();
    let rev = st.revision("r").unwrap();
    for text in ["{ broken", "{\"extensions\":[]}"] {
        put(d.path(), "spannercg.json", text);
        assert!(index(&mut st, d.path(), "r", &Default::default()).is_err());
        assert_eq!(st.revision("r").unwrap(), rev)
    }
    #[cfg(unix)]
    {
        use cg_indexer::repo_id_held;
        use std::os::unix::fs::symlink;
        let config = d.path().join("spannercg.json");
        fs::remove_file(&config).unwrap();
        let held = fs::File::open(d.path()).unwrap();
        let held_id = || repo_id_held(held.try_clone().unwrap());
        for content in [None, Some("{}")] {
            if let Some(text) = content {
                fs::write(&config, text).unwrap();
            }
            assert_eq!(repo_id(d.path()).unwrap(), None);
            assert_eq!(held_id().unwrap(), None);
        }
        let external = tempdir().unwrap();
        let foreign = external.path().join("foreign.cfg");
        let dangling = external.path().join("absent.cfg");
        let foreign_bytes = br#"{"repoId":"alias","unknown":"private-marker"}"#;
        fs::write(&foreign, foreign_bytes).unwrap();
        // Make a successful full index observable rather than relying on a no-op revision.
        let old = st.snapshot("r").unwrap().unwrap();
        put(d.path(), "main.py", "def after_repair(): return 2\n");
        fs::remove_file(&config).unwrap();
        for target in [&foreign, &dangling] {
            symlink(target, &config).unwrap();
            assert!(repo_id(d.path()).is_err());
            assert!(held_id().is_err());
            assert!(index(&mut st, d.path(), "r", &Default::default()).is_err());
            assert_eq!(st.snapshot("r").unwrap().as_ref(), Some(&old));
            assert!(st.snapshot("alias").unwrap().is_none());
            assert_eq!(fs::read(&foreign).unwrap(), foreign_bytes);
            assert!(!dangling.exists());
            fs::remove_file(&config).unwrap();
        }
        fs::write(&config, r#"{"repoId":"r"}"#).unwrap();
        assert_eq!(repo_id(d.path()).unwrap().as_deref(), Some("r"));
        assert_eq!(held_id().unwrap().as_deref(), Some("r"));
        assert!(
            index(&mut st, d.path(), "r", &Default::default())
                .unwrap()
                .published
        );
        let repaired = st.snapshot("r").unwrap().unwrap();
        assert_ne!(old.revision, repaired.revision);
        assert!(repaired
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .any(|n| n.name == "after_repair"));
    }
}
