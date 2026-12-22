use cg_core::{Snapshot, Store};
use std::{fs, path::Path};
fn put(root: &Path, f: &str, s: &str) {
    fs::write(root.join(f), s).unwrap();
}
fn hits(g: &Snapshot) -> Vec<(String, String, u32)> {
    let mut out = vec![];
    for f in &g.files {
        for e in &f.edges {
            if e.metadata["basis"] != "nix-local-inherited-binding" {
                continue;
            }
            let decl = f.nodes.iter().find(|n| n.id == e.target).unwrap();
            assert_eq!(e.kind, "calls");
            assert_eq!(decl.kind, "variable");
            out.push((f.path.clone(), decl.name.clone(), e.line.unwrap()));
        }
    }
    out.sort();
    out
}
#[test]
fn applications_target_their_lexically_visible_inherited_value_not_a_remote_function() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let mut st = Store::memory().unwrap();
    put(
        p,
        "alpha.nix",
        r#"{lib,...}: let
   inherit (lib) mkOption;
   direct = x: mkOption x;
   shadow = mkOption: mkOption 1;
   attr = with lib; mkOption 1;
   nested = let mkOption = x:x; in mkOption 1;
   another = let inherit (lib) mkOption; in mkOption 1;
 in direct {}
"#,
    );
    put(p, "decoy.nix", "let inherit (other) mkOption; in 1");
    put(p, "alien.py", "def f():\n return mkOption(1)\n");
    cg_indexer::index(&mut st, p, "r", &Default::default()).unwrap();
    assert_eq!(
        hits(&st.snapshot("r").unwrap().unwrap()),
        [3, 7].map(|n| ("alpha.nix".into(), "mkOption".into(), n))
    );
    put(p, "alpha.nix", "let inherit mkOption; in mkOption 1");
    cg_indexer::index(&mut st, p, "r", &Default::default()).unwrap();
    assert!(hits(&st.snapshot("r").unwrap().unwrap()).is_empty());
}
