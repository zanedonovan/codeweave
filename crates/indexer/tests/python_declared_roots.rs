//! Explicit flat-module packaging source paths, not Python runtime lookup.
#![cfg(unix)]
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{index, index_with_provenance, IndexOptions};
use serde_json::json;
use std::{fs, path::Path};

const MANIFEST: &str = "[build-system]\nrequires = [\"setuptools>=61\"]\nbuild-backend = \"setuptools.build_meta\"\n\n[project]\nname = \"declared-source-root-control\"\nversion = \"0.1.0\"\n\n[tool.setuptools]\npackage-dir = {\"\" = \"pkg\"}\npy-modules = [\"foo\", \"bar\"]\n";
const BAR: &str = "from foo import widget, helper\nregistry = [widget]\n";
const FOO: &str = "widget = {\"n\": 1}\n\ndef helper():\n    return 1\n";
const DECOY: &str = "widget = {\"n\": 999}\n\ndef helper():\n    return 999\n";
const BASIS: &str = "python-explicit-setuptools-py-module";
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    put(root, "pkg/bar.py", BAR);
    put(root, "pkg/foo.py", FOO);
    put(root, "other/foo.py", DECOY);
}
fn snapshot(db: &mut Store, root: &Path) -> Snapshot {
    index(db, root, "r", &Default::default()).unwrap();
    db.snapshot("r").unwrap().unwrap()
}
fn hints(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .collect()
}
fn assert_hint(s: &Snapshot) {
    let edges = hints(s);
    assert_eq!(
        edges.len(),
        1,
        "declared packaging source observation: {edges:?}"
    );
    let e = edges[0];
    assert_eq!(e.source, "file:pkg/bar.py");
    assert_eq!(e.target, "file:pkg/foo.py");
    assert_eq!((e.line, e.column), (Some(1), Some(0)));
    assert_eq!(e.kind, "possible_module_source_target");
    assert_eq!(e.provenance, "heuristic");
    assert_eq!(
        e.metadata,
        json!({"basis":BASIS,"runtimeVerified":false,"packagingDeclared":true})
    );
}
#[test]
fn python_declared_module_source_hint_is_exact_and_config_only_warm_fresh() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let before_report = index(&mut st, root, "r", &Default::default()).unwrap();
    let before = st.snapshot("r").unwrap().unwrap();
    let raw = st.raw_cache("r").unwrap();
    assert!(hints(&before).is_empty());
    put(root, "pyproject.toml", MANIFEST);
    let after_report = index(&mut st, root, "r", &Default::default()).unwrap();
    let after = st.snapshot("r").unwrap().unwrap();
    assert_hint(&after);
    assert_ne!(before.revision, after.revision);
    assert_eq!(after_report.extracted, 0);
    assert_eq!(after_report.reused, 3);
    assert_eq!(
        after_report.unresolved_references,
        before_report.unresolved_references
    );
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    for (a, b) in after.files.iter().zip(&before.files) {
        assert_eq!(a.path, b.path);
        assert_eq!(a.nodes, b.nodes);
        assert_eq!(a.references, b.references);
        assert!(a.source.is_none());
        assert_eq!(
            a.edges
                .iter()
                .filter(|e| e.metadata["basis"] != BASIS)
                .collect::<Vec<_>>(),
            b.edges.iter().collect::<Vec<_>>()
        );
    }
    let bar = after.files.iter().find(|f| f.path == "pkg/bar.py").unwrap();
    for (name, col) in [("foo", 0), ("widget", 16), ("helper", 24)] {
        let sites: Vec<_> = bar
            .references
            .iter()
            .filter(|r| {
                r.reference_kind == "imports"
                    && r.reference_name == name
                    && r.line == 1
                    && r.column == col
            })
            .collect();
        assert_eq!(sites.len(), 1, "{name}");
        assert!(sites[0].candidates.is_empty());
    }
    let result = st
        .query(
            Some("r"),
            "node",
            &json!({"file":"pkg/foo.py","symbols":true}),
        )
        .unwrap();
    assert_eq!(result["localDependentFiles"], json!(["pkg/bar.py"]));
    assert_eq!(snapshot(&mut Store::memory().unwrap(), root), after);
    let noop = index(&mut st, root, "r", &Default::default()).unwrap();
    assert!(!noop.published);
    fs::remove_file(root.join("pyproject.toml")).unwrap();
    assert_eq!(snapshot(&mut st, root), before);
    put(root, "pyproject.toml", MANIFEST);
    assert_eq!(snapshot(&mut st, root), after);
}
#[test]
fn python_declared_source_root_refuses_admitted_conflict_or_omission() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    put(root, "pyproject.toml", MANIFEST);
    let mut st = Store::memory().unwrap();
    let base = snapshot(&mut st, root);
    assert_hint(&base);
    for (p, body) in [
        ("foo.py", DECOY),
        ("src/foo.py", DECOY),
        ("pkg/foo.pyi", "widget: int\n"),
        ("pkg/foo/__init__.py", "widget=999\n"),
        ("setup.py", "pass\n"),
        ("setup.cfg", "[metadata]\nname=other\n"),
        (
            "pkg/pyproject.toml",
            "[project]\nname='other'\nversion='1'\n",
        ),
    ] {
        put(root, p, body);
        let absent = snapshot(&mut st, root);
        assert!(hints(&absent).is_empty(), "{p}");
        if p.ends_with(".pyi") {
            // No new .pyi extractor or admitted source was introduced.
            assert!(!absent.files.iter().any(|f| f.path == p));
        }
        assert_eq!(absent, snapshot(&mut Store::memory().unwrap(), root));
        fs::remove_file(root.join(p)).unwrap();
        assert_eq!(snapshot(&mut st, root), base);
    }
    // A recognized same-directory stub marker also vetoes when ignored;
    // no body or ignored-path source is admitted to furnish that decision.
    put(root, ".gitignore", "pkg/foo.pyi\n");
    put(root, "pkg/foo.pyi", "widget: int\n");
    let ignored_stub = snapshot(&mut st, root);
    assert!(hints(&ignored_stub).is_empty());
    assert!(!ignored_stub.files.iter().any(|f| f.path == "pkg/foo.pyi"));
    assert_eq!(ignored_stub, snapshot(&mut Store::memory().unwrap(), root));
    fs::remove_file(root.join("pkg/foo.pyi")).unwrap();
    fs::remove_file(root.join(".gitignore")).unwrap();
    assert_eq!(snapshot(&mut st, root), base);
    // Portable case-only conflict without requiring two same-case-normalized
    // files to coexist on a case-insensitive filesystem.
    put(root, "src/Foo.py", DECOY);
    assert!(hints(&snapshot(&mut st, root)).is_empty());
    fs::remove_file(root.join("src/Foo.py")).unwrap();
    for ignored in ["pkg/foo.py", "pyproject.toml"] {
        put(root, ".gitignore", &format!("{ignored}\n"));
        assert!(hints(&snapshot(&mut st, root)).is_empty(), "{ignored}");
        fs::remove_file(root.join(".gitignore")).unwrap();
        assert_eq!(snapshot(&mut st, root), base);
    }
    fs::remove_file(root.join("pkg/foo.py")).unwrap();
    assert!(hints(&snapshot(&mut st, root)).is_empty());
    std::os::unix::fs::symlink("../other/foo.py", root.join("pkg/foo.py")).unwrap();
    assert!(hints(&snapshot(&mut st, root)).is_empty());
    fs::remove_file(root.join("pkg/foo.py")).unwrap();
    fs::hard_link(root.join("other/foo.py"), root.join("pkg/foo.py")).unwrap();
    assert!(hints(&snapshot(&mut st, root)).is_empty());
    fs::remove_file(root.join("pkg/foo.py")).unwrap();
    put(root, "pkg/foo.py", FOO);
    assert_eq!(snapshot(&mut st, root), base);
    // The declaration must list both literal top-level modules at the exact
    // path; an unknown package-dir map does not redirect by basename.
    for invalid in [
        MANIFEST.replace("\"pkg\"", "\"other\""),
        MANIFEST.replace("\"foo\", \"bar\"", "\"foo\", \"foo\""),
        MANIFEST.replace("\"pkg\"", "\"../pkg\""),
        MANIFEST.replace("\"setuptools.build_meta\"", "\"custom.backend\""),
    ] {
        put(root, "pyproject.toml", &invalid);
        assert!(hints(&snapshot(&mut st, root)).is_empty(), "{invalid}");
    }
    put(root, "pyproject.toml", MANIFEST);
    for unsupported in [
        "from foo import *\n",
        "def f():\n    from foo import widget\n",
        "from .foo import widget\n",
    ] {
        put(root, "pkg/bar.py", unsupported);
        assert!(hints(&snapshot(&mut st, root)).is_empty(), "{unsupported}");
    }
    put(root, "pkg/bar.py", BAR);
    assert_eq!(snapshot(&mut st, root), base);
}
#[test]
fn python_declared_source_root_refuses_changed_captured_inputs_and_scip() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Index {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed(&root);
    put(&root, "pyproject.toml", MANIFEST);
    let mut st = Store::memory().unwrap();
    let base = snapshot(&mut st, &root);
    assert_hint(&base);
    for (path, changed, original) in [
        (
            "pyproject.toml",
            MANIFEST.replace("\"pkg\"", "\"other\""),
            MANIFEST,
        ),
        ("pkg/foo.py", FOO.replace("return 1", "return 2"), FOO),
    ] {
        let error = index_with_provenance(&mut st, &root, None, "r", &Default::default(), || {
            put(&root, path, &changed);
            Ok(json!({"origin":"worktree","immutable":false}))
        })
        .unwrap_err();
        assert!(
            error.to_string().contains("Python packaging declaration"),
            "{error}"
        );
        assert_eq!(st.snapshot("r").unwrap().unwrap(), base);
        put(&root, path, original);
        assert_eq!(snapshot(&mut st, &root), base);
    }
    let artifact = t.path().join("synthetic.scip");
    for (path, body) in [("pkg/bar.py", BAR), ("pkg/foo.py", FOO)] {
        let mut st = Store::memory().unwrap();
        assert_hint(&snapshot(&mut st, &root));
        fs::write(
            &artifact,
            Index {
                docs: vec![Doc {
                    path: path.into(),
                    text: body.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                scip: vec![artifact.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            hints(&st.snapshot("r").unwrap().unwrap()).is_empty(),
            "{path}"
        );
    }
}
