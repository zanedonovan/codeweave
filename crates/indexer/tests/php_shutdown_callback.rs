//! Source-anchored shutdown callback values, not PHP invocation or runtime proof.
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const MAIN: &str = "<?php\nrequire_once(__DIR__ . '/handlers.php');\nfunction wire_shutdown(): void {\n    /* 🧪 */ register_shutdown_function('shutdown_fixture_cleanup');\n}\nfunction label($name) { return $name; }\nfunction control() { return label('shutdown_fixture_cleanup'); }\n";
const TARGET: &str = "<?php\nfunction shutdown_fixture_cleanup(): void {}\n";
const DECOY: &str = "<?php\nfunction unrelated_shutdown(): void {}\n";
const BASIS: &str = "php-dir-literal-shutdown-callback";
const SORT_BASIS: &str = "php-dir-literal-usort-callback";

fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    put(root, "app/main.php", MAIN);
    put(root, "app/handlers.php", TARGET);
    put(root, "handlers.php", DECOY);
}
fn snap(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn values<'a>(s: &'a Snapshot, basis: &str) -> Vec<&'a Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == basis)
        .collect()
}
fn assert_import(s: &Snapshot) {
    let imports = values(s, "php-dir-literal");
    let [e] = imports.as_slice() else {
        panic!("expected exactly one anchored file import: {imports:?}");
    };
    assert_eq!(
        (e.source.as_str(), e.target.as_str(), e.kind.as_str(), e.line, e.column),
        ("file:app/main.php", "file:app/handlers.php", "imports", Some(2), Some(0))
    );
    assert_eq!(e.metadata, json!({"basis":"php-dir-literal","runtimeVerified":false}));
}
fn assert_exact(st: &Store, s: &Snapshot) {
    assert_import(s);
    let raw = st.raw_cache("r").unwrap();
    let raw = &raw.iter().find(|(_, f)| f.path == "app/main.php").unwrap().1;
    let published = s.files.iter().find(|f| f.path == "app/main.php").unwrap();
    let target_file = s.files.iter().find(|f| f.path == "app/handlers.php").unwrap();
    let owner = raw.nodes.iter().find(|n| n.name == "wire_shutdown" && n.kind == "function").unwrap();
    let provider = target_file.nodes.iter().find(|n| n.name == "shutdown_fixture_cleanup" && n.kind == "function").unwrap();
    let refs = raw.references.iter().filter(|r| r.reference_kind == "function_ref").collect::<Vec<_>>();
    let [r] = refs.as_slice() else {
        panic!("expected exactly one raw shutdown callback: {refs:?}");
    };
    let line = MAIN.lines().nth(3).unwrap();
    let byte = line.find("'shutdown_fixture_cleanup'").unwrap();
    let col = line[..byte].encode_utf16().count() as u32;
    assert_ne!(byte, col as usize);
    assert_eq!((&r.from_node_id, r.reference_name.as_str(), r.line, r.column),
        (&owner.id, "shutdown_fixture_cleanup", 4, col));
    assert!(r.candidates.is_empty() && r.scip_symbol.is_none());
    assert_eq!(cg_extract::extract("app/main.php", MAIN, "php").unwrap().references, raw.references);
    let es = values(s, BASIS);
    let [e] = es.as_slice() else { panic!("missing exact shutdown value: {es:?}") };
    assert_eq!((&e.source, &e.target, e.kind.as_str(), e.provenance.as_str(), e.line, e.column),
        (&owner.id, &provider.id, "references", "heuristic", Some(4), Some(col)));
    let key = format!("{:x}", Sha256::digest(serde_json::to_vec(*r).unwrap()));
    assert_eq!(e.metadata, json!({"basis":BASIS,"fnRef":true,"refKey":key,"runtimeVerified":false}));
    assert!(!published.references.contains(*r));
    let incoming = s.files.iter().flat_map(|f| &f.edges)
        .filter(|e| e.target == provider.id && e.kind != "contains").collect::<Vec<_>>();
    assert_eq!(incoming, [*e], "no invocation, decoy or non-HOF relation");
    assert!(s.files.iter().all(|f| f.source.is_none()));
    let impact = st.query(Some("r"), "impact", &json!({"symbol":"shutdown_fixture_cleanup","file":"app/handlers.php","depth":1})).unwrap();
    assert!(impact["nodes"].as_array().unwrap().iter().any(|n| n["name"] == "wire_shutdown"));
}

