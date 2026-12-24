use super::{put, run};
use cg_core::{Snapshot, Store};
use prost::Message;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};

type Pair = (String, u32, String, u32);
#[derive(Deserialize)]
struct Case {
    name: String,
    files: BTreeMap<String, String>,
    candidates: BTreeSet<Pair>,
}
fn fixtures() -> Vec<Case> {
    serde_json::from_str(include_str!("../fixtures/java_wiring/declared_p31.json")).unwrap()
}
fn write(root: &Path, files: &BTreeMap<String, String>) {
    for (p, s) in files {
        put(root, p, s);
    }
}
fn facts(snapshot: &Snapshot) -> BTreeSet<Pair> {
    let ids: BTreeMap<_, _> = snapshot
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect();
    let mut out = BTreeSet::new();
    for f in &snapshot.files {
        assert!(f.source.is_none());
        for e in f
            .edges
            .iter()
            .filter(|e| e.metadata["evidence"] == "declared-direct-implements")
        {
            let a = ids[&e.source];
            let b = ids[&e.target];
            assert_eq!(e.kind, "calls");
            assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert!(e.metadata.get("derivedFrom").is_none());
            assert_ne!(e.metadata["ordinaryDirect"], true);
            assert_eq!(f.path, a.file_path);
            assert!(e.line.is_some_and(|l| l >= a.start_line && l <= a.end_line));
            assert!(e.column.is_some());
            assert!(
                out.insert((
                    a.file_path.clone(),
                    a.start_line,
                    b.file_path.clone(),
                    b.start_line
                )),
                "duplicate source candidate"
            );
        }
    }
    out
}
#[test]
fn exact_annotated_java_contract_families_require_accessible_nominal_and_ordered_arguments() {
    for c in fixtures() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), &c.files);
        let mut st = Store::memory().unwrap();
        let s = run(&mut st, tmp.path());
        assert_eq!(facts(&s), c.candidates, "{}", c.name);
    }
}
#[test]
fn warm_source_authority_retracts_and_recovers_exactly_like_fresh() {
    let base = fixtures().into_iter().next().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, &base.files);
    let mut st = Store::memory().unwrap();
    assert_eq!(facts(&run(&mut st, root)), base.candidates);
    let mut prior = base.files.clone();
    for name in [
        "counterfeit_provider_with_trivia",
        "inaccessible_cross_package",
        "unbound_extra_overload",
        "same_line_overload_collision",
        "computed_annotation_argument",
        "nonmatching_source_set",
        "qualified_literal_overloads",
    ] {
        let c = fixtures().into_iter().find(|c| c.name == name).unwrap();
        for p in prior.keys().filter(|p| !c.files.contains_key(*p)) {
            fs::remove_file(root.join(p)).unwrap()
        }
        write(root, &c.files);
        let warm = run(&mut st, root);
        let fresh = run(&mut Store::memory().unwrap(), root);
        assert_eq!(facts(&warm), c.candidates, "{}", name);
        assert_eq!(warm.files, fresh.files, "{}", name);
        let noop = cg_indexer::index(&mut st, root, "fixture", &Default::default()).unwrap();
        assert!(!noop.published, "{}", name);
        prior = c.files;
    }
}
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
#[test]
fn synthetic_coverage_excludes_both_endpoints_and_required_nominal_then_explicitly_restores() {
    let base = fixtures().into_iter().next().unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::create_dir(&root).unwrap();
    write(&root, &base.files);
    let mut store = Store::memory().unwrap();
    let initial = run(&mut store, &root);
    assert_eq!(facts(&initial), base.candidates);
    for (p, src) in base.files.iter().filter(|(p, _)| p.ends_with(".java")) {
        let art = tmp.path().join("synthetic.scip");
        fs::write(
            &art,
            Index {
                docs: vec![Doc {
                    path: p.clone(),
                    text: src.clone(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        cg_indexer::index(
            &mut store,
            &root,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![art],
                ..Default::default()
            },
        )
        .unwrap();
        let covered = store.snapshot("fixture").unwrap().unwrap();
        assert!(facts(&covered).is_empty(), "{p}");
        assert!(cg_indexer::index(&mut store, &root, "fixture", &Default::default()).is_err());
        assert_eq!(store.snapshot("fixture").unwrap().unwrap(), covered);
        cg_indexer::index(
            &mut store,
            &root,
            "fixture",
            &cg_indexer::IndexOptions {
                no_scip_guard: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            store.snapshot("fixture").unwrap().unwrap().files,
            initial.files
        );
    }
}
