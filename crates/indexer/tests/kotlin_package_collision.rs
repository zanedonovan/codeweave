//! Four exact files from the pinned SpannerCG package-collision integration.
//! The imports are the authority, not the original's erroneous CallerB → AlphaBar dispatch.
use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const FILES: [(&str, &str); 4] = [
    (
        "AlphaBar.kt",
        include_str!("fixtures/kotlin_collision/AlphaBar.kt"),
    ),
    (
        "BetaBar.kt",
        include_str!("fixtures/kotlin_collision/BetaBar.kt"),
    ),
    (
        "CallerA.kt",
        include_str!("fixtures/kotlin_collision/CallerA.kt"),
    ),
    (
        "CallerB.kt",
        include_str!("fixtures/kotlin_collision/CallerB.kt"),
    ),
];
fn populate(p: &Path) {
    for (file, src) in FILES {
        fs::write(p.join(file), src).unwrap();
    }
}
// Use public graph edges, not just ones a particular synthesizer self-labelled.
fn cross(g: &Snapshot, caller: &str) -> BTreeSet<(String, String, String, String)> {
    let ids: BTreeMap<_, _> = g
        .files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.as_str(), (f.path.as_str(), n.name.as_str())))
        })
        .collect();
    g.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter_map(|e| {
            let (from, s) = ids[e.source.as_str()];
            let (to, t) = ids[e.target.as_str()];
            (from == caller && from != to).then(|| (s.into(), e.kind.clone(), to.into(), t.into()))
        })
        .collect()
}
fn expected(function: &str, p: &str) -> BTreeSet<(String, String, String, String)> {
    [
        ("app", "imports", "Bar"),
        (function, "instantiates", "Bar"),
        (function, "calls", "who"),
    ]
    .into_iter()
    .map(|(src, k, dst)| (src.into(), k.into(), p.into(), dst.into()))
    .collect()
}
fn diagnostics(g: &Snapshot) -> BTreeSet<String> {
    g.files
        .iter()
        .filter_map(|f| {
            (!f.diagnostics.is_empty()).then(|| {
                assert_eq!(f.diagnostics.len(), 1);
                let d: Value = serde_json::from_str(&f.diagnostics[0]).unwrap();
                assert_eq!(d["code"], "parse_recovery");
                assert_eq!(d["reason"], "kotlin_terminal_member_semicolon");
                assert_eq!(d["partial"], true);
                assert_eq!(d["line"], 3);
                // Diagnostic column must lie at the original member terminus, not in the string.
                let line = FILES
                    .iter()
                    .find(|(name, _)| name == &f.path)
                    .unwrap()
                    .1
                    .lines()
                    .nth(2)
                    .unwrap();
                let at = d["column"].as_u64().unwrap() as usize;
                assert!(
                    (line.rfind('"').unwrap() + 1..line.len()).contains(&at),
                    "column {at} on {line:?}"
                );
                f.path.clone()
            })
        })
        .collect()
}
#[test]
fn literal_four_file_project_keeps_each_import_and_does_not_invent_the_originals_crossed_calls() {
    let t = tempdir().unwrap();
    populate(t.path());
    let mut store = Store::memory().unwrap();
    let opts = IndexOptions {
        store_source: true,
        ..Default::default()
    };
    let first = index(&mut store, t.path(), "r", &opts).unwrap();
    let original = store.snapshot("r").unwrap().unwrap();
    assert_eq!(first.parse_recovery_files, 2);
    assert_eq!(
        diagnostics(&original),
        BTreeSet::from(["AlphaBar.kt".into(), "BetaBar.kt".into()])
    );
    for (p, s) in FILES {
        assert_eq!(
            original
                .files
                .iter()
                .find(|f| f.path == p)
                .unwrap()
                .source
                .as_deref(),
            Some(s)
        );
    }
    assert_eq!(cross(&original, "CallerA.kt"), expected("a", "AlphaBar.kt"));
    assert_eq!(cross(&original, "CallerB.kt"), expected("b", "BetaBar.kt"));
    fs::write(
        t.path().join("CallerB.kt"),
        FILES[3].1.replace("example.beta.Bar", "example.alpha.Bar"),
    )
    .unwrap();
    let warm = index(&mut store, t.path(), "r", &opts).unwrap();
    assert_eq!(warm.reused, 3);
    assert_eq!(warm.extracted, 1);
    assert_eq!(warm.parse_recovery_files, 2);
    let g = store.snapshot("r").unwrap().unwrap();
    assert_ne!(g.revision, original.revision);
    assert_eq!(cross(&g, "CallerB.kt"), expected("b", "AlphaBar.kt"));
    assert_eq!(diagnostics(&g), diagnostics(&original));
    let mut cold = Store::memory().unwrap();
    index(&mut cold, t.path(), "r", &opts).unwrap();
    assert_eq!(cold.snapshot("r").unwrap(), Some(g.clone()));
    fs::write(
        t.path().join("BetaBar.kt"),
        FILES[1].1.replace("\"beta\"", "1+"),
    )
    .unwrap();
    let err = index(&mut store, t.path(), "r", &opts).unwrap_err();
    assert!(format!("{err:#}").contains("BetaBar.kt"));
    assert_eq!(
        store.snapshot("r").unwrap(),
        Some(g),
        "malformed source must not publish a partial replacement"
    );
}
#[test]
fn reviewed_one_line_declarations_remain_visible_without_retained_source_and_ambiguous_fqn_is_not_guessed(
) {
    let t = tempdir().unwrap();
    populate(t.path());
    let mut store = Store::memory().unwrap();
    let opts = IndexOptions::default();
    index(&mut store, t.path(), "r", &opts).unwrap();
    let snap = store.snapshot("r").unwrap().unwrap();
    assert_eq!(cross(&snap, "CallerB.kt"), expected("b", "BetaBar.kt"));
    assert!(snap.files.iter().all(|f| f.source.is_none()));
    let response = store
        .query(Some("r"), "node", &serde_json::json!({"file":"BetaBar.kt"}))
        .unwrap();
    assert_eq!(response["code"]["available"], false);
    fs::write(
        t.path().join("Alternative.kt"),
        FILES[1].1.replace("\"beta\"", "\"alternative\""),
    )
    .unwrap();
    let warm = index(&mut store, t.path(), "r", &opts).unwrap();
    assert_eq!(warm.reused, 4);
    let snap = store.snapshot("r").unwrap().unwrap();
    assert_eq!(cross(&snap, "CallerA.kt"), expected("a", "AlphaBar.kt"));
    assert!(
        cross(&snap, "CallerB.kt").is_empty(),
        "conservatively abstain for two definitions of the same beta.Bar"
    );
}

