//! Authored PHP source-only comparator callback controls; no PHP execution.
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const MAIN: &str = include_str!("fixtures/php_sort_family/app/main.php");
const TARGET: &str = include_str!("fixtures/php_sort_family/app/handlers.php");
const DECOY: &str = include_str!("fixtures/php_sort_family/handlers.php");
const FORMS: [(&str, &str, u32); 3] = [
    ("usort", "sort_values", 4),
    ("uasort", "sort_preserving_keys", 8),
    ("uksort", "sort_keys", 12),
];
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
fn file<'a>(s: &'a Snapshot, p: &str) -> &'a GraphFile {
    s.files.iter().find(|f| f.path == p).unwrap()
}
fn check_sites(st: &Store, s: &Snapshot, expected: &[&str]) {
    let raw = st.raw_cache("r").unwrap();
    let raw = &raw
        .iter()
        .find(|(_, f)| f.path == "app/main.php")
        .unwrap()
        .1;
    assert_eq!(
        cg_extract::extract("app/main.php", MAIN, "php")
            .unwrap()
            .references,
        raw.references
    );
    let main = file(s, "app/main.php");
    let target = file(s, "app/handlers.php")
        .nodes
        .iter()
        .find(|n| n.name == "cmp_items" && n.kind == "function")
        .unwrap();
    let include: Vec<_> = main
        .edges
        .iter()
        .filter(|e| e.metadata["basis"] == "php-dir-literal")
        .collect();
    assert_eq!(include.len(), 1);
    assert_eq!(
        (
            include[0].kind.as_str(),
            include[0].target.as_str(),
            include[0].line,
            include[0].column
        ),
        ("imports", "file:app/handlers.php", Some(2), Some(0))
    );
    let refs: Vec<_> = raw
        .references
        .iter()
        .filter(|r| r.reference_kind == "function_ref")
        .collect();
    assert_eq!(refs.len(), 3);
    let mut observed = vec![];
    for (builtin, owner, line) in FORMS {
        let owner = raw
            .nodes
            .iter()
            .find(|n| n.kind == "function" && n.name == owner)
            .unwrap();
        let source_line = MAIN.lines().nth(line as usize - 1).unwrap();
        let pos = source_line.find("'cmp_items'").unwrap();
        let col = source_line[..pos].encode_utf16().count() as u32;
        let r = refs.iter().find(|r| r.from_node_id == owner.id).unwrap();
        assert_eq!(
            (r.reference_name.as_str(), r.line, r.column),
            ("cmp_items", line, col)
        );
        assert!(r.scip_symbol.is_none() && r.candidates.is_empty());
        let links: Vec<_> = main
            .edges
            .iter()
            .filter(|e| e.source == owner.id && e.target == target.id)
            .collect();
        if expected.contains(&builtin) {
            assert_eq!(links.len(), 1, "{builtin}");
            let e = links[0];
            let basis = format!("php-dir-literal-{builtin}-callback");
            let key = format!("{:x}", Sha256::digest(serde_json::to_vec(*r).unwrap()));
            assert_eq!(
                (e.kind.as_str(), e.provenance.as_str(), e.line, e.column),
                ("references", "heuristic", Some(line), Some(col))
            );
            assert_eq!(
                e.metadata,
                json!({"basis":basis,"fnRef":true,"refKey":key,"runtimeVerified":false})
            );
            assert!(!main.references.contains(*r));
        } else {
            assert!(
                links.is_empty(),
                "{builtin}: unexpected unqualified typed relation"
            );
            assert!(main.references.contains(*r));
        }
        observed.push((builtin, line, col, links.len()));
    }
    let decoy = file(s, "handlers.php")
        .nodes
        .iter()
        .find(|n| n.name == "decoy_cmp")
        .unwrap();
    assert!(!main.edges.iter().any(|e| e.target == decoy.id));
    let all: Vec<_> = main
        .edges
        .iter()
        .filter(|e| e.target == target.id && e.kind != "contains")
        .collect();
    assert_eq!(all.len(), expected.len());
    println!("Actual raw and derived site counts: {observed:?}");
}
#[test]
fn actual_sort_family_exact_raw_and_loaded_callback() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    check_sites(&st, &base, &["usort", "uasort", "uksort"]);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), base);
    assert!(
        !index(&mut st, root, "r", &IndexOptions::default())
            .unwrap()
            .published
    );
}

