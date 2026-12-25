//! Direct source-bound callback values, not actual PHP invocation.
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const MAIN: &str = include_str!("fixtures/php_anchored_callback/app/main.php");
const TARGET: &str = include_str!("fixtures/php_anchored_callback/app/handlers.php");
const DECOY: &str = include_str!("fixtures/php_anchored_callback/handlers.php");
const BASIS: &str = "php-dir-literal-usort-callback";
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    for (p, s) in [
        ("app/main.php", MAIN),
        ("app/handlers.php", TARGET),
        ("handlers.php", DECOY),
    ] {
        put(root, p, s);
    }
}
fn snap(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn values(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .collect()
}
fn assert_import(s: &Snapshot) {
    let es = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.source == "file:app/main.php" && e.metadata["basis"] == "php-dir-literal")
        .collect::<Vec<_>>();
    let [e] = es.as_slice() else {
        panic!("expected one existing exact include: {es:?}")
    };
    assert_eq!(
        (
            e.kind.as_str(),
            e.target.as_str(),
            e.line,
            e.column,
            e.provenance.as_str()
        ),
        (
            "imports",
            "file:app/handlers.php",
            Some(2),
            Some(0),
            "heuristic"
        )
    );
    assert_eq!(
        e.metadata,
        json!({"basis":"php-dir-literal","runtimeVerified":false})
    );
}
fn assert_exact(st: &Store, s: &Snapshot) {
    assert_import(s);
    let raw = st.raw_cache("r").unwrap();
    let raw = &raw
        .iter()
        .find(|(_, f)| f.path == "app/main.php")
        .unwrap()
        .1;
    let published = s.files.iter().find(|f| f.path == "app/main.php").unwrap();
    let provider = s
        .files
        .iter()
        .find(|f| f.path == "app/handlers.php")
        .unwrap();
    let owner = raw
        .nodes
        .iter()
        .find(|n| n.name == "sorter" && n.kind == "function")
        .unwrap();
    let target = provider
        .nodes
        .iter()
        .find(|n| n.name == "cmp_items" && n.kind == "function")
        .unwrap();
    let refs = raw
        .references
        .iter()
        .filter(|r| r.reference_kind == "function_ref")
        .collect::<Vec<_>>();
    let [r] = refs.as_slice() else {
        panic!("expected exactly one raw actual HOF string: {refs:?}")
    };
    let l = MAIN.lines().nth(3).unwrap();
    let byte = l.find("'cmp_items'").unwrap();
    let col = l[..byte].encode_utf16().count() as u32;
    assert_eq!((byte, col), (29, 27));
    assert_eq!(
        (&r.from_node_id, r.reference_name.as_str(), r.line, r.column),
        (&owner.id, "cmp_items", 4, col)
    );
    assert!(r.candidates.is_empty() && r.scip_symbol.is_none());
    assert_eq!(
        cg_extract::extract("app/main.php", MAIN, "php")
            .unwrap()
            .references,
        raw.references
    );
    assert!(!raw.nodes.iter().any(|n| n.kind == "import"));
    let es = values(s);
    let [e] = es.as_slice() else {
        panic!("missing unique callback value: {es:?}")
    };
    assert_eq!(
        (
            &e.source,
            &e.target,
            e.kind.as_str(),
            e.provenance.as_str(),
            e.line,
            e.column
        ),
        (
            &owner.id,
            &target.id,
            "references",
            "heuristic",
            Some(4),
            Some(col)
        )
    );
    let key = format!("{:x}", Sha256::digest(serde_json::to_vec(*r).unwrap()));
    assert_eq!(
        e.metadata,
        json!({"basis":BASIS,"fnRef":true,"refKey":key,"runtimeVerified":false})
    );
    assert!(!published.references.contains(*r));
    let target_edges = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.target == target.id && e.kind != "contains")
        .collect::<Vec<_>>();
    assert_eq!(
        target_edges,
        [*e],
        "no invocation or ordinary non-HOF relation"
    );
    assert!(s.files.iter().all(|f| f.source.is_none()));
}
#[test]
fn php_anchored_callback_is_exact_raw_value_and_noop() {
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
    let raw = st.raw_cache("r").unwrap();
    put(root, "spannercg.json", r#"{"valueReferences":false}"#);
    let disabled = snap(&mut st, root);
    assert_import(&disabled);
    assert!(values(&disabled).is_empty());
    let before = raw.iter().find(|(_, f)| f.path == "app/main.php").unwrap();
    let after = disabled
        .files
        .iter()
        .find(|f| f.path == "app/main.php")
        .unwrap();
    assert_eq!(
        after
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>(),
        before
            .1
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>()
    );
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), base);
}
#[test]
fn php_anchored_callback_refuses_unproved_sources_and_provider_shapes() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base);
    // Real existing import remains; require_once source authority is stronger.
    let ordinary_include = MAIN.replace("require_once", "include");
    put(root, "app/main.php", &ordinary_include);
    let absent = snap(&mut st, root);
    assert_import(&absent);
    assert!(
        values(&absent).is_empty(),
        "ordinary include must not authorize a callback"
    );
    put(root, "app/main.php", MAIN);
    assert_eq!(snap(&mut st, root), base);
    for bad in [
        MAIN.replace("require_once(__DIR__ . '/handlers.php');\n", ""),
        MAIN.replace(
            "require_once(__DIR__ . '/handlers.php');",
            "if (true) require_once(__DIR__ . '/handlers.php');",
        ),
        MAIN.replace(
            "require_once(__DIR__ . '/handlers.php');",
            "require_once('/handlers.php');",
        ),
        MAIN.replace(
            "require_once(__DIR__ . '/handlers.php');",
            "require_once(__DIR__ . '/handlers.php');\nrequire_once(__DIR__ . '/handlers.php');",
        ),
        MAIN.replace("require_once(__DIR__ . '/handlers.php');\n", "")
            .to_string()
            + "require_once(__DIR__ . '/handlers.php');\n",
        MAIN.replace(
            "usort($items, 'cmp_items');",
            "if (true) usort($items, 'cmp_items');",
        ),
        MAIN.replace(
            "usort($items, 'cmp_items');",
            "label($items); usort($items, 'cmp_items');",
        ),
        MAIN.replace("usort($items, 'cmp_items');", "label('cmp_items');"),
        MAIN.replace(
            "usort($items, 'cmp_items');",
            "usort($items, 'cmp_items', 0);",
        ),
        MAIN.replace(
            "'cmp_items');\n    return $items",
            "' cmp_items ');\n    return $items",
        ),
        MAIN.replace("array $items", "$items"),
    ] {
        assert_ne!(bad, MAIN);
        put(root, "app/main.php", &bad);
        let absent = snap(&mut st, root);
        assert!(values(&absent).is_empty(), "{bad}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
        put(root, "app/main.php", MAIN);
        assert_eq!(snap(&mut st, root), base);
    }
    for bad in [
        TARGET.replace("$a, $b", "$a"),
        TARGET.replace("$a, $b", "$a, $b, $c"),
        TARGET.replace("$a, $b", "&$a, $b"),
        TARGET.replace("$a, $b", "$a, ...$b"),
        TARGET.replace("$a, $b", "$a, $b = 0"),
        TARGET.replace("$a, $b", "int $a, $b"),
        TARGET.replace(": int", ""),
        TARGET.replace("<?php\n", "<?php\nnamespace Others;\n"),
        TARGET.replace("<?php\n", "<?php\nif (true) {\n") + "}\n",
    ] {
        assert_ne!(bad, TARGET);
        put(root, "app/handlers.php", &bad);
        let absent = snap(&mut st, root);
        assert_import(&absent);
        assert!(values(&absent).is_empty(), "{bad}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
        put(root, "app/handlers.php", TARGET);
        assert_eq!(snap(&mut st, root), base);
    }
}
#[test]
fn php_anchored_callback_retracts_on_exact_path_duplicate_and_scip() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed(&root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, &root);
    assert_exact(&st, &base);
    fs::remove_file(root.join("app/handlers.php")).unwrap();
    let absent = snap(&mut st, &root);
    assert!(values(&absent).is_empty());
    assert!(absent.files.iter().any(|f| f.path == "handlers.php"));
    assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
    put(&root, "app/handlers.php", TARGET);
    assert_eq!(snap(&mut st, &root), base);
    put(&root, ".gitignore", "app/handlers.php\n");
    let omitted = snap(&mut st, &root);
    assert!(!omitted.files.iter().any(|f| f.path == "app/handlers.php"));
    assert!(values(&omitted).is_empty());
    fs::remove_file(root.join(".gitignore")).unwrap();
    assert_eq!(snap(&mut st, &root), base);
    for body in [
        TARGET.replace("cmp_items", "CMP_ITEMS"),
        "<?php\nnamespace Other;\nfunction usort($a,$b) { return false; }\n".into(),
    ] {
        put(&root, "duplicate.php", &body);
        let rejected = snap(&mut st, &root);
        assert_import(&rejected);
        assert!(values(&rejected).is_empty(), "{body}");
        fs::remove_file(root.join("duplicate.php")).unwrap();
        assert_eq!(snap(&mut st, &root), base);
    }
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
    struct Scip {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let artifact = t.path().join("synthetic.scip");
    for (path, body) in [("app/main.php", MAIN), ("app/handlers.php", TARGET)] {
        fs::write(
            &artifact,
            Scip {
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
        let authoritative = st.snapshot("r").unwrap().unwrap();
        assert!(authoritative.revision.starts_with("cg1-scip:"));
        assert!(values(&authoritative).is_empty(), "{path}");
        let raw = st.raw_cache("r").unwrap();
        let err = index(&mut st, &root, "r", &Default::default())
            .err()
            .expect("ordinary indexing must not silently replace SCIP");
        assert_eq!(
            err.to_string(),
            "previous snapshot has SCIP; supply --scip or explicitly --no-scip-guard; unchanged"
        );
        assert_eq!(st.snapshot("r").unwrap().unwrap(), authoritative);
        assert_eq!(st.raw_cache("r").unwrap(), raw);
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                no_scip_guard: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(st.snapshot("r").unwrap().unwrap(), base);
    }
}