#[test]
fn same_line_recovered_block_preserves_receiver_binding_and_rolls_back() {
    let d = tempfile::tempdir().unwrap();
    let main = d.path().join("Svc.kt");
    let base="class Logger { fun log(): Int { return 1 } }\nclass Other { fun log(): Int { return 2 } }\nfun use(): Int { val lg = Logger(); return lg.log() }\n";
    let mut store = cg_core::Store::memory().unwrap();
    let hints = |st: &cg_core::Store| {
        let f = st.snapshot("rec").unwrap().unwrap().files.remove(0);
        f.edges
            .iter()
            .filter(|e| e.kind == "calls" && e.metadata["basis"] == "local-static-receiver")
            .map(|e| {
                assert_eq!(e.line, Some(3));
                f.nodes
                    .iter()
                    .find(|n| n.id == e.target)
                    .unwrap()
                    .qualified_name
                    .clone()
            })
            .collect::<Vec<_>>()
    };
    for (src, wanted) in [
        (base.to_owned(), Some("Logger::log")),
        (
            base.replace("Logger(); return", "Other(); return"),
            Some("Other::log"),
        ),
        (base.replace("val lg", "var lg"), None),
        (
            base.replace("return lg.log()", "lg = Other(); return lg.log()"),
            None,
        ),
        (base.replace("fun log(): Int", "fun Other.log(): Int"), None),
        (
            base.replace("fun log(): Int", "private fun log(): Int"),
            None,
        ),
        (base.replace("return lg.log()", "return lg.log(7)"), None),
        (base.replace("fun log(): Int", "fun log(n: Int): Int"), None),
        (
            base.replace("val lg = Logger()", "val lg = Logger(7)"),
            None,
        ),
        (
            base.replace("class Logger {", "class Logger(val n: Int) {"),
            None,
        ),
        (base.to_owned(), Some("Logger::log")),
    ] {
        std::fs::write(&main, src).unwrap();
        cg_indexer::index(&mut store, d.path(), "rec", &Default::default()).unwrap();
        assert_eq!(
            hints(&store),
            wanted.iter().map(|x| x.to_string()).collect::<Vec<_>>()
        );
    }
    let previous = store.snapshot("rec").unwrap().unwrap();
    std::fs::write(&main, base.replace("return 1 }", "return 1+ }")).unwrap();
    assert!(cg_indexer::index(&mut store, d.path(), "rec", &Default::default()).is_err());
    assert_eq!(store.snapshot("rec").unwrap().unwrap(), previous);
    std::fs::write(&main, base).unwrap();
    let rep = cg_indexer::index(&mut store, d.path(), "rec", &Default::default()).unwrap();
    assert!(!rep.published);
    let mut fresh = cg_core::Store::memory().unwrap();
    cg_indexer::index(&mut fresh, d.path(), "rec", &Default::default()).unwrap();
    assert_eq!(hints(&fresh), hints(&store));
}