#[test]
fn php_shutdown_callback_exact_raw_value_and_warm_fresh() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path(); seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), base);
    assert!(!index(&mut st, root, "r", &Default::default()).unwrap().published);
    let raw = st.raw_cache("r").unwrap();
    put(root, "spannercg.json", r#"{"valueReferences":false}"#);
    let absent = snap(&mut st, root);
    assert_import(&absent);
    assert!(values(&absent, BASIS).is_empty());
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    let f = absent.files.iter().find(|f| f.path == "app/main.php").unwrap();
    assert!(f.references.iter().any(|r| r.reference_kind == "function_ref" && r.reference_name == "shutdown_fixture_cleanup"));
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), base);
}

#[test]
fn php_shutdown_callback_refuses_unproved_load_and_registration() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path(); seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base);
    let require = "require_once(__DIR__ . '/handlers.php');";
    let call = "register_shutdown_function('shutdown_fixture_cleanup');";
    for bad in [
        MAIN.replace(require, "include(__DIR__ . '/handlers.php');"),
        MAIN.replace(require, ""),
        MAIN.replace(require, &format!("if (true) {require}")),
        MAIN.replace(require, &format!("{require}\n{require}")),
        MAIN.replace(require, "require_once('/handlers.php');"),
        MAIN.replace(require, "") + require,
        MAIN.replace(call, "label('shutdown_fixture_cleanup');"),
        MAIN.replace(call, "if (true) register_shutdown_function('shutdown_fixture_cleanup');"),
        MAIN.replace(call, "label('earlier'); register_shutdown_function('shutdown_fixture_cleanup');"),
        MAIN.replace(call, "register_shutdown_function('shutdown_fixture_cleanup', 1);"),
        MAIN.replace(call, "register_shutdown_function(callback: 'shutdown_fixture_cleanup');"),
        MAIN.replace(call, "register_shutdown_function($callback);"),
        MAIN.replace(call, "register_shutdown_function(' shutdown_fixture_cleanup ');"),
        MAIN.replace("wire_shutdown(): void", "wire_shutdown($unexpected): void"),
        MAIN.replace("wire_shutdown(): void", "wire_shutdown()"),
    ] {
        assert_ne!(bad, MAIN);
        put(root, "app/main.php", &bad);
        let absent = snap(&mut st, root);
        assert!(values(&absent, BASIS).is_empty(), "{bad}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
        put(root, "app/main.php", MAIN);
        assert_eq!(snap(&mut st, root), base);
    }
    for bad in [
        TARGET.replace("(): void", "($arg): void"),
        TARGET.replace("(): void", "($arg = null): void"),
        TARGET.replace("(): void", "(...$args): void"),
        TARGET.replace("(): void", "()"),
        TARGET.replace("(): void", "($a, $b): int"),
        TARGET.replace("<?php\n", "<?php\nnamespace Other;\n"),
        TARGET.replace("<?php\n", "<?php\nif (true) {\n") + "}\n",
    ] {
        put(root, "app/handlers.php", &bad);
        let absent = snap(&mut st, root);
        assert_import(&absent);
        assert!(values(&absent, BASIS).is_empty(), "{bad}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
        put(root, "app/handlers.php", TARGET);
        assert_eq!(snap(&mut st, root), base);
    }
    for bad in [
        TARGET.replace("shutdown_fixture_cleanup", "SHUTDOWN_FIXTURE_CLEANUP"),
        "<?php\nnamespace Other;\nfunction register_shutdown_function($callback): void {}\n".into(),
    ] {
        put(root, "duplicate.php", &bad);
        let absent = snap(&mut st, root);
        assert_import(&absent);
        assert!(values(&absent, BASIS).is_empty(), "{bad}");
        fs::remove_file(root.join("duplicate.php")).unwrap();
        assert_eq!(snap(&mut st, root), base);
    }
}

#[test]
fn php_shutdown_callback_kinds_are_independent() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path(); seed(root);
    let main = format!("{MAIN}function sorter(array $items): array {{ usort($items, 'cmp_fixture'); return $items; }}\n");
    let target = format!("{TARGET}function cmp_fixture($a, $b): int {{ return $a <=> $b; }}\n");
    put(root, "app/main.php", &main);
    put(root, "app/handlers.php", &target);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_eq!(values(&base, BASIS).len(), 1);
    assert_eq!(values(&base, SORT_BASIS).len(), 1);
    for (builtin, params, withheld, preserved) in [
        ("usort", "$a,$b", SORT_BASIS, BASIS),
        ("register_shutdown_function", "$callback", BASIS, SORT_BASIS),
    ] {
        put(root, "shadow.php", &format!("<?php\nnamespace Other;\nfunction {builtin}({params}) {{}}\n"));
        let changed = snap(&mut st, root);
        assert!(values(&changed, withheld).is_empty());
        assert_eq!(values(&changed, preserved).len(), 1);
        fs::remove_file(root.join("shadow.php")).unwrap();
        assert_eq!(snap(&mut st, root), base);
    }
    // A compatible comparator must not act as a zero-argument shutdown handler.
    put(root, "app/main.php", &main.replace("register_shutdown_function('shutdown_fixture_cleanup')", "register_shutdown_function('cmp_fixture')"));
    let changed = snap(&mut st, root);
    assert!(values(&changed, BASIS).is_empty());
    assert_eq!(values(&changed, SORT_BASIS).len(), 1);
}

