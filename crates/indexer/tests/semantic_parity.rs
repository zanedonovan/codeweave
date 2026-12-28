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
const SCRIPT_MODULE_BASIS: &str = "python-local-script-module";

fn python_script_fixture(root: &Path) {
    // Exact original extraction.test.ts L8764 fixture (non-package script).
    put(root, "pkg/foo.py", "widget = {\"n\": 1}\ndef helper():\n    return 1\n");
    put(root, "pkg/bar.py", "from foo import widget, helper\nregistry = [widget]\n");
}

fn script_module_hints(s: &Snapshot) -> Vec<&cg_core::Edge> {
    s.files.iter().flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == SCRIPT_MODULE_BASIS)
        .collect()
}

#[test]
fn python_unique_script_module_dependency_retains_unused_import() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    python_script_fixture(root);
    put(root, "spannercg.json", r#"{"include":["pkg/**/*.py"],"exclude":[]}"#);
    let mut store = Store::memory().unwrap();
    index(&mut store, root, "r", &Default::default()).unwrap();
    let snapshot = store.snapshot("r").unwrap().unwrap();
    let hints = script_module_hints(&snapshot);
    assert_eq!(hints.len(), 1);
    let edge = hints[0];
    assert_eq!((edge.source.as_str(), edge.target.as_str()),
        ("file:pkg/bar.py", "file:pkg/foo.py"));
    assert_eq!(edge.kind, "possible_module_source_target");
    assert_eq!(edge.provenance, "heuristic");
    assert_eq!((edge.line, edge.column), (Some(1), Some(0)));
    assert_eq!(edge.metadata, serde_json::json!({
        "basis": SCRIPT_MODULE_BASIS, "runtimeVerified":false
    }));
    let view = store.query(Some("r"), "node", &serde_json::json!({
        "file":"pkg/foo.py","symbols":true
    })).unwrap();
    assert_eq!(view["localDependentFiles"], serde_json::json!(["pkg/bar.py"]));
    let bar = snapshot.files.iter().find(|f| f.path == "pkg/bar.py").unwrap();
    assert!(!bar.edges.iter().any(|e| e.kind == "calls" ||
        (e.kind == "imports" && e.target == edge.target)));
    let cache = store.raw_cache("r").unwrap();
    let raw = &cache.iter().find(|(_, f)| f.path == "pkg/bar.py").unwrap().1;
    assert_eq!(bar.references, raw.references);
    assert!(!index(&mut store, root, "r", &Default::default()).unwrap().published);
}

#[test]
fn python_script_module_fallback_never_overrides_canonical_or_ambiguous_paths() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    python_script_fixture(root);
    let mut store = Store::memory().unwrap();
    let snapshot = |s: &mut Store| {
        index(s, root, "r", &Default::default()).unwrap();
        s.snapshot("r").unwrap().unwrap()
    };
    let base = snapshot(&mut store);
    assert_eq!(script_module_hints(&base).len(), 1);

    // Independent suffix competitor: do not infer a runtime search path.
    put(root, "other/foo.py", "widget = 2\ndef helper(): return 2\n");
    let ambiguous = snapshot(&mut store);
    assert!(script_module_hints(&ambiguous).is_empty());
    assert_eq!(ambiguous, snapshot(&mut Store::memory().unwrap()));
    fs::remove_file(root.join("other/foo.py")).unwrap();
    assert_eq!(base, snapshot(&mut store));

    // The existing conventional root wins; no local-script candidate remains.
    put(root, "foo.py", "widget = 3\ndef helper(): return 3\n");
    let canonical = snapshot(&mut store);
    assert!(script_module_hints(&canonical).is_empty());
    let bar = canonical.files.iter().find(|f| f.path == "pkg/bar.py").unwrap();
    assert!(bar.edges.iter().any(|e| e.kind == "imports" && e.target == "file:foo.py"));
    fs::remove_file(root.join("foo.py")).unwrap();
    assert_eq!(base, snapshot(&mut store));
}

