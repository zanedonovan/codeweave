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

mod local_kmp_alias {
    use super::*;
    use std::{collections::BTreeSet, fs, path::Path};
    const EXPECT: &str = "package demo\n\nexpect class Lock {\n    fun acquire()\n}\n";
    const LOCAL: &str = "package demo\n\nclass LocalLock {\n    fun acquire() {}\n}\n";
    const ALIAS: &str = "package demo\n\nactual typealias Lock = LocalLock\n";
    const COMMON: &str = "src/commonMain/kotlin/demo/Lock.kt";
    const ACTUAL: &str = "src/jvmMain/kotlin/demo/Lock.kt";
    const PROVIDER: &str = "src/jvmMain/kotlin/demo/LocalLock.kt";
    const IMPL: &str = "src/jvmMain/kotlin/demo/impl/LocalLock.kt";
    const CONSUMER: &str = "src/commonMain/kotlin/app/Caller.kt";
    type Row = (String, String, String, String, String, u32, u32);
    fn put(root: &Path, p: &str, s: &str) {
        let f = root.join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, s).unwrap();
    }
    fn base(root: &Path) {
        put(root, COMMON, EXPECT);
        put(root, ACTUAL, ALIAS);
        put(root, PROVIDER, LOCAL);
        put(
            root,
            CONSUMER,
            "package app\n\nimport demo.Lock\n\nfun forward(lock: Lock) {\n    lock.acquire()\n}\n",
        );
    }
    fn links(s: &Snapshot) -> BTreeSet<Row> {
        let ns = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect::<std::collections::BTreeMap<_, _>>();
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "kotlin-local-actual-typealias")
            .map(|e| {
                assert_eq!(e.kind, "references");
                assert_eq!(e.provenance, "heuristic");
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.metadata["classpathVerified"], false);
                let (a, b) = (ns[&e.source], ns[&e.target]);
                (
                    a.file_path.clone(),
                    a.qualified_name.clone(),
                    b.file_path.clone(),
                    b.qualified_name.clone(),
                    e.metadata["relation"].as_str().unwrap().into(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect()
    }
    fn refresh(root: &Path, db: &mut Store) -> Snapshot {
        index(db, root, "alias", &Default::default()).unwrap();
        db.snapshot("alias").unwrap().unwrap()
    }
    fn expected(provider: &str, q: &str, alias_line: u32) -> BTreeSet<Row> {
        BTreeSet::from([
            (
                COMMON.into(),
                "demo::Lock".into(),
                ACTUAL.into(),
                "demo::Lock".into(),
                "expect-to-alias".into(),
                3,
                0,
            ),
            (
                ACTUAL.into(),
                "demo::Lock".into(),
                provider.into(),
                q.into(),
                "alias-to-provider".into(),
                alias_line,
                24,
            ),
        ])
    }
    #[test]
    fn actual_local_typealias_references_ordinary_provider_and_common_expect() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        base(p);
        let mut db = Store::memory().unwrap();
        let got = refresh(p, &mut db);
        assert!(got.files.iter().all(|f| f.source.is_none()));
        assert_eq!(links(&got), expected(PROVIDER, "demo::LocalLock", 3));
        // Explicit public syntax and extra ordinary members are genuine
        // Kotlin compiler-valid actualization, not exact class body equality.
        for src in [
            LOCAL
                .replace("class LocalLock", "public class LocalLock")
                .replace("fun acquire()", "public fun acquire()"),
            LOCAL.replace("fun acquire() {}", "fun acquire() {}\n    fun release() {}"),
        ] {
            put(p, PROVIDER, &src);
            assert_eq!(
                links(&refresh(p, &mut db)),
                expected(PROVIDER, "demo::LocalLock", 3)
            );
        }
        fs::remove_file(p.join(PROVIDER)).unwrap();
        put(p, IMPL, &LOCAL.replace("package demo", "package demo.impl"));
        put(
            p,
            ACTUAL,
            &ALIAS.replace("= LocalLock", "= demo.impl.LocalLock"),
        );
        assert_eq!(
            links(&refresh(p, &mut db)),
            expected(IMPL, "demo.impl::LocalLock", 3)
        );
        put(
            p,
            ACTUAL,
            "package demo\n\nimport demo.impl.LocalLock\n\nactual typealias Lock = LocalLock\n",
        );
        assert_eq!(
            links(&refresh(p, &mut db)),
            expected(IMPL, "demo.impl::LocalLock", 5)
        );
        // A compiler-valid competing import is conservatively withheld,
        // never rebound to the same-package namesake.
        put(p, PROVIDER, LOCAL);
        assert!(links(&refresh(p, &mut db)).is_empty());
        fs::remove_file(p.join(PROVIDER)).unwrap();
        assert_eq!(
            links(&refresh(p, &mut db)),
            expected(IMPL, "demo.impl::LocalLock", 5)
        );
    }
    #[test]
    fn incompatible_alias_provider_and_ambiguous_source_set_retract_atomically() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        base(p);
        let mut db = Store::memory().unwrap();
        let wanted = expected(PROVIDER, "demo::LocalLock", 3);
        assert_eq!(links(&refresh(p, &mut db)), wanted);
        for bad in [
            LOCAL.replace("acquire()", "release()"),
            LOCAL.replace("fun acquire()", "private fun acquire()"),
            LOCAL.replace("acquire()", "acquire(n: Int)"),
            LOCAL.replace("acquire() {}", "acquire(): Int = 1"),
            LOCAL.replace("class LocalLock", "internal class LocalLock"),
            LOCAL.replace("class LocalLock", "class LocalLock(n: Int)"),
            LOCAL.replace("class LocalLock", "class LocalLock<T>"),
            LOCAL.replace("class LocalLock", "class LocalLock : Unknown()"),
            LOCAL.replace(
                "fun acquire() {}",
                "fun acquire() {}\n    fun acquire(n: Int) {}",
            ),
        ] {
            put(p, PROVIDER, &bad);
            assert!(links(&refresh(p, &mut db)).is_empty(), "{bad}");
        }
        put(p, PROVIDER, LOCAL);
        for bad in [
            ALIAS.replace("= LocalLock", "= LocalLock<Int>"),
            ALIAS.replace("= LocalLock", "= java.util.concurrent.locks.ReentrantLock"),
            ALIAS.replace("= LocalLock", "= Lock"),
            ALIAS.replace("actual typealias", "typealias"),
            "package demo\n\nimport other.*\n\nactual typealias Lock = LocalLock\n".into(),
        ] {
            put(p, ACTUAL, &bad);
            assert!(links(&refresh(p, &mut db)).is_empty(), "{bad}");
        }
        put(p, ACTUAL, ALIAS);
        for (path, src) in [
            ("src/jvmMain/kotlin/demo/Duplicate.kt", LOCAL),
            (
                "src/jvmMain/kotlin/demo/Backtick.kt",
                "package demo\n\nclass `LocalLock` {\n    fun acquire() {}\n}\n",
            ),
            (
                "src/jvmMain/kotlin/demo/BacktickPackage.kt",
                "package `demo`\n\nclass LocalLock {\n    fun acquire() {}\n}\n",
            ),
            (
                "src/jvmMain/java/demo/LocalLock.java",
                "package demo; public class LocalLock { public void acquire() {} }",
            ),
            ("src/jvmMain/kotlin/demo/DuplicateAlias.kt", ALIAS),
            ("src/commonMain/kotlin/demo/Counterfeit.kt", LOCAL),
        ] {
            put(p, path, src);
            assert!(links(&refresh(p, &mut db)).is_empty(), "{path}");
            fs::remove_file(p.join(path)).unwrap();
            assert_eq!(links(&refresh(p, &mut db)), wanted);
        }
        fs::remove_file(p.join(PROVIDER)).unwrap();
        for other in [
            "other/src/jvmMain/kotlin/demo/LocalLock.kt",
            "src/androidMain/kotlin/demo/LocalLock.kt",
        ] {
            put(p, other, LOCAL);
            assert!(links(&refresh(p, &mut db)).is_empty(), "{other}");
            fs::remove_file(p.join(other)).unwrap();
        }
        put(p, PROVIDER, LOCAL);
        let warm = refresh(p, &mut db);
        let fresh = refresh(p, &mut Store::memory().unwrap());
        assert_eq!(links(&warm), wanted);
        assert_eq!(warm, fresh);
    }
    #[test]
    fn compiler_ownership_of_any_alias_endpoint_withholds_both_derived_references() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        base(p);
        for path in [COMMON, ACTUAL, PROVIDER] {
            let proof = p.join("proof.scip");
            let mut bytes = vec![0x12, 2 + path.len() as u8, 0x0a, path.len() as u8];
            bytes.extend_from_slice(path.as_bytes());
            fs::write(&proof, bytes).unwrap();
            let mut db = Store::memory().unwrap();
            index(
                &mut db,
                p,
                "alias",
                &IndexOptions {
                    scip: vec![proof],
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                links(&db.snapshot("alias").unwrap().unwrap()).is_empty(),
                "{path}"
            );
        }
    }
    #[test]
    fn alias_import_name_and_extra_provider_shape_remain_distinct() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        base(p);
        fs::remove_file(p.join(PROVIDER)).unwrap();
        let provider = LOCAL.replace("package demo", "package demo.impl");
        let alias="package demo\n\nimport demo.impl.LocalLock as LockImpl\n\nactual typealias Lock = LockImpl\n";
        put(p, IMPL, &provider);
        put(p, ACTUAL, alias);
        let mut db = Store::memory().unwrap();
        let good = expected(IMPL, "demo.impl::LocalLock", 5);
        assert_eq!(links(&refresh(p, &mut db)), good);
        put(
            p,
            IMPL,
            &provider.replace("fun acquire() {}", "fun acquire() {}\n    val extra = 1"),
        );
        assert!(links(&refresh(p, &mut db)).is_empty());
        put(p, IMPL, &provider);
        let competitor = "src/jvmMain/kotlin/other/LocalLock.kt";
        put(
            p,
            competitor,
            &LOCAL.replace("package demo", "package other"),
        );
        put(
            p,
            ACTUAL,
            &alias.replace(
                "\n\nactual typealias",
                "\nimport other.LocalLock as LockImpl\n\nactual typealias",
            ),
        );
        assert!(links(&refresh(p, &mut db)).is_empty());
        put(p, ACTUAL, alias);
        fs::remove_file(p.join(competitor)).unwrap();
        assert_eq!(links(&refresh(p, &mut db)), good);
        let mut fresh = Store::memory().unwrap();
        assert_eq!(links(&refresh(p, &mut fresh)), good);
    }
}