#[test]
fn php_shutdown_callback_retracts_on_target_removal_and_scip() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout"); seed(&root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, &root); assert_exact(&st, &base);
    fs::remove_file(root.join("app/handlers.php")).unwrap();
    let absent = snap(&mut st, &root);
    assert!(values(&absent, BASIS).is_empty());
    assert!(absent.files.iter().any(|f| f.path == "handlers.php"));
    assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
    put(&root, "app/handlers.php", TARGET);
    assert_eq!(snap(&mut st, &root), base);
    put(&root, ".gitignore", "app/handlers.php\n");
    let absent = snap(&mut st, &root);
    assert!(values(&absent, BASIS).is_empty());
    fs::remove_file(root.join(".gitignore")).unwrap();
    assert_eq!(snap(&mut st, &root), base);
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag="1")]
        path: String,
        #[prost(string, tag="5")]
        text: String,
        #[prost(int32, tag="6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Scip {
        #[prost(message, repeated, tag="2")]
        docs: Vec<Doc>,
    }
    let artifact = t.path().join("synthetic.scip");
    for (path, body) in [("app/main.php", MAIN), ("app/handlers.php", TARGET)] {
        fs::write(&artifact, Scip { docs: vec![Doc { path: path.into(), text: body.into(), encoding: 1 }] }.encode_to_vec()).unwrap();
        index(&mut st, &root, "r", &IndexOptions { scip: vec![artifact.clone()], ..Default::default() }).unwrap();
        let authoritative = st.snapshot("r").unwrap().unwrap();
        assert!(authoritative.revision.starts_with("cg1-scip:"));
        assert!(values(&authoritative, BASIS).is_empty(), "{path}");
        let raw = st.raw_cache("r").unwrap();
        assert!(index(&mut st, &root, "r", &Default::default()).is_err());
        assert_eq!(st.snapshot("r").unwrap().unwrap(), authoritative);
        assert_eq!(st.raw_cache("r").unwrap(), raw);
        index(&mut st, &root, "r", &IndexOptions { no_scip_guard: true, ..Default::default() }).unwrap();
        assert_eq!(st.snapshot("r").unwrap().unwrap(), base);
    }
}
