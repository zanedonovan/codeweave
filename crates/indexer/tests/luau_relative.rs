//! Bounded standalone Luau possible source target; no loader execution.
#![cfg(target_os = "linux")]
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::index;
use serde_json::json;
use std::{fs, path::Path};
const SOURCE: &str = "src/Entry.luau";
const MODULE: &str = "src/helper.luau";
const DECOY: &str = "src/Other/helper.luau";
const ENTRY: &str = "local helper = require(\"./helper\")\nreturn helper\n";
const BODY: &str = "local H = {}\nfunction H.go() end\nreturn H\n";
const BASIS: &str = "luau-relative-source-module";
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    put(root, SOURCE, ENTRY);
    put(root, MODULE, BODY);
}
fn snap(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn hits(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .collect()
}
fn exact(st: &Store, s: &Snapshot) {
    exact_at(st, s, "./helper", MODULE);
}
fn exact_at(st: &Store, s: &Snapshot, literal: &str, module: &str) {
    let raw = st.raw_cache("r").unwrap();
    let f = &raw.iter().find(|(_, f)| f.path == SOURCE).unwrap().1;
    let [r] = f.references.as_slice() else {
        panic!("expected one natural import")
    };
    assert_eq!(
        (
            r.from_node_id.as_str(),
            r.reference_name.as_str(),
            r.reference_kind.as_str(),
            r.line,
            r.column
        ),
        ("file:src/Entry.luau", literal, "imports", 1, 15)
    );
    assert!(r.candidates.is_empty() && r.scip_symbol.is_none());
    let published = s.files.iter().find(|f| f.path == SOURCE).unwrap();
    assert_eq!(published.references, f.references);
    let es = hits(s);
    let [e] = es.as_slice() else {
        panic!("expected exact Luau source hint: {es:?}")
    };
    assert_eq!(
        (
            e.source.as_str(),
            e.target.as_str(),
            e.kind.as_str(),
            e.provenance.as_str(),
            e.line,
            e.column
        ),
        (
            "file:src/Entry.luau",
            format!("file:{module}").as_str(),
            "possible_module_source_target",
            "heuristic",
            Some(1),
            Some(15)
        )
    );
    assert_eq!(e.metadata, json!({"basis":BASIS,"runtimeVerified":false}));
    assert_eq!(
        published
            .edges
            .iter()
            .filter(|e| e.kind != "contains")
            .collect::<Vec<_>>(),
        [*e]
    );
    let impact = st
        .query(
            Some("r"),
            "impact",
            &json!({"symbol":"helper.luau","file":module,"depth":1}),
        )
        .unwrap();
    assert!(
        impact["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["filePath"] == SOURCE)
    );
}
#[test]
fn luau_relative_exact_raw_hint_and_warm_fresh() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let before = snap(&mut st, root);
    exact(&st, &before);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), before);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
    put(root, DECOY, BODY);
    let with_decoy = snap(&mut st, root);
    exact(&st, &with_decoy);
    put(root, "src/helper.lua", BODY);
    let ambiguous = snap(&mut st, root);
    assert!(hits(&ambiguous).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), root), ambiguous);
    fs::remove_file(root.join("src/helper.lua")).unwrap();
    assert_eq!(snap(&mut st, root), with_decoy);
    fs::rename(root.join(MODULE), root.join("src/renamed.luau")).unwrap();
    let missing = snap(&mut st, root);
    assert!(hits(&missing).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), root), missing);
    fs::rename(root.join("src/renamed.luau"), root.join(MODULE)).unwrap();
    assert_eq!(snap(&mut st, root), with_decoy);
    fs::remove_file(root.join(DECOY)).unwrap();
    assert_eq!(snap(&mut st, root), before);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn luau_relative_ignored_competitor_and_marker_retract() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed(root);
    put(root, "spannercg.json", r#"{"exclude":["src/helper.lua"]}"#);
    let mut st = Store::memory().unwrap();
    let before = snap(&mut st, root);
    exact(&st, &before);
    put(root, "src/helper.lua", BODY);
    let hidden = snap(&mut st, root);
    assert!(!hidden.files.iter().any(|f| f.path == "src/helper.lua"));
    assert!(hits(&hidden).is_empty());
    assert_ne!(hidden.revision, before.revision);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), hidden);
    fs::remove_file(root.join("src/helper.lua")).unwrap();
    assert_eq!(snap(&mut st, root), before);
    for marker in [".luaurc", "src/default.project.json"] {
        put(root, marker, "{}\n");
        let blocked = snap(&mut st, root);
        assert!(hits(&blocked).is_empty(), "{marker}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), blocked);
        fs::remove_file(root.join(marker)).unwrap();
        assert_eq!(snap(&mut st, root), before);
    }
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn luau_relative_unsafe_names_and_source_authority_abstain() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let before = snap(&mut st, root);
    exact(&st, &before);
    fs::create_dir(root.join("src/helper")).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_dir(root.join("src/helper")).unwrap();
    put(root, "src/Helper.luau", BODY);
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("src/Helper.luau")).unwrap();
    symlink("helper.luau", root.join("src/helper.lua")).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("src/helper.lua")).unwrap();
    fs::hard_link(root.join(MODULE), root.join("src/extra.luau")).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("src/extra.luau")).unwrap();
    fs::rename(root.join(MODULE), root.join("src/renamed.luau")).unwrap();
    symlink("renamed.luau", root.join(MODULE)).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join(MODULE)).unwrap();
    fs::rename(root.join("src/renamed.luau"), root.join(MODULE)).unwrap();
    for source in [
        "local require = other\nlocal helper = require(\"./helper\")\nreturn helper\n",
        "local helper = require(\"./\" .. \"helper\")\nreturn helper\n",
        "local helper = require(\"../helper\")\nreturn helper\n",
        "local helper = require(\"helper\")\nreturn helper\n",
        "local helper = require(\"./helper\")\nreturn other\n",
    ] {
        put(root, SOURCE, source);
        assert!(hits(&snap(&mut st, root)).is_empty(), "{source}");
    }
    put(root, SOURCE, ENTRY);
    assert_eq!(snap(&mut st, root), before);
}
#[test]
fn luau_relative_compiler_covered_endpoints_abstain() {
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
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        documents: Vec<Doc>,
    }
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("project");
    fs::create_dir(&root).unwrap();
    seed(&root);
    for (path, body) in [(SOURCE, ENTRY), (MODULE, BODY)] {
        let scip = d.path().join("fixture.scip");
        fs::write(
            &scip,
            Idx {
                documents: vec![Doc {
                    path: path.into(),
                    text: body.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut st = Store::memory().unwrap();
        index(
            &mut st,
            &root,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(hits(&st.snapshot("r").unwrap().unwrap()).is_empty());
    }
}

const NESTED: &str = "src/Util/helper.luau";
const NESTED_LITERAL: &str = "./Util/helper";
fn seed_nested(root: &Path) {
    put(root, SOURCE, &ENTRY.replace("./helper", NESTED_LITERAL));
    put(root, NESTED, BODY);
    put(root, DECOY, BODY);
}
#[test]
fn luau_nested_exact_raw_hint_and_warm_fresh() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed_nested(root);
    let mut st = Store::memory().unwrap();
    let before = snap(&mut st, root);
    exact_at(&st, &before, NESTED_LITERAL, NESTED);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), before);
    let decoy = st
        .query(
            Some("r"),
            "impact",
            &json!({"symbol":"helper.luau","file":DECOY,"depth":1}),
        )
        .unwrap();
    assert!(decoy["nodes"].as_array().unwrap().is_empty());
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
    fs::rename(root.join("src/Util"), root.join("src/Moved")).unwrap();
    let absent = snap(&mut st, root);
    assert!(hits(&absent).is_empty());
    assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
    fs::rename(root.join("src/Moved"), root.join("src/Util")).unwrap();
    assert_eq!(snap(&mut st, root), before);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn luau_nested_intermediate_competitor_and_marker_retract() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed_nested(root);
    put(
        root,
        "spannercg.json",
        r#"{"exclude":["src/Util.lua","src/Util.luau","src/Util/helper.lua","src/Util/.luaurc"]}"#,
    );
    let mut st = Store::memory().unwrap();
    let before = snap(&mut st, root);
    exact_at(&st, &before, NESTED_LITERAL, NESTED);
    for contender in [
        "src/Util.lua",
        "src/Util.luau",
        "src/Util/helper.lua",
        "src/Util/.luaurc",
    ] {
        put(root, contender, BODY);
        let blocked = snap(&mut st, root);
        assert!(hits(&blocked).is_empty(), "{contender}");
        assert!(!blocked.files.iter().any(|f| f.path == contender));
        assert_ne!(blocked.revision, before.revision);
        assert_eq!(snap(&mut Store::memory().unwrap(), root), blocked);
        fs::remove_file(root.join(contender)).unwrap();
        assert_eq!(snap(&mut st, root), before);
    }
    fs::create_dir(root.join("src/util")).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_dir(root.join("src/util")).unwrap();
    assert_eq!(snap(&mut st, root), before);
}
#[test]
fn luau_nested_unsafe_paths_and_omitted_target_abstain() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    seed_nested(root);
    let mut st = Store::memory().unwrap();
    let before = snap(&mut st, root);
    exact_at(&st, &before, NESTED_LITERAL, NESTED);
    fs::rename(root.join("src/Util"), root.join("src/Moved")).unwrap();
    symlink("Moved", root.join("src/Util")).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("src/Util")).unwrap();
    fs::rename(root.join("src/Moved"), root.join("src/Util")).unwrap();
    fs::hard_link(root.join(NESTED), root.join("src/Util/extra.luau")).unwrap();
    assert!(hits(&snap(&mut st, root)).is_empty());
    fs::remove_file(root.join("src/Util/extra.luau")).unwrap();
    for literal in [
        "./Util//helper",
        "./Util/../helper",
        "./Util/./helper",
        "./Util/helper.luau",
        "./Util/init",
        "./A/B/C/D/E/F/G/H/helper",
    ] {
        put(root, SOURCE, &ENTRY.replace("./helper", literal));
        assert!(hits(&snap(&mut st, root)).is_empty(), "{literal}");
    }
    put(root, SOURCE, &ENTRY.replace("./helper", NESTED_LITERAL));
    assert_eq!(snap(&mut st, root), before);
    put(
        root,
        "spannercg.json",
        r#"{"exclude":["src/Util/helper.luau"]}"#,
    );
    let absent = snap(&mut st, root);
    assert!(!absent.files.iter().any(|f| f.path == NESTED));
    assert!(hits(&absent).is_empty());
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), before);
}
