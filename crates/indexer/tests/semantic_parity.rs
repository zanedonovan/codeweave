use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn links(s: &Snapshot, from_file: &str, from: &str, kind: &str) -> Vec<(String, String)> {
    let f = s.files.iter().find(|f| f.path == from_file).unwrap();
    let start = f.nodes.iter().find(|n| n.qualified_name == from).unwrap();
    let mut result = s
        .files
        .iter()
        .flat_map(|x| &x.edges)
        .filter(|e| e.source == start.id && e.kind == kind)
        .filter_map(|e| {
            s.files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
        })
        .map(|n| (n.file_path.clone(), n.qualified_name.clone()))
        .collect::<Vec<_>>();
    result.sort();
    result.dedup();
    result
}
#[test]
fn python_absolute_relative_submodule_bindings_do_not_guess() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    for (f,s) in [("pkg/__init__.py",""),("pkg/util.py","def work(): return 1\n"),("other/util.py","def work(): return 0\n"),
  ("pkg/local.py","from . import util as mod\n\ndef job(): return mod.work()\n"),("main.py","from pkg import util as mod\nimport os\n\ndef job(): return mod.work()\n\ndef external(): return os.getcwd()\n\ndef from_parameter(mod): return mod.work()\n\ndef reassigned():\n    mod = other()\n    return mod.work()\n\ndef later():\n    mod.work()\n    mod = other()\n")] {put(d.path(),f,s)}
    index(&mut st, d.path(), "p", &Default::default()).unwrap();
    let s = st.snapshot("p").unwrap().unwrap();
    for f in ["pkg/local.py", "main.py"] {
        assert_eq!(
            links(&s, f, "job", "calls"),
            vec![("pkg/util.py".into(), "work".into())]
        );
    }
    assert!(links(&s, "main.py", "external", "calls").is_empty());
    for fn_name in ["from_parameter", "reassigned", "later"] {
        assert!(
            links(&s, "main.py", fn_name, "calls").is_empty(),
            "{fn_name}"
        );
    }
    put(d.path(), "pkg/__init__.py", "util = unknown()\n");
    index(&mut st, d.path(), "p", &Default::default()).unwrap();
    assert!(links(
        &st.snapshot("p").unwrap().unwrap(),
        "main.py",
        "job",
        "calls"
    )
    .is_empty());
}
#[test]
fn receiver_ownership_is_directory_and_package_unique_on_sync() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    for (f, s) in [
        (
            "box.go",
            "/*\npackage wrong\n*/\npackage box\ntype Stack[T any] struct {}\n",
        ),
        (
            "method.go",
            "package box\nfunc (s *Stack[T]) Push(t T) {}\n",
        ),
        ("other/box.go", "package box\ntype Stack[T any] struct {}\n"),
        (
            "different.go",
            "package external\ntype Stack[T any] struct {}\n",
        ),
    ] {
        put(d.path(), f, s)
    }
    index(&mut st, d.path(), "g", &Default::default()).unwrap();
    let s = st.snapshot("g").unwrap().unwrap();
    assert_eq!(
        links(&s, "box.go", "Stack", "contains"),
        vec![("method.go".into(), "Stack::Push".into())]
    );
    for f in ["other/box.go", "different.go"] {
        assert!(links(&s, f, "Stack", "contains").is_empty());
    }
    put(
        d.path(),
        "box_os.go",
        "package box\ntype Stack[T any] struct {}\n",
    );
    index(&mut st, d.path(), "g", &Default::default()).unwrap();
    assert!(links(
        &st.snapshot("g").unwrap().unwrap(),
        "box.go",
        "Stack",
        "contains"
    )
    .is_empty());
}
#[test]
fn qualified_free_function_not_just_trailing_name() {
    let d = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    put(d.path(),"app.cpp","namespace app { int first(){return 1;} }\nnamespace other { int first(){return 2;} }\nint run(){return app::first();}\nint unknown(){return nowhere::first();}\n");
    index(&mut s, d.path(), "cpp", &Default::default()).unwrap();
    let graph = s.snapshot("cpp").unwrap().unwrap();
    assert_eq!(
        links(&graph, "app.cpp", "run", "calls"),
        vec![("app.cpp".into(), "app::first".into())]
    );
    assert!(links(&graph, "app.cpp", "unknown", "calls").is_empty());
}

#[test]
fn python_imported_module_and_member_are_distinct_and_external_modules_do_not_fall_through() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    std::fs::create_dir_all(root.join("pkg")).unwrap();
    for (p, s) in [
        (
            "pkg/app.py",
            "from .view import view\nimport pkg.other as use\nimport absent\ndef absent(): pass\nfrom mirror import mirror\n",
        ),
        ("pkg/view.py", "def view(): pass\n"),
        ("pkg/other.py", "# other\n"),
        ("view.py", "def view(): pass\n"),
        ("mirror.py", "def mirror(): pass\n"),
    ] {
        std::fs::write(root.join(p), s).unwrap();
    }
    let mut st = cg_core::Store::memory().unwrap();
    let get = |st: &mut cg_core::Store| {
        cg_indexer::index(st, root, "r", &Default::default()).unwrap();
        let snap = st.snapshot("r").unwrap().unwrap();
        let ids = snap
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect::<std::collections::BTreeMap<_, _>>();
        let f = snap.files.iter().find(|f| f.path == "pkg/app.py").unwrap();
        let mut result = f
            .edges
            .iter()
            .filter(|e| e.kind == "imports")
            .map(|e| {
                (
                    e.line.unwrap(),
                    ids[&e.target].file_path.clone(),
                    ids[&e.target].kind.clone(),
                )
            })
            .collect::<Vec<_>>();
        result.sort();
        result
    };
    assert_eq!(
        get(&mut st),
        [
            (1, "pkg/view.py".into(), "file".into()),
            (1, "pkg/view.py".into(), "function".into()),
            (2, "pkg/other.py".into(), "file".into()),
            (5, "mirror.py".into(), "file".into()),
            (5, "mirror.py".into(), "function".into())
        ]
    );
    std::fs::create_dir_all(root.join("pkg/other")).unwrap();
    std::fs::write(root.join("pkg/other/__init__.py"), "# ambiguous\n").unwrap();
    assert_eq!(get(&mut st).len(), 4);
    std::fs::remove_file(root.join("pkg/view.py")).unwrap();
    std::fs::remove_file(root.join("mirror.py")).unwrap();
    assert!(get(&mut st).is_empty());
}
