use cg_core::{Snapshot, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
fn run(st: &mut Store, root: &Path) -> Snapshot {
    cg_indexer::index(st, root, "fixture", &Default::default()).unwrap();
    st.snapshot("fixture").unwrap().unwrap()
}
fn edges(s: &Snapshot, filename: &str) -> BTreeSet<(String, String, String)> {
    let ids: BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.clone(), (f.path.as_str(), n.name.as_str())))
        })
        .collect();
    let source = s.files.iter().find(|f| f.path == filename).unwrap();
    source
        .edges
        .iter()
        .filter(|e| e.metadata["basis"] == "jvm-source-import")
        .map(|e| {
            (
                ids[&e.source].1.into(),
                e.kind.clone(),
                format!("{}:{}", ids[&e.target].0, ids[&e.target].1),
            )
        })
        .collect()
}
fn triple(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}
#[test]
fn explicit_package_binding_constructor_and_instance_method_are_distinct() {
    let d = tempfile::tempdir().unwrap();
    let f = |k: &str, v: &str| std::fs::write(d.path().join(k), v).unwrap();
    f(
        "Left.kt",
        "package l\n\nclass Bar {\n  fun who(): Int = 1\n}\nfun utility(): Int = 2\n",
    );
    f(
        "Right.kt",
        "package r\n\nclass Bar {\n  fun who(): Int = 3\n}\n",
    );
    f(
        "Imported.java",
        "package j;\npublic class Imported {\n public int size(){return 1;}\n}\n",
    );
    f("Main.kt","package app\nimport l.Bar as Select\nimport l.utility as go\nimport j.Imported\nfun run() { Select().who(); go(); Imported().size() }\n");
    f(
        "Other.kt",
        "package app2\nimport r.Bar\nfun other(){ Bar().who() }\n",
    );
    let mut st = Store::memory().unwrap();
    let get = |st: &mut Store| {
        let s = run(st, d.path());
        (edges(&s, "Main.kt"), edges(&s, "Other.kt"))
    };
    let (left, right) = get(&mut st);
    for t in [
        triple("run", "calls", "Left.kt:who"),
        triple("run", "instantiates", "Left.kt:Bar"),
        triple("run", "calls", "Left.kt:utility"),
        triple("run", "instantiates", "Imported.java:Imported"),
        triple("run", "calls", "Imported.java:size"),
        triple("app", "imports", "Left.kt:Bar"),
    ] {
        assert!(left.contains(&t), "{t:?} missing in {left:?}");
    }
    assert!(right.contains(&triple("other", "calls", "Right.kt:who")));
    assert!(!left.iter().any(|e| e.2.starts_with("Right.kt:")));
    f(
        "Duplicate.kt",
        "package l\nclass Bar {\n  fun who(): Int = 4\n}\n",
    );
    let (duped, _) = get(&mut st);
    assert!(!duped
        .iter()
        .any(|e| e.2.ends_with(":Bar") || e.2.ends_with(":who")));
    std::fs::remove_file(d.path().join("Left.kt")).unwrap();
    let (after, _) = get(&mut st);
    assert!(after.contains(&triple("run", "calls", "Duplicate.kt:who")));
    assert!(!after.iter().any(|e| e.2.ends_with(":utility")));
}
#[test]
fn locals_overloads_and_nonconstructible_types_do_not_claim_dispatch() {
    let d = tempfile::tempdir().unwrap();
    let f = |k: &str, v: &str| std::fs::write(d.path().join(k), v).unwrap();
    f("A.kt","package lib\nclass Foo {\n fun show(): Int = 1\n fun show(x: Int): Int = x\n}\nclass Hidden private constructor() {\n fun leak(): Int = 0\n}\nprivate fun internalFn(): Int = 1\n");
    f("V.kt","package app\nimport lib.Foo\nimport lib.Hidden\nimport lib.internalFn\nfun go(){ Foo().show(); Hidden().leak(); internalFn() }\n");
    f(
        "S.kt",
        "package b\nimport lib.Foo\nfun local(Foo: Something){ Foo().show() }\n",
    );
    f(
        "Args.kt",
        "package c\nimport lib.Foo\nfun withArg(){ Foo(42).show() }\n",
    );
    let mut st = Store::memory().unwrap();
    let s = run(&mut st, d.path());
    for n in ["V.kt", "S.kt", "Args.kt"] {
        let got = edges(&s, n);
        assert!(!got.iter().any(|x| x.1 == "calls"), "{n}: {got:?}");
        if n != "V.kt" {
            assert!(!got.iter().any(|x| x.1 == "instantiates"));
        }
    }
    assert!(!edges(&s, "V.kt")
        .iter()
        .any(|e| e.1 == "instantiates" && e.2.ends_with(":Hidden")));
}

#[test]
fn nested_classes_and_instance_members_are_not_top_level_value_imports() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("Outer.java"),
        "package j;\nclass Outer {\n public class Inner { public void f() {} }\n}\n",
    )
    .unwrap();
    std::fs::write(
        d.path().join("Box.kt"),
        "package lib\nclass Box {\n fun member(): Int = 1\n}\n",
    )
    .unwrap();
    std::fs::write(d.path().join("Use.kt"),"package app\nimport j.Outer.Inner\nimport lib.Box.member\nfun run() { Inner().f(); member() }\n").unwrap();
    let mut store = Store::memory().unwrap();
    assert!(edges(&run(&mut store, d.path()), "Use.kt").is_empty());
}
