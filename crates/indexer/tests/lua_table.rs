use cg_core::Store;
use cg_indexer::index;
use std::fs;
use tempfile::tempdir;
#[test]
fn same_local_table_only_and_no_edges_after_mutation_or_shadow() {
    for ext in ["lua", "luau"] {
        let d = tempdir().unwrap();
        let base="local T = {}\nlocal Other = {}\nfunction T.go() end\nfunction Other.go() end\nfunction T:more() T.go() end\nfunction Other:more() end\nT.go()\nT:more()\nUnknown.go()\n";
        let p = d.path().join(format!("app.{ext}"));
        let mut st = Store::memory().unwrap();
        for (extra, want) in [
            ("", 3),
            ("T.go = replacement\n", 1),
            ("function f(T) T.go() end\n", 0),
            ("T[k] = replacement\n", 0),
            ("rawset(T, k, replacement)\n", 0),
            ("function T.go() end\n", 1),
            ("T = Other\n", 0),
            ("local alias = T\nalias.go = replacement\nT.go()\n", 0),
            ("for _, T in pairs(tables) do T.go() end\n", 0),
        ] {
            fs::write(&p, format!("{base}{extra}")).unwrap();
            index(&mut st, d.path(), "lua", &Default::default()).unwrap();
            let s = st.snapshot("lua").unwrap().unwrap();
            let f = &s.files[0];
            let out = f
                .edges
                .iter()
                .filter(|e| e.kind == "calls")
                .collect::<Vec<_>>();
            assert_eq!(out.len(), want, "{ext} {extra}: {out:?}");
            assert!(out.iter().all(|e| f
                .nodes
                .iter()
                .any(|n| n.id == e.target && n.qualified_name.starts_with("T::"))));
        }
    }
}
