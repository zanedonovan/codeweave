//! Actual CLI controls for structural Python package-qualified functions.
#![cfg(unix)]
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::{tempdir, TempDir};

struct Project {
    _temp: TempDir,
    root: PathBuf,
    db: PathBuf,
}
impl Project {
    fn new() -> Self {
        let temp = tempdir().unwrap();
        let root = temp.path().join("repo");
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let db = temp.path().join("graph.sqlite");
        Self {
            _temp: temp,
            root,
            db,
        }
    }
    fn put(&self, path: &str, body: &str) {
        put(&self.root, path, body)
    }
    fn cmd(&self, repo: Option<&str>) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_codeweave"));
        c.arg("--db").arg(&self.db).env_remove("SPANNERCG_REPO");
        if let Some(repo) = repo {
            c.args(["--repo", repo]);
        }
        c
    }
    fn run_in(&self, repo: &str, args: &[&str]) -> Value {
        let out = self.cmd(Some(repo)).args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }
    fn run(&self, args: &[&str]) -> Value {
        self.run_in("proof", args)
    }
    fn index(&self) {
        self.run(&[
            "index",
            self.root.to_str().unwrap(),
            "--store-source",
            "--json",
        ]);
    }
    fn sync(&self) {
        self.run(&["sync", self.root.to_str().unwrap(), "--json"]);
    }
    fn node(&self, symbol: &str, extra: &[&str]) -> Value {
        let mut args = vec!["node", symbol, "--include-code", "--json"];
        args.extend_from_slice(extra);
        self.run(&args)
    }
}
fn put(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}
const PKG: &str = "def persist(value: int) -> int:\n    return value + 1  # PKG_BODY\n\ndef outer():\n    def nested():\n        return 3\n    return nested()\n\nclass Session:\n    def request(self):\n        return 4\n";
const OTHER: &str = "def persist(value: int) -> int:\n    return value + 2  # OTHER_BODY\n";
fn fixture() -> Project {
    let p = Project::new();
    for (path, body) in [
        ("pkg/__init__.py","# regular package\ndef package_helper():\n    return 1\n"),
        ("pkg/handlers.py",PKG),
        ("pkg/api.py","from .handlers import persist\n\ndef serve(value: int) -> int:\n    return persist(value)\n"),
        ("other/__init__.py","# separate package\n"),
        ("other/handlers.py",OTHER),
        ("other/api.py","from .handlers import persist\n\ndef other_serve(value: int) -> int:\n    return persist(value)\n"),
    ] { p.put(path,body); }
    p
}
fn expect_path(v: &Value, path: &str) {
    assert_eq!(v["nodes"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["nodes"][0]["filePath"], path, "{v}");
}
fn empty(v: Value) {
    assert_eq!(v["nodes"], json!([]), "{v}");
}

#[test]
fn exact_regular_package_function_preserves_graph_and_controls() {
    let p = fixture();
    for (path, body) in [
        ("app/__init__.py", "# regular enclosing package\n"),
        ("app/pkg/__init__.py", "# nested package\n"),
        ("app/pkg/handlers.py", OTHER),
        ("namespace/handlers.py", OTHER),
        (
            "src/packaged/__init__.py",
            "# package with unproved source root\n",
        ),
        ("src/packaged/handlers.py", OTHER),
    ] {
        p.put(path, body);
    }
    p.index();
    let n = p.node("pkg.handlers.persist", &[]);
    expect_path(&n, "pkg/handlers.py");
    assert_eq!(n["nodes"][0]["qualifiedName"], "persist");
    expect_path(
        &p.node(n["nodes"][0]["id"].as_str().unwrap(), &[]),
        "pkg/handlers.py",
    );
    assert!(n["nodes"][0]["code"]["text"]
        .as_str()
        .unwrap()
        .contains("PKG_BODY"));
    assert!(!n.to_string().contains("OTHER_BODY"));
    expect_path(&p.node("other.handlers.persist", &[]), "other/handlers.py");
    expect_path(
        &p.node("app.pkg.handlers.persist", &[]),
        "app/pkg/handlers.py",
    );
    for tool in ["callers", "impact"] {
        let v = p.run(&[tool, "pkg.handlers.persist", "--json"]);
        assert_eq!(v["root"]["filePath"], "pkg/handlers.py", "{v}");
        assert!(
            v["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|n| n["name"] == "serve" && n["filePath"] == "pkg/api.py"),
            "{v}"
        );
        assert!(!v.to_string().contains("other/api.py"), "{v}");
        assert!(
            v["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["kind"] == "calls"),
            "{v}"
        );
    }
    let v = p.run(&["callees", "pkg.api.serve", "--json"]);
    assert_eq!(v["root"]["filePath"], "pkg/api.py", "{v}");
    assert!(
        v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["name"] == "persist" && n["filePath"] == "pkg/handlers.py"),
        "{v}"
    );
    assert_eq!(p.node("persist", &[])["ambiguous"], true);
    expect_path(
        &p.node("persist", &["-f", "pkg/handlers.py"]),
        "pkg/handlers.py",
    );
    for q in [
        "missing.handlers.persist",
        "Pkg.handlers.persist",
        "handlers.pkg.persist",
        "namespace.handlers.persist",
        "packaged.handlers.persist",
        "src.packaged.handlers.persist",
        "pkg.handlers.nested",
        "pkg.handlers.request",
        "pkg.__init__.package_helper",
        ".pkg.handlers.persist",
        "pkg..handlers.persist",
    ] {
        empty(p.node(q, &[]));
    }
    expect_path(&p.node("Session.request", &[]), "pkg/handlers.py");
    expect_path(&p.node("outer.nested", &[]), "pkg/handlers.py");
    expect_path(
        &p.node("package_helper", &["-f", "pkg/__init__.py"]),
        "pkg/__init__.py",
    );
    empty(p.node("pkg.handlers.persist", &["-f", "other/handlers.py"]));
    expect_path(
        &p.node(
            "pkg.handlers.persist",
            &["-f", "pkg/handlers.py", "--line", "2"],
        ),
        "pkg/handlers.py",
    );
    empty(p.node(
        "pkg.handlers.persist",
        &["-f", "pkg/handlers.py", "--line", "6"],
    ));
    // Query-only change: library and actual CLI share the same held graph.
    let store = cg_core::Store::open_read_only(&p.db).unwrap();
    assert_eq!(
        store
            .query(
                Some("proof"),
                "node",
                &json!({"symbol":"pkg.handlers.persist","includeCode":true})
            )
            .unwrap(),
        n
    );
}

#[test]
fn exact_qname_precedence_and_no_silent_duplicate_selection() {
    let p = fixture();
    p.put("collision.py","class pkg:\n    class handlers:\n        def persist(self):\n            return 9  # EXACT_QNAME\n");
    p.index();
    let v = p.node("pkg.handlers.persist", &[]);
    expect_path(&v, "collision.py");
    assert_eq!(v["nodes"][0]["qualifiedName"], "pkg::handlers::persist");
    expect_path(
        &p.node("pkg.handlers.persist", &["-f", "collision.py"]),
        "collision.py",
    );
    expect_path(
        &p.node("pkg.handlers.persist", &["-f", "pkg/handlers.py"]),
        "pkg/handlers.py",
    );
    p.put(
        "pkg/handlers.py",
        "def persist():\n    return 1\n\ndef persist():\n    return 2\n",
    );
    p.sync();
    empty(p.node("pkg.handlers.persist", &["-f", "pkg/handlers.py"]));
    expect_path(
        &p.node(
            "pkg.handlers.persist",
            &["-f", "pkg/handlers.py", "--line", "4"],
        ),
        "pkg/handlers.py",
    );
}

#[test]
fn package_marker_competitors_and_repository_scope_retract_without_source_reads() {
    let p = fixture();
    p.put("namespace/handlers.py", OTHER);
    p.put("app/pkg/__init__.py", "# missing outer marker\n");
    p.put("app/pkg/handlers.py", OTHER);
    // Stubs are not ordinary native source by default. Explicitly admit them
    // for the competitor control, then verify the published file inventory.
    p.put("spannercg.json", r#"{"extensions":{"pyi":"python"}}"#);
    p.index();
    empty(p.node("app.pkg.handlers.persist", &[]));
    let held = p.node("pkg.handlers.persist", &[]);
    // The change is query-only: unindexed live marker removal cannot change a
    // pinned archive result; only a publication changes authority.
    fs::remove_file(p.root.join("pkg/__init__.py")).unwrap();
    assert_eq!(p.node("pkg.handlers.persist", &[]), held);
    p.sync();
    empty(p.node("pkg.handlers.persist", &[]));
    expect_path(
        &p.node("persist", &["-f", "pkg/handlers.py"]),
        "pkg/handlers.py",
    );
    p.put("pkg/__init__.py", "# restored regular package\n");
    p.sync();
    expect_path(&p.node("pkg.handlers.persist", &[]), "pkg/handlers.py");
    for competitor in [
        "pkg.py",
        "pkg/handlers/__init__.py",
        "pkg.pyi",
        "pkg/__init__.pyi",
        "pkg/handlers.pyi",
        "pkg/handlers/__init__.pyi",
    ] {
        p.put(competitor, "# competing module/package or admitted stub\n");
        p.sync();
        let files = p.run(&["files", "--format", "flat", "--no-metadata", "--json"]);
        assert!(
            files["files"]
                .as_array()
                .unwrap()
                .contains(&json!(competitor)),
            "{files}"
        );
        empty(p.node("pkg.handlers.persist", &[]));
        fs::remove_file(p.root.join(competitor)).unwrap();
        p.sync();
        expect_path(&p.node("pkg.handlers.persist", &[]), "pkg/handlers.py");
    }
    let peer = p._temp.path().join("peer");
    put(
        &peer,
        "namespace/__init__.py",
        "# regular package only in peer\n",
    );
    put(&peer, "namespace/handlers.py", OTHER);
    p.run_in("peer", &["index", peer.to_str().unwrap(), "--json"]);
    empty(p.node("namespace.handlers.persist", &[]));
    expect_path(
        &p.run_in("peer", &["node", "namespace.handlers.persist", "--json"]),
        "namespace/handlers.py",
    );
    let out: Output = p
        .cmd(None)
        .args(["node", "namespace.handlers.persist", "--json"])
        .output()
        .unwrap();
    assert!(!out.status.success() && out.stdout.is_empty());
}