mod kmp_multi_target {
    use super::*;
    use serde_json::json;

    const COMMON: &str = "src/commonMain/kotlin/demo/policy/Api.kt";
    const JVM: &str = "src/jvmMain/kotlin/demo/policy/Jvm.kt";
    const ANDROID: &str = "src/androidMain/kotlin/demo/policy/Android.kt";
    const CALLER: &str = "src/commonMain/kotlin/app/Caller.kt";
    const SHADOW: &str = "src/commonMain/kotlin/app/Shadow.kt";
    const DECOY: &str = "other/src/jvmMain/kotlin/demo/policy/Independent.kt";
    const BASIS: &str = "kotlin-source-set-declaration";
    const IMPORT_BASIS: &str = "kotlin-common-source-import";
    const EXPECT: &str = "package demo.policy\n\n\
expect fun enabled(count: Int, on: Boolean): Boolean\n\
expect fun longUse(count: Long): Boolean\n\
expect fun label(name: String?): String\n";
    const JVM_SOURCE: &str = "package demo.policy\n\n\
actual fun enabled(count: Int, on: Boolean): Boolean = count > 0 && on\n\
actual fun longUse(count: Long): Boolean = count > 0L\n\
actual fun label(name: String?): String = name ?: \"jvm\"\n";
    const ANDROID_SOURCE: &str = "package demo.policy\n\n\
actual fun enabled(count: Int, on: Boolean): Boolean = count == 0 || on\n\
actual fun longUse(count: Long): Boolean = count == 0L\n\
actual fun label(name: String?): String = name ?: \"android\"\n";
    const INDEPENDENT_SOURCE: &str = "package demo.policy\n\n\
fun enabled(count: Int, on: Boolean): Boolean = count < 0 && on\n\
fun longUse(count: Long): Boolean = count < 0L\n\
fun label(name: String?): String = name ?: \"independent\"\n";
    const CALLER_SOURCE: &str = r#"package app

import demo.policy.enabled as flag
import demo.policy.longUse
import demo.policy.label

fun fixed(): Boolean {
    return flag(2, true)
}
fun fixedFalse(): Boolean {
    val result = flag(0, false)
    return result
}
fun variable(n: Int): Boolean {
    return flag(n, true)
}
fun named(): Boolean {
    return flag(count = 2, on = true)
}
fun longLiteral(): Boolean {
    return longUse(2L)
}
fun nullable(): String {
    return label(null)
}
"#;
    const SHADOW_SOURCE: &str = r#"package app

import demo.policy.enabled as flag

fun shadow(flag: (Int, Boolean) -> Boolean): Boolean {
    return flag(2, true)
}
"#;