#[test]
fn kmp_common_import_and_declared_actual_withhold_cross_module_and_duplicate() {
    let d = tempfile::tempdir().unwrap();
    let common = "src/commonMain/SystemProps.kt";
    let actual = "src/jvmMain/SystemProps.kt";
    let common_src="package demo.internal\n\nexpect fun systemProp(name: String): String?\n\nexpect class Platform {\n    fun describe(): String\n}\n";
    let actual_src="package demo.internal\n\nactual fun systemProp(name: String): String? = System.getProperty(name)\n\nactual class Platform {\n    actual fun describe(): String = \"JVM\"\n}\n";
    let use_src="package demo\n\nimport demo.internal.systemProp\nimport demo.internal.Platform\n\nfun useIt(): String {\n    val v = systemProp(\"os.name\")\n    return Platform().describe() + v\n}\n";
    let put = |p: &str, s: &str| {
        let p = d.path().join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    };
    put(common, common_src);
    put(actual, actual_src);
    put("src/commonMain/Caller.kt", use_src);
    let mut store = cg_core::Store::memory().unwrap();
    let links = |store: &cg_core::Store, basis: &str| {
        let s = store.snapshot("m").unwrap().unwrap();
        let nodes = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (n.id.as_str(), (n.name.clone(), n.file_path.clone())))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut out = s
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == basis)
            .map(|e| {
                (
                    nodes[&*e.source].clone(),
                    nodes[&*e.target].clone(),
                    e.kind.clone(),
                )
            })
            .collect::<Vec<_>>();
        out.sort();
        out
    };
    let run = |st: &mut cg_core::Store| {
        cg_indexer::index(st, d.path(), "m", &Default::default()).unwrap();
    };
    run(&mut store);
    let basis = "kotlin-source-set-declaration";
    let imports = "kotlin-common-source-import";
    let original = links(&store, basis);
    assert_eq!(original.len(), 2, "{original:?}");
    assert!(original
        .iter()
        .all(|e| e.2 == "references" && e.0 .1 == common && e.1 .1 == actual));
    let caller = links(&store, imports);
    assert!(
        caller
            .iter()
            .any(|e| e.0 .0 == "useIt" && e.1 .0 == "systemProp" && e.2 == "calls"),
        "{caller:?}"
    );
    let other = "other/src/jvmMain/Decoy.kt";
    put(other, actual_src);
    run(&mut store);
    assert_eq!(links(&store, basis), original);
    put("src/jvmMain/Duplicate.kt", actual_src);
    run(&mut store);
    assert!(links(&store, basis).is_empty());
    std::fs::remove_file(d.path().join("src/jvmMain/Duplicate.kt")).unwrap();
    put(actual, &actual_src.replace("name: String", "name: Int"));
    run(&mut store);
    assert_eq!(links(&store, basis).len(), 1);
    put(
        "src/commonMain/Caller.kt",
        &use_src.replace("fun useIt()", "fun useIt(systemProp: (String)->String)"),
    );
    run(&mut store);
    assert!(!links(&store, imports).iter().any(|e| e.2 == "calls"));
    put("src/commonMain/Caller.kt", use_src);
    put(actual, actual_src);
    put(
        "src/commonMain/Primitive.kt",
        "package demo.internal
class String
",
    );
    run(&mut store);
    assert!(links(&store, basis).is_empty());
    std::fs::remove_file(d.path().join("src/commonMain/Primitive.kt")).unwrap();
    put(
        actual,
        &actual_src.replace(
            "package demo.internal",
            "package demo.internal
import other.String",
        ),
    );
    run(&mut store);
    assert!(links(&store, basis).is_empty());
    put(actual, actual_src);
    run(&mut store);
    let mut fresh = cg_core::Store::memory().unwrap();
    run(&mut fresh);
    assert_eq!(links(&store, basis), links(&fresh, basis));
    assert_eq!(links(&store, imports), links(&fresh, imports));
    // Coverage-only synthetic document tests authority, not a Kotlin producer.
    let proof = d.path().join("authority.scip");
    for selected in [common, actual] {
        let mut bytes = vec![0x12, 2 + selected.len() as u8, 0x0a, selected.len() as u8];
        bytes.extend(selected.as_bytes());
        std::fs::write(&proof, bytes).unwrap();
        let mut covered = cg_core::Store::memory().unwrap();
        cg_indexer::index(
            &mut covered,
            d.path(),
            "m",
            &cg_indexer::IndexOptions {
                scip: vec![proof.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(links(&covered, basis).is_empty());
    }
}