#[test]
fn callback_value_rebinding_keeps_raw_evidence_and_respects_scope() {
    let dir = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    put(dir.path(), "a.ts", "export function handler() {}\n");
    put(dir.path(), "b.ts", "export function handler() {}\n");
    let src="import {handler} from './a';\nexport function wire(){subscribe(handler);}\nexport function shadow(handler:()=>void){subscribe(handler);}\n";
    put(dir.path(), "main.ts", src);
    let read = |s: &Snapshot| {
        let f = s.files.iter().find(|f| f.path == "main.ts").unwrap();
        let es: Vec<_> = f
            .edges
            .iter()
            .filter(|e| e.metadata["fnRef"] == true)
            .collect();
        assert_eq!(es.len(), 1);
        let e = es[0];
        assert_eq!(e.kind, "references");
        assert!(f.nodes.iter().any(|n| n.id == e.source && n.name == "wire"));
        assert!(f
            .references
            .iter()
            .any(|r| r.reference_kind == "function_ref"
                && r.reference_name == "handler"
                && r.line == 3));
        assert!(!f
            .references
            .iter()
            .any(|r| r.reference_kind == "function_ref"
                && r.reference_name == "handler"
                && r.line == 2));
        s.files
            .iter()
            .find(|g| g.nodes.iter().any(|n| n.id == e.target))
            .unwrap()
            .path
            .clone()
    };
    index(&mut store, dir.path(), "r", &Default::default()).unwrap();
    assert_eq!(read(&store.snapshot("r").unwrap().unwrap()), "a.ts");
    assert_eq!(
        store
            .raw_cache("r")
            .unwrap()
            .iter()
            .find(|(_, g)| g.path == "main.ts")
            .unwrap()
            .1
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref" && r.reference_name == "handler")
            .count(),
        2
    );
    put(dir.path(), "main.ts", &src.replace("'./a'", "'./b'"));
    index(&mut store, dir.path(), "r", &Default::default()).unwrap();
    assert_eq!(read(&store.snapshot("r").unwrap().unwrap()), "b.ts");
    put(dir.path(), "b.ts", "export function different() {}\n");
    index(&mut store, dir.path(), "r", &Default::default()).unwrap();
    let snap = store.snapshot("r").unwrap().unwrap();
    let f = snap.files.iter().find(|f| f.path == "main.ts").unwrap();
    assert!(!f.edges.iter().any(|e| e.metadata["fnRef"] == true));
    assert_eq!(
        f.references
            .iter()
            .filter(|r| r.reference_kind == "function_ref" && r.reference_name == "handler")
            .count(),
        2
    );
}
#[test]
fn pascal_constant_reads_are_scoped_ascii_case_insensitive_and_not_member_or_with_reads() {
    let d = tempdir().unwrap();
    let src="unit Demo;\ninterface\nconst MAX_ITEMS=5; lower=0;\nimplementation\nfunction Good: Integer;begin Good := max_items;end;\nfunction Bad(A:T): Integer;begin with A do Bad:=MAX_ITEMS;end;\nfunction Field(A:T): Integer;begin Field:=A.MAX_ITEMS;end;\nfunction Skip: Integer;begin Skip:=lower;end;\nend.\n";
    put(d.path(), "demo.pas", src);
    let mut st = Store::memory().unwrap();
    let facts = |st: &mut Store| {
        index(st, d.path(), "p", &Default::default()).unwrap();
        let s = st.snapshot("p").unwrap().unwrap();
        let f = &s.files[0];
        f.edges
            .iter()
            .filter(|e| e.metadata["valueRef"] == true)
            .map(|e| {
                (
                    f.nodes
                        .iter()
                        .find(|n| n.id == e.source)
                        .unwrap()
                        .name
                        .clone(),
                    f.nodes
                        .iter()
                        .find(|n| n.id == e.target)
                        .unwrap()
                        .name
                        .clone(),
                    e.line,
                    e.column,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        facts(&mut st),
        vec![(
            "Good".to_string(),
            "MAX_ITEMS".to_string(),
            Some(5),
            Some(37)
        )]
    );
    // One local declaration vetoes the name across the unit (the pinned reference policy).
    put(
        d.path(),
        "demo.pas",
        &src.replace(
            "function Skip: Integer;begin",
            "function Skip: Integer; const MAX_ITEMS=6; begin",
        ),
    );
    assert!(facts(&mut st).is_empty());
}
#[test]
fn callback_value_refuses_scip_at_either_endpoint_and_keeps_raw_for_recovery() {
    let dir = tempdir().unwrap();
    let input = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    put(dir.path(), "a.ts", "export function handler() {}\n");
    put(
        dir.path(),
        "b.ts",
        "import {handler} from './a';\nexport function wire(){subscribe(handler);}\n",
    );
    let overlay = input.path().join("input.scip");
    for name in [Some("a.ts"), Some("b.ts"), None] {
        let options = if let Some(path) = name {
            // Minimal synthetic SCIP Document with an admitted relative_path.
            let mut bytes = vec![0x12, 2 + path.len() as u8, 0x0a, path.len() as u8];
            bytes.extend(path.as_bytes());
            fs::write(&overlay, bytes).unwrap();
            cg_indexer::IndexOptions {
                scip: vec![overlay.clone()],
                no_scip_guard: true,
                ..Default::default()
            }
        } else {
            cg_indexer::IndexOptions {
                no_scip_guard: true,
                ..Default::default()
            }
        };
        index(&mut store, dir.path(), "r", &options).unwrap();
        let s = store.snapshot("r").unwrap().unwrap();
        let f = s.files.iter().find(|f| f.path == "b.ts").unwrap();
        assert_eq!(
            f.edges
                .iter()
                .filter(|e| e.metadata["fnRef"] == true)
                .count(),
            usize::from(name.is_none()),
            "{name:?}"
        );
        assert!(store.raw_cache("r").unwrap().iter().any(|(_, f)| f
            .references
            .iter()
            .any(|r| r.reference_kind == "function_ref")));
    }
}

mod java_imported_callback_cases {
    use super::*;
    use cg_indexer::IndexOptions;
    use sha2::{Digest, Sha256};
    const API: &str = "src/main/java/api/Handlers.java";
    const USE: &str = "src/main/java/app/Use.java";
    const OTHER: &str = "src/main/java/other/Handlers.java";
    const API_SOURCE: &str = include_str!("fixtures/java_imported_callbacks/Handlers.java");
    const USE_SOURCE: &str = include_str!("fixtures/java_imported_callbacks/Use.java");
    const OTHER_SOURCE: &str = include_str!("fixtures/java_imported_callbacks/Decoy.java");
    const POM: &str = include_str!("fixtures/java_imported_callbacks/pom.xml");

    fn seed(root: &Path) {
        for (path, body) in [
            (API, API_SOURCE),
            (USE, USE_SOURCE),
            (OTHER, OTHER_SOURCE),
            ("pom.xml", POM),
        ] {
            put(root, path, body);
        }
    }
    fn facts(s: &Snapshot) -> Vec<(String, String, String)> {
        let f = s.files.iter().find(|f| f.path == USE).unwrap();
        let mut rows: Vec<_> = f
            .edges
            .iter()
            .filter(|e| e.metadata["basis"] == "java-imported-static-callback")
            .map(|e| {
                assert_eq!(e.kind, "references");
                assert_eq!(e.provenance, "heuristic");
                assert_eq!(e.metadata["fnRef"], true);
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.metadata["classpathVerified"], false);
                let caller = f.nodes.iter().find(|n| n.id == e.source).unwrap();
                let target = s
                    .files
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .find(|n| n.id == e.target)
                    .unwrap();
                assert_eq!(caller.kind, "method");
                assert_eq!(target.kind, "method");
                (
                    caller.name.clone(),
                    target.file_path.clone(),
                    target.name.clone(),
                )
            })
            .collect();
        rows.sort();
        rows
    }
    fn expected(path: &str, wire: bool, assign: bool) -> Vec<(String, String, String)> {
        let mut rows = Vec::new();
        if assign {
            rows.push(("assign".into(), path.into(), "reset".into()));
        }
        if wire {
            rows.push(("wire".into(), path.into(), "onMessage".into()));
        }
        rows
    }
    fn check(
        db: &mut Store,
        root: &Path,
        options: &IndexOptions,
        want: &[(String, String, String)],
    ) -> cg_indexer::IndexReport {
        let result = index(db, root, "r", options).unwrap();
        let s = db.snapshot("r").unwrap().unwrap();
        assert_eq!(facts(&s), want);
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, root, "r", options).unwrap();
        assert_eq!(s, fresh.snapshot("r").unwrap().unwrap());
        result
    }
    #[test]
    fn java_imported_static_callbacks_keep_exact_refs_and_retarget_warm() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        seed(root);
        let mut db = Store::memory().unwrap();
        let options = IndexOptions::default();
        assert!(check(&mut db, root, &options, &expected(API, true, true)).published);
        assert!(!check(&mut db, root, &options, &expected(API, true, true)).published);
        put(root, "spannercg.json", r#"{"valueReferences":false}"#);
        assert!(check(&mut db, root, &options, &[]).published);
        assert!(!check(&mut db, root, &options, &[]).published);
        let disabled = db.snapshot("r").unwrap().unwrap();
        let f = disabled.files.iter().find(|f| f.path == USE).unwrap();
        assert_eq!(
            f.references
                .iter()
                .filter(|r| r.reference_kind == "function_ref"
                    && r.reference_name.starts_with("Handlers::"))
                .count(),
            2
        );
        put(root, "spannercg.json", r#"{"valueReferences":true}"#);
        assert!(check(&mut db, root, &options, &expected(API, true, true)).published);
        assert!(!check(&mut db, root, &options, &expected(API, true, true)).published);
        let snap = db.snapshot("r").unwrap().unwrap();
        let f = snap.files.iter().find(|f| f.path == USE).unwrap();
        assert!(f.source.is_none());
        let raw_files = db.raw_cache("r").unwrap();
        let raw = &raw_files.iter().find(|(_, f)| f.path == USE).unwrap().1;
        for (writer, spelling, line, col) in [
            ("wire", "Handlers::onMessage", 6, 37),
            ("assign", "Handlers::reset", 7, 44),
        ] {
            let from = f.nodes.iter().find(|n| n.name == writer).unwrap();
            let r = raw
                .references
                .iter()
                .find(|r| {
                    r.from_node_id == from.id
                        && r.reference_kind == "function_ref"
                        && r.reference_name == spelling
                })
                .unwrap();
            assert_eq!((r.line, r.column), (line, col));
            let e = f
                .edges
                .iter()
                .find(|e| {
                    e.metadata["basis"] == "java-imported-static-callback" && e.source == from.id
                })
                .unwrap();
            assert_eq!((e.line, e.column), (Some(line), Some(col)));
            assert_eq!(
                e.metadata["refKey"],
                format!("{:x}", Sha256::digest(serde_json::to_vec(r).unwrap()))
            );
            assert!(!f
                .references
                .iter()
                .any(|r| r.reference_kind == "function_ref"
                    && r.from_node_id == from.id
                    && r.reference_name == spelling));
            assert!(!f.edges.iter().any(|other| other.source == from.id
                && other.target == e.target
                && other.kind == "calls"));
        }
        put(
            root,
            USE,
            &USE_SOURCE.replace("import api.Handlers;", "import other.Handlers;"),
        );
        check(&mut db, root, &options, &expected(OTHER, true, true));
        fs::remove_file(root.join(OTHER)).unwrap();
        check(&mut db, root, &options, &[]);
        put(root, OTHER, OTHER_SOURCE);
        check(&mut db, root, &options, &expected(OTHER, true, true));
        put(root, USE, USE_SOURCE);
        check(&mut db, root, &options, &expected(API, true, true));
        fs::remove_file(root.join(API)).unwrap();
        check(&mut db, root, &options, &[]);
        put(root, API, API_SOURCE);
        check(&mut db, root, &options, &expected(API, true, true));
        // A separate project marker cannot authorize moving the imported provider
        // into another source-set boundary, even with unchanged declared FQN.
        fs::remove_file(root.join(API)).unwrap();
        put(root, &format!("module/{API}"), API_SOURCE);
        put(root, "module/pom.xml", POM);
        check(&mut db, root, &options, &[]);
        fs::remove_file(root.join(format!("module/{API}"))).unwrap();
        fs::remove_file(root.join("module/pom.xml")).unwrap();
        put(root, API, API_SOURCE);
        check(&mut db, root, &options, &expected(API, true, true));
    }

    #[test]
    fn java_imported_static_callbacks_refuse_unproved_context_and_provider() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        seed(root);
        let mut db = Store::memory().unwrap();
        let opts = IndexOptions::default();
        for (changed, wire, assign) in [
            (
                API_SOURCE.replace("public static void onMessage", "static void onMessage"),
                false,
                true,
            ),
            (
                API_SOURCE.replace("public static void reset", "public void reset"),
                true,
                false,
            ),
            (
                API_SOURCE.replace("onMessage(int", "onMessage(long"),
                false,
                true,
            ),
            (
                API_SOURCE
                    .replace("void onMessage(int", "int onMessage(int")
                    .replace("onMessage(int x) {}", "onMessage(int x) { return x; }"),
                false,
                true,
            ),
            (
                API_SOURCE.replace("void reset()", "void reset(int x)"),
                true,
                false,
            ),
            (
                API_SOURCE.replace(
                    "void reset() {}",
                    "void reset() {}\n    public static void onMessage(long x) {}",
                ),
                false,
                true,
            ),
            (
                API_SOURCE.replace("class Handlers {", "class Handlers extends Unknown {"),
                false,
                false,
            ),
            (
                API_SOURCE.replace("public final class Handlers", "final class Handlers"),
                false,
                false,
            ),
        ] {
            put(root, API, &changed);
            check(&mut db, root, &opts, &expected(API, wire, assign));
        }
        put(root, API, API_SOURCE);
        for (changed,wire,assign) in [
            (USE_SOURCE.replace("import api.Handlers;",""),false,false),
            (USE_SOURCE.replace("import api.Handlers;","import api.*;"),false,false),
            (USE_SOURCE.replace("import api.Handlers;","import api.Handlers;\nimport api.Handlers;"),false,false),
            (USE_SOURCE.replace("import java.util.function.IntConsumer;","import wrong.IntConsumer;"),false,true),
            (USE_SOURCE.replace("import java.util.function.IntConsumer;","import java.util.function.IntConsumer;\nimport wrong.Runnable;"),true,false),
            (USE_SOURCE.replace("public final class Use {","public final class Use {\n    interface Runnable { void run(); }"),false,false),
            (USE_SOURCE.replace("static void register(IntConsumer cb)","void register(IntConsumer cb)"),false,true),
            (USE_SOURCE.replace("static void register(IntConsumer cb) {}","static void register(IntConsumer cb) {}\n    static void register(Runnable cb) {}"),false,true),
            (USE_SOURCE.replace("void wire() { register(Handlers::onMessage); }","void wire() { if (true) { register(Handlers::onMessage); } }"),false,true),
            (USE_SOURCE.replace("Runnable cb = Handlers::reset;","Object cb = Handlers::reset;"),true,false),
            (USE_SOURCE.replace("public final class Use {","public final class Use {\n    Handlers Handlers;"),false,false),
            (USE_SOURCE.replace("public final class Use {","public final class Use extends Base {"),false,false),
        ] {
            put(root,USE,&changed);
            check(&mut db,root,&opts,&expected(API,wire,assign));
        }
        put(root, USE, USE_SOURCE);
        for extra in [
            format!("duplicate/{API}"),
            "src/main/java/app/Handlers.java".into(),
            "src/main/java/app/Runnable.java".into(),
            "src/main/java/app/IntConsumer.java".into(),
        ] {
            let (body, wire, assign) = if extra.starts_with("duplicate/") {
                (API_SOURCE.into(), false, false)
            } else if extra.ends_with("Handlers.java") {
                (
                    API_SOURCE.replace("package api;", "package app;"),
                    false,
                    false,
                )
            } else if extra.ends_with("Runnable.java") {
                (
                    "package app; public interface Runnable { void run(); }".into(),
                    true,
                    false,
                )
            } else {
                (
                    "package app; public interface IntConsumer { void accept(int x); }".into(),
                    false,
                    true,
                )
            };
            put(root, &extra, &body);
            check(&mut db, root, &opts, &expected(API, wire, assign));
            fs::remove_file(root.join(extra)).unwrap();
        }
        // A record can shadow a SAM or duplicate an imported FQN even though
        // ordinary Java graph extraction omits the record type.
        for (path, body, wire, assign) in [
            (
                "src/main/java/app/Runnable.java",
                "package app; record Runnable() {}",
                true,
                false,
            ),
            (
                "duplicate/src/main/java/api/Handlers.java",
                "package api; public record Handlers() {}",
                false,
                false,
            ),
            // Java processes this escape before comments; raw CST cannot prove
            // the apparent comment is lexically inert.
            (
                "src/main/java/app/Hidden.java",
                "package app;\n// \\u000a record Runnable() {}\n",
                false,
                false,
            ),
        ] {
            put(root, path, body);
            check(&mut db, root, &opts, &expected(API, wire, assign));
            fs::remove_file(root.join(path)).unwrap();
        }
        check(&mut db, root, &opts, &expected(API, true, true));
        let before = db.snapshot("r").unwrap().unwrap();
        let malformed = "duplicate/src/main/java/api/Handlers.java";
        put(root, malformed, "package api; public class Handlers {");
        // An admitted malformed unit either blocks this new proof or the
        // existing whole-index extraction boundary rejects publication.
        match index(&mut db, root, "r", &opts) {
            Ok(_) => assert!(facts(&db.snapshot("r").unwrap().unwrap()).is_empty()),
            Err(error) => {
                assert!(error.to_string().contains("snapshot unchanged"));
                assert_eq!(db.snapshot("r").unwrap().unwrap(), before);
            }
        }
        fs::remove_file(root.join(malformed)).unwrap();
        check(&mut db, root, &opts, &expected(API, true, true));
        let input = tempdir().unwrap();
        let overlay = input.path().join("input.scip");
        for covered in [API, USE] {
            let mut bytes = vec![0x12, 2 + covered.len() as u8, 0x0a, covered.len() as u8];
            bytes.extend(covered.as_bytes());
            fs::write(&overlay, bytes).unwrap();
            let opts = IndexOptions {
                scip: vec![overlay.clone()],
                no_scip_guard: true,
                ..Default::default()
            };
            check(&mut db, root, &opts, &[]);
            assert!(db.raw_cache("r").unwrap().iter().any(|(_, f)| f.path == USE
                && f.references
                    .iter()
                    .any(|r| r.reference_kind == "function_ref")));
        }
        check(
            &mut db,
            root,
            &IndexOptions {
                no_scip_guard: true,
                ..Default::default()
            },
            &expected(API, true, true),
        );
    }
}

#[path = "semantic_parity/lexical_member_callbacks.rs"]
mod lexical_member_callbacks;

#[test]
fn ruby_original_require_file_impact_and_sync() {
    // Exact pinned SpannerCG extraction.test.ts:5543 source fixture (MIT).
    let d = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    put(
        d.path(),
        "lib/app/fetcher.rb",
        "module App\n  class Fetcher\n    def fetch; end\n  end\nend\n",
    );
    put(
        d.path(),
        "lib/app/worker.rb",
        "require \"app/fetcher\"\n\nmodule App\n  class Worker; end\nend\n",
    );
    put(
        d.path(),
        "lib/app/boot.rb",
        "require_relative \"fetcher\"\n",
    );
    let dependent_paths = |st: &Store| {
        let snap = st.snapshot("p").unwrap().unwrap();
        let target = &snap
            .files
            .iter()
            .find(|f| f.path == "lib/app/fetcher.rb")
            .unwrap()
            .nodes
            .iter()
            .find(|n| n.kind == "file")
            .unwrap()
            .id;
        let mut paths = snap
            .files
            .iter()
            .filter(|f| {
                f.edges
                    .iter()
                    .any(|e| e.target == *target && e.kind == "imports")
            })
            .map(|f| f.path.clone())
            .collect::<Vec<_>>();
        paths.sort();
        paths
    };
    index(&mut store, d.path(), "p", &Default::default()).unwrap();
    assert_eq!(
        dependent_paths(&store),
        vec!["lib/app/boot.rb", "lib/app/worker.rb"]
    );
    put(d.path(), "other/app/fetcher.rb", "class Other; end\n");
    index(&mut store, d.path(), "p", &Default::default()).unwrap();
    assert_eq!(dependent_paths(&store), vec!["lib/app/boot.rb"]);
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, d.path(), "p", &Default::default()).unwrap();
    assert_eq!(dependent_paths(&store), dependent_paths(&fresh));
    fs::remove_file(d.path().join("other/app/fetcher.rb")).unwrap();
    index(&mut store, d.path(), "p", &Default::default()).unwrap();
    assert_eq!(
        dependent_paths(&store),
        vec!["lib/app/boot.rb", "lib/app/worker.rb"]
    );
}