fn comparator_bases(s: &Snapshot) -> std::collections::BTreeSet<String> {
    let ids: std::collections::BTreeSet<_> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name.eq_ignore_ascii_case("cmp_items"))
        .map(|n| n.id.as_str())
        .collect();
    let main = file(s, "app/main.php");
    let rows: Vec<_> = main
        .edges
        .iter()
        .filter(|e| ids.contains(e.target.as_str()))
        .map(|e| {
            assert_eq!(
                e.kind, "references",
                "no callback invocation or guessed ordinary edge"
            );
            assert_eq!(e.metadata["fnRef"], true);
            assert_eq!(e.metadata["runtimeVerified"], false);
            e.metadata["basis"].as_str().unwrap().to_owned()
        })
        .collect();
    let distinct: std::collections::BTreeSet<_> = rows.iter().cloned().collect();
    assert_eq!(rows.len(), distinct.len(), "no duplicate callback edges");
    distinct
}
fn bases(forms: &[&str]) -> std::collections::BTreeSet<String> {
    forms
        .iter()
        .map(|name| format!("php-dir-literal-{name}-callback"))
        .collect()
}
fn assert_public(st: &Store, s: &Snapshot, expected: &[&str]) {
    let target = file(s, "app/handlers.php")
        .nodes
        .iter()
        .find(|n| n.name == "cmp_items" && n.kind == "function")
        .unwrap();
    let read = st.read_view().unwrap();
    let graph = read.local_graph("r").unwrap();
    let mut actual = vec![];
    for e in graph.incoming(&target.id) {
        if e.kind == "contains" {
            continue;
        }
        assert_eq!(e.kind, "references");
        assert_eq!(e.provenance, "heuristic");
        actual.push((
            graph.node(&e.source).unwrap().name.as_str(),
            e.line,
            e.column,
        ));
    }
    let mut want: Vec<_> = FORMS
        .into_iter()
        .filter(|(builtin, _, _)| expected.contains(builtin))
        .map(|(builtin, owner, line)| {
            (
                owner,
                Some(line),
                Some(if builtin == "usort" { 27 } else { 28 }),
            )
        })
        .collect();
    actual.sort_unstable();
    want.sort_unstable();
    assert_eq!(actual, want);
    drop(read);
    let callers = st
        .query(Some("r"), "callers", &json!({"symbol":target.id}))
        .unwrap();
    // The existing callers traversal deliberately includes references,
    // imports and instantiations. Require exact typed reference witnesses,
    // not an empty traversal or a manufactured calls relation.
    let mut visible = vec![];
    for e in callers["edges"].as_array().unwrap() {
        assert_eq!(e["kind"], "references");
        assert_eq!(e["provenance"], "heuristic");
        assert_eq!(e["from"]["repo"], "r");
        assert_eq!(e["to"]["repo"], "r");
        assert_eq!(e["to"]["id"], target.id);
        let owner = callers["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == e["from"]["id"])
            .unwrap();
        visible.push((
            owner["name"].as_str().unwrap(),
            e["line"].as_u64().map(|n| u32::try_from(n).unwrap()),
            e["column"].as_u64().map(|n| u32::try_from(n).unwrap()),
        ));
    }
    visible.sort_unstable();
    assert_eq!(visible, want);
    let portal = st
        .query(
            Some("r"),
            "symbol_uses",
            &json!({"query":"cmp_items","graph":true}),
        )
        .unwrap();
    let groups = portal["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["root"]["id"], target.id);
    let mut portal_sites = vec![];
    for e in groups[0]["incoming"].as_array().unwrap() {
        assert_eq!(e["kind"], "references");
        assert_eq!(e["count"], 1);
        let site = e["sites"].as_array().unwrap();
        assert_eq!(site.len(), 1);
        assert_eq!(site[0]["provenance"], json!(["heuristic"]));
        portal_sites.push((
            e["source"]["name"].as_str().unwrap(),
            site[0]["line"].as_u64().map(|n| u32::try_from(n).unwrap()),
            site[0]["column"]
                .as_u64()
                .map(|n| u32::try_from(n).unwrap()),
        ));
    }
    portal_sites.sort_unstable();
    assert_eq!(portal_sites, want);
}
#[test]
fn sort_family_refuses_unqualified_argument_slots_and_independent_builtin_shadow() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let baseline = snap(&mut st, root);
    check_sites(&st, &baseline, &["usort", "uasort", "uksort"]);
    assert_public(&st, &baseline, &["usort", "uasort", "uksort"]);
    for builtin in ["uasort", "uksort"] {
        let exact = format!("{builtin}($items, 'cmp_items');");
        let retained: Vec<_> = FORMS
            .iter()
            .map(|(b, _, _)| *b)
            .filter(|b| *b != builtin)
            .collect();
        for changed in [
            format!("{builtin}('cmp_items', $items);"),
            format!("{builtin}(array: $items, callback: 'cmp_items');"),
            format!("{builtin}($items, \"cmp_items\");"),
            format!("if (true) {builtin}($items, 'cmp_items');"),
            format!("{}($items, 'cmp_items');", builtin.to_ascii_uppercase()),
            format!("\\{builtin}($items, 'cmp_items');"),
        ] {
            let modified = MAIN.replace(&exact, &changed);
            assert_ne!(modified, MAIN);
            put(root, "app/main.php", &modified);
            let actual = snap(&mut st, root);
            assert_eq!(comparator_bases(&actual), bases(&retained), "{changed}");
            assert_eq!(snap(&mut Store::memory().unwrap(), root), actual);
            put(root, "app/main.php", MAIN);
            assert_eq!(snap(&mut st, root), baseline);
        }
        let shadow = format!(
            "<?php\nnamespace Other;\nfunction {}($a,$b) {{ return false; }}\n",
            builtin.to_ascii_uppercase()
        );
        put(root, "shadow.php", &shadow);
        let actual = snap(&mut st, root);
        assert_eq!(
            comparator_bases(&actual),
            bases(&retained),
            "independent builtin shadow {builtin}"
        );
        assert_eq!(snap(&mut Store::memory().unwrap(), root), actual);
        fs::remove_file(root.join("shadow.php")).unwrap();
        assert_eq!(snap(&mut st, root), baseline);
    }
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn sort_family_requires_exact_provider_and_respects_value_and_compiler_authority() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed(&root);
    let mut st = Store::memory().unwrap();
    let baseline = snap(&mut st, &root);
    let raw = st.raw_cache("r").unwrap();
    for modified in [
        MAIN.replace("require_once", "include"),
        MAIN.replace("require_once(__DIR__ . '/handlers.php');\n", ""),
        MAIN.replace("'/handlers.php'", "'../handlers.php'"),
    ] {
        put(&root, "app/main.php", &modified);
        let absent = snap(&mut st, &root);
        assert!(comparator_bases(&absent).is_empty());
        assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
        put(&root, "app/main.php", MAIN);
        assert_eq!(snap(&mut st, &root), baseline);
    }
    for modified in [
        TARGET.replace(": int", ""),
        TARGET.replace("$a, $b", "$a"),
        TARGET.replace("$a, $b", "int $a, $b"),
        TARGET.replace("$a, $b", "$a, ...$b"),
        TARGET.replace("<?php\n", "<?php\nnamespace Other;\n"),
    ] {
        put(&root, "app/handlers.php", &modified);
        let absent = snap(&mut st, &root);
        assert!(comparator_bases(&absent).is_empty(), "{modified}");
        assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
        put(&root, "app/handlers.php", TARGET);
        assert_eq!(snap(&mut st, &root), baseline);
    }
    put(
        &root,
        "duplicate.php",
        &TARGET.replace("cmp_items", "CMP_ITEMS"),
    );
    let absent = snap(&mut st, &root);
    assert!(comparator_bases(&absent).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
    fs::remove_file(root.join("duplicate.php")).unwrap();
    assert_eq!(snap(&mut st, &root), baseline);
    fs::remove_file(root.join("app/handlers.php")).unwrap();
    let absent = snap(&mut st, &root);
    assert!(comparator_bases(&absent).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
    put(&root, "app/handlers.php", TARGET);
    assert_eq!(snap(&mut st, &root), baseline);
    put(&root, ".gitignore", "app/handlers.php\n");
    let absent = snap(&mut st, &root);
    assert!(comparator_bases(&absent).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), &root), absent);
    fs::remove_file(root.join(".gitignore")).unwrap();
    assert_eq!(snap(&mut st, &root), baseline);
    put(&root, "spannercg.json", r#"{"valueReferences":false}"#);
    let disabled = snap(&mut st, &root);
    check_sites(&st, &disabled, &[]);
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, &root), baseline);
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
    let artifact = t.path().join("covered.scip");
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
        // Fresh peer store for each independent compiler-owned document.
        let mut peer = Store::memory().unwrap();
        let result = index(
            &mut peer,
            &root,
            "r",
            &IndexOptions {
                scip: vec![artifact.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.scip.covered_files, 1);
        assert!(
            comparator_bases(&peer.snapshot("r").unwrap().unwrap()).is_empty(),
            "{path}"
        );
    }
    assert_eq!(st.snapshot("r").unwrap().unwrap(), baseline);
    assert!(
        !index(&mut st, &root, "r", &Default::default())
            .unwrap()
            .published
    );
}
