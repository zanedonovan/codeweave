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
