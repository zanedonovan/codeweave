//! Exact admitted CFScript named-import navigation, not a CF runtime proof.
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::index;
use serde_json::json;
use std::{fs, path::Path};

const IMPORT: &str = "import svc.UserService;\n";
const CALLER: &str = "component {\n  function bare() {\n    var svc = new UserService();\n    return svc.save(1);\n  }\n  function typed(required UserService svc) {\n    return svc.save(2);\n  }\n}\n";
const SERVICE: &str = "component {\n  public function save(any item) { return item; }\n}\n";
const BASIS: &str = "cfml-named-import-receiver";

fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    put(root, "handlers/Imported.cfc", &format!("{IMPORT}{CALLER}"));
    put(root, "svc/UserService.cfc", SERVICE);
    put(root, "svc/OrderService.cfc", SERVICE);
}
fn snap(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn links(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .collect()
}
fn assert_exact(st: &Store, s: &Snapshot) {
    let raw = st.raw_cache("r").unwrap();
    let caller = &raw
        .iter()
        .find(|(_, f)| f.path == "handlers/Imported.cfc")
        .unwrap()
        .1;
    let dst = s
        .files
        .iter()
        .find(|f| f.path == "svc/UserService.cfc")
        .unwrap();
    let target = dst
        .nodes
        .iter()
        .find(|n| n.name == "save" && n.kind == "method")
        .unwrap();
    let imports = caller
        .nodes
        .iter()
        .filter(|n| n.kind == "import")
        .collect::<Vec<_>>();
    assert_eq!(
        (
            imports.len(),
            imports[0].name.as_str(),
            imports[0].start_line
        ),
        (1, "svc.UserService", 1)
    );
    let es = links(s);
    assert_eq!(es.len(), 2);
    for (name, line) in [("bare", 5), ("typed", 8)] {
        let owner = caller
            .nodes
            .iter()
            .find(|n| n.name == name && n.kind == "method")
            .unwrap();
        let refs = caller
            .references
            .iter()
            .filter(|r| r.from_node_id == owner.id && r.reference_name == "svc.save")
            .collect::<Vec<_>>();
        let [r] = refs.as_slice() else {
            panic!("expected one raw receiver: {refs:?}")
        };
        assert_eq!(
            (r.reference_kind.as_str(), r.line, r.column),
            ("calls", line, 11)
        );
        assert_eq!(r.candidates, ["cfml-imported-component:svc.UserService"]);
        assert!(r.scip_symbol.is_none());
        let e = es.iter().find(|e| e.source == owner.id).unwrap();
        assert_eq!(
            (
                &e.target,
                e.kind.as_str(),
                e.provenance.as_str(),
                e.line,
                e.column
            ),
            (&target.id, "calls", "heuristic", Some(line), Some(11))
        );
        assert_eq!(e.metadata, json!({"basis":BASIS,"runtimeVerified":false}));
    }
    let impact = st
        .query(
            Some("r"),
            "impact",
            &json!({"symbol":"save","file":"svc/UserService.cfc","depth":1}),
        )
        .unwrap();
    assert!(impact["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "bare"));
}

#[test]
fn cfml_named_import_exact_receiver_and_warm_fresh() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), base);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
    put(root, "handlers/Imported.cfc", CALLER);
    let absent = snap(&mut st, root);
    assert!(links(&absent).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
    put(root, "handlers/Imported.cfc", &format!("{IMPORT}{CALLER}"));
    assert_eq!(snap(&mut st, root), base);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
}

#[test]
fn cfml_named_import_ambiguity_and_missing_authority() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base);
    for prefix in [
        "import svc.*;\n",
        "import svc.UserService;\nimport other.UserService;\n",
        "import svc.UserService;\nimport svc.UserService;\n",
        "import svc.OrderService;\n",
    ] {
        put(root, "handlers/Imported.cfc", &format!("{prefix}{CALLER}"));
        assert!(links(&snap(&mut st, root)).is_empty(), "{prefix}");
    }
    put(root, "handlers/Imported.cfc", &format!("{IMPORT}{CALLER}"));
    for path in ["handlers/UserService.cfc", "handlers/svc/UserService.cfc"] {
        put(root, path, SERVICE);
        let s = snap(&mut st, root);
        assert!(links(&s).is_empty(), "{path}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), s);
        fs::remove_file(root.join(path)).unwrap();
    }
    for body in [
        "component { private function save(any item){ return item; } }",
        "component { package function save(any item){ return item; } }",
        "component { function save(any item){return item;} function SAVE(any item){return item;} }",
        "component { function different(any item){ return item; } }",
    ] {
        put(root, "svc/UserService.cfc", body);
        assert!(links(&snap(&mut st, root)).is_empty(), "{body}");
    }
    fs::remove_file(root.join("svc/UserService.cfc")).unwrap();
    assert!(links(&snap(&mut st, root)).is_empty());
    put(root, "svc/UserService.cfc", SERVICE);
    let s = snap(&mut st, root);
    assert_exact(&st, &s);
}

#[test]
fn cfml_named_import_preserves_existing_local_and_qualified_receivers() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    put(root, "handlers/LocalService.cfc", SERVICE);
    put(
        root,
        "handlers/Local.cfc",
        &CALLER.replace("UserService", "LocalService"),
    );
    put(
        root,
        "handlers/Dotted.cfc",
        &CALLER.replace("UserService", "svc.UserService"),
    );
    put(root, "handlers/NoImport.cfc", CALLER);
    let mut st = Store::memory().unwrap();
    let s = snap(&mut st, root);
    assert_exact(&st, &s);
    for (path, count) in [
        ("handlers/Local.cfc", 2),
        ("handlers/Dotted.cfc", 2),
        ("handlers/NoImport.cfc", 0),
    ] {
        let f = s.files.iter().find(|f| f.path == path).unwrap();
        assert_eq!(
            f.edges
                .iter()
                .filter(|e| e.kind == "calls" && e.metadata["basis"] == "cfml-declared-receiver")
                .count(),
            count,
            "{path}"
        );
    }
}