    fn put(root: &Path, path: &str, body: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn publish(root: &Path, store: &mut Store) -> Snapshot {
        index(store, root, "multi", &IndexOptions::default()).unwrap();
        store.snapshot("multi").unwrap().unwrap()
    }

    type ActualRow = (String, String, String, u32, u32);
    fn actual_rows(snapshot: &Snapshot) -> BTreeSet<ActualRow> {
        let nodes: BTreeMap<_, _> = snapshot
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        let edges: Vec<_> = snapshot
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == BASIS)
            .collect();
        let rows: BTreeSet<_> = edges
            .iter()
            .map(|e| {
                let (from, to) = (nodes[&e.source], nodes[&e.target]);
                assert_eq!(from.file_path, COMMON);
                assert_eq!(from.kind, "function");
                assert_eq!(to.kind, "function");
                assert_eq!(from.qualified_name, to.qualified_name);
                assert_eq!(e.kind, "references");
                assert_eq!(e.provenance, "heuristic");
                let set = e.metadata["sourceSet"].as_str().unwrap();
                assert_eq!(
                    e.metadata,
                    json!({"basis":BASIS,"synthesizedBy":"kotlin-expect-actual",
                           "sourceSet":set,"runtimeVerified":false,"classpathVerified":false})
                );
                (
                    from.qualified_name.clone(),
                    to.file_path.clone(),
                    set.into(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect();
        assert_eq!(rows.len(), edges.len(), "duplicate source-set reference");
        rows
    }

    fn expected_actuals() -> BTreeSet<ActualRow> {
        ["enabled", "longUse", "label"]
            .into_iter()
            .enumerate()
            .flat_map(|(i, name)| {
                [(JVM, "jvmMain"), (ANDROID, "androidMain")]
                    .into_iter()
                    .map(move |(path, set)| {
                        (
                            format!("demo.policy::{name}"),
                            path.into(),
                            set.into(),
                            (i + 3) as u32,
                            0,
                        )
                    })
            })
            .collect()
    }

    type CallRow = (String, String, String, u32, u32);
    fn call_rows(snapshot: &Snapshot) -> BTreeSet<CallRow> {
        let nodes: BTreeMap<_, _> = snapshot
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        let edges: Vec<_> = snapshot
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == IMPORT_BASIS && e.kind == "calls")
            .collect();
        let rows: BTreeSet<_> = edges
            .iter()
            .map(|e| {
                let (from, to) = (nodes[&e.source], nodes[&e.target]);
                assert_eq!(to.file_path, COMMON, "no platform target inference");
                assert_eq!(e.provenance, "heuristic");
                assert_eq!(
                    e.metadata,
                    json!({"basis":IMPORT_BASIS,"runtimeVerified":false,"classpathVerified":false})
                );
                (
                    from.file_path.clone(),
                    from.name.clone(),
                    to.qualified_name.clone(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect();
        assert_eq!(rows.len(), edges.len(), "duplicate common caller evidence");
        rows
    }

    fn expected_calls() -> BTreeSet<CallRow> {
        BTreeSet::from([
            (
                CALLER.into(),
                "fixed".into(),
                "demo.policy::enabled".into(),
                8,
                11,
            ),
            (
                CALLER.into(),
                "fixedFalse".into(),
                "demo.policy::enabled".into(),
                11,
                17,
            ),
        ])
    }

    fn raw_file(store: &Store, path: &str) -> cg_core::GraphFile {
        let matches: Vec<_> = store
            .raw_cache("multi")
            .unwrap()
            .into_iter()
            .map(|(_, f)| f)
            .filter(|f| f.path == path)
            .collect();
        assert_eq!(matches.len(), 1, "{path}");
        matches.into_iter().next().unwrap()
    }

    fn verify_raw_call_sites(store: &Store) {
        let caller = raw_file(store, CALLER);
        // Positive and conservatively refused constructs are all ordinary
        // Kotlin source calls. The profile does not invent or remove raw sites.
        for (name, line, col) in [
            ("flag", 8, 11),
            ("flag", 11, 17),
            ("flag", 15, 11),
            ("flag", 18, 11),
            ("longUse", 21, 11),
            ("label", 24, 11),
        ] {
            assert_eq!(
                caller
                    .references
                    .iter()
                    .filter(|r| {
                        r.reference_kind == "calls"
                            && r.reference_name == name
                            && r.line == line
                            && r.column == col
                    })
                    .count(),
                1,
                "missing or repeated raw call {name} at {line}:{col}"
            );
        }
        let shadow = raw_file(store, SHADOW);
        assert!(shadow.references.iter().any(|r| {
            r.reference_kind == "calls"
                && r.reference_name == "flag"
                && r.line == 6
                && r.column == 11
        }));
        for f in [caller, shadow, raw_file(store, COMMON)] {
            assert!(
                !f.edges.iter().any(|e| {
                    e.metadata["basis"] == BASIS || e.metadata["basis"] == IMPORT_BASIS
                }),
                "derived source-set evidence must never enter the raw cache"
            );
        }
    }

    fn verify_public_callers(store: &Store, snapshot: &Snapshot) {
        let target = snapshot
            .files
            .iter()
            .find(|f| f.path == COMMON)
            .unwrap()
            .nodes
            .iter()
            .find(|n| n.qualified_name == "demo.policy::enabled")
            .unwrap();
        for operation in ["callers", "impact"] {
            let public = store
                .query(
                    Some("multi"),
                    operation,
                    &json!({"symbol":target.id,"depth":1}),
                )
                .unwrap();
            assert_eq!(public["root"]["id"], target.id);
            assert_eq!(public["truncated"], false);
            let edges = public["edges"].as_array().unwrap();
            for (name, line, col) in [("fixed", 8, 11), ("fixedFalse", 11, 17)] {
                let owner = snapshot
                    .files
                    .iter()
                    .find(|f| f.path == CALLER)
                    .unwrap()
                    .nodes
                    .iter()
                    .find(|n| n.name == name && n.kind == "function")
                    .unwrap();
                assert!(
                    edges.iter().any(|e| {
                        e["from"]["id"] == owner.id
                            && e["to"]["id"] == target.id
                            && e["kind"] == "calls"
                            && e["provenance"] == "heuristic"
                            && e["line"] == json!(line)
                            && e["column"] == json!(col)
                    }),
                    "{operation} missing {name} {line}:{col}: {public}"
                );
            }
        }
    }

    #[test]
    fn common_primitive_alias_calls_and_two_actual_source_sets_remain_distinct() {
        let directory = tempdir().unwrap();
        let root = directory.path();
        for (path, body) in [
            (COMMON, EXPECT),
            (JVM, JVM_SOURCE),
            (ANDROID, ANDROID_SOURCE),
            (CALLER, CALLER_SOURCE),
            (SHADOW, SHADOW_SOURCE),
            (DECOY, INDEPENDENT_SOURCE),
        ] {
            put(root, path, body);
        }
        let mut store = Store::memory().unwrap();
        let baseline = publish(root, &mut store);
        let wanted = expected_actuals();
        assert_eq!(actual_rows(&baseline), wanted);
        assert_eq!(call_rows(&baseline), expected_calls());
        verify_raw_call_sites(&store);
        verify_public_callers(&store, &baseline);
        assert!(baseline.files.iter().all(|f| f.source.is_none()));
        let raw_caller = raw_file(&store, CALLER);
        let raw_shadow = raw_file(&store, SHADOW);
        let raw_common = raw_file(&store, COMMON);

        // Explicit public actual syntax is a legal Kotlin declaration and
        // equivalent visibility. This narrow source certificate recognizes
        // only one modifier, so withhold just that Android declaration.
        // Do not infer platform execution or weaken the source policy.
        put(
            root,
            ANDROID,
            &ANDROID_SOURCE.replace("actual fun enabled", "public actual fun enabled"),
        );
        let changed = publish(root, &mut store);
        let mut reduced = wanted.clone();
        assert!(reduced.remove(&(
            "demo.policy::enabled".into(),
            ANDROID.into(),
            "androidMain".into(),
            3,
            0
        )));
        assert_eq!(actual_rows(&changed), reduced);
        assert_eq!(call_rows(&changed), expected_calls());
        assert_eq!(raw_file(&store, CALLER), raw_caller);
        assert_eq!(raw_file(&store, SHADOW), raw_shadow);
        assert_eq!(raw_file(&store, COMMON), raw_common);
        verify_public_callers(&store, &changed);
        assert_eq!(publish(root, &mut Store::memory().unwrap()), changed);

        put(root, ANDROID, ANDROID_SOURCE);
        let restored = publish(root, &mut store);
        assert_eq!(restored, baseline);
        assert_eq!(publish(root, &mut Store::memory().unwrap()), baseline);
        let noop = index(&mut store, root, "multi", &IndexOptions::default()).unwrap();
        assert!(!noop.published && noop.revision == baseline.revision);
    }
}
