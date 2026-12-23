use cg_core::{GraphFile, Store};
use cg_indexer::{index, IndexOptions};
use std::fs;
use tempfile::tempdir;
const SRC: &str = r#"package sample;
class Config {}
interface Drawable { default void draw() {} }
class Widget implements Drawable { void paint() {} }
class Decoy { void draw() {} void paint() {} }
class Create { static Widget make(Config c) { return new Widget(); } }
class Caller { void run() { /* 🧪 */ Create.make(new Config()).draw(); Create.make(new Config()).paint(); } }
"#;
fn targets<'a>(f: &'a GraphFile) -> Vec<(&'a str, u32, u32)> {
    let mut found: Vec<_> = f
        .edges
        .iter()
        .filter(|e| e.metadata["basis"] == "java-local-static-factory-result")
        .map(|e| {
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.kind, "calls");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let source = f.nodes.iter().find(|n| n.id == e.source).unwrap();
            assert_eq!(source.name, "run");
            (
                f.nodes
                    .iter()
                    .find(|n| n.id == e.target)
                    .unwrap()
                    .qualified_name
                    .as_str(),
                e.line.unwrap(),
                e.column.unwrap(),
            )
        })
        .collect();
    found.sort_unstable();
    found
}
#[test]
fn direct_and_default_targets_exact_caller_utf16_site_and_warm_retraction() {
    let t = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    let src = t.path().join("Main.java");
    fs::write(&src, SRC).unwrap();
    index(&mut s, t.path(), "j", &Default::default()).unwrap();
    let snapshot = s.snapshot("j").unwrap().unwrap();
    let row = SRC.lines().nth(6).unwrap();
    let columns: Vec<_> = row
        .match_indices("Create.make")
        .map(|(i, _)| row[..i].encode_utf16().count() as u32)
        .collect();
    assert_eq!(
        targets(&snapshot.files[0]),
        vec![
            ("sample::Drawable::draw", 7, columns[0]),
            ("sample::Widget::paint", 7, columns[1])
        ]
    );
    fs::write(
        &src,
        SRC.replace("static Widget make", "static Decoy make")
            .replace("return new Widget()", "return new Decoy()"),
    )
    .unwrap();
    index(&mut s, t.path(), "j", &Default::default()).unwrap();
    let snapshot = s.snapshot("j").unwrap().unwrap();
    assert_eq!(
        targets(&snapshot.files[0]),
        vec![
            ("sample::Decoy::draw", 7, columns[0]),
            ("sample::Decoy::paint", 7, columns[1])
        ]
    );
    fs::write(&src, SRC.replace("static Widget make", "Widget make")).unwrap();
    index(&mut s, t.path(), "j", &Default::default()).unwrap();
    assert!(targets(&s.snapshot("j").unwrap().unwrap().files[0]).is_empty());
}
#[test]
fn unknown_receiver_wrong_args_and_ambiguous_names_do_not_bind() {
    let t = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    for (label, txt) in [
        (
            "value shadow",
            SRC.replace("void run()", "void run(Create Create)"),
        ),
        (
            "external super of caller",
            SRC.replace("class Caller {", "class Caller extends External {"),
        ),
        (
            "method type shadow",
            SRC.replace("void run()", "<Create> void run()"),
        ),
        (
            "nested type shadows result",
            SRC.replace("class Caller {", "class Caller { class Widget {}"),
        ),
        (
            "overloaded factory",
            SRC.replace(
                "static Widget make",
                "static Widget make() { return null; } static Widget make",
            ),
        ),
        (
            "inaccessible factory",
            SRC.replace("static Widget make", "private static Widget make"),
        ),
        (
            "different argument type",
            SRC.replace("make(new Config())", "make(new Decoy())"),
        ),
        (
            "array return",
            SRC.replace("make(Config c)", "make(Config c)[]"),
        ),
        (
            "unknown default member",
            SRC.replace("implements Drawable", "implements External")
                .replace(
                    "void paint() {} }\nclass Decoy",
                    "void missing() {} }\nclass Decoy",
                ),
        ),
        ("same-simple-name import", SRC.replace("package sample;","package sample; import other.Create;")),
        ("wrong inheritance kind", SRC.replace("implements Drawable","extends Drawable").replace("void paint() {} }\nclass Decoy","void missing() {} }\nclass Decoy")),
        ("abstract superclass suppresses default", SRC.replace("class Widget implements Drawable { void paint() {} }","abstract class A implements Drawable { public abstract void draw(); } class Widget extends A {}")),
        ("array type",SRC.replace("static Widget make","static Widget[] make")),
        (
            "imported member namespace",
            SRC.replace(
                "package sample;",
                "package sample; import static other.Create.*;",
            ),
        ),
    ] {
        fs::write(t.path().join("Main.java"), txt).unwrap();
        index(&mut s, t.path(), "j", &Default::default()).unwrap();
        assert!(
            targets(&s.snapshot("j").unwrap().unwrap().files[0]).is_empty(),
            "{label}"
        );
    }
}
#[test]
fn same_package_conflict_and_scip_suppress_heuristics_but_other_package_isolated() {
    let t = tempdir().unwrap();
    let input = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    fs::write(t.path().join("Main.java"), SRC).unwrap();
    let other = t.path().join("Other.java");
    for (pkg, n) in [("separate", 2), ("sample", 0), ("separate", 2)] {
        fs::write(&other, format!("package {pkg}; class Widget {{}}")).unwrap();
        index(&mut s, t.path(), "j", &Default::default()).unwrap();
        assert_eq!(
            targets(
                s.snapshot("j")
                    .unwrap()
                    .unwrap()
                    .files
                    .iter()
                    .find(|f| f.path == "Main.java")
                    .unwrap()
            )
            .len(),
            n
        );
    }
    let scip = input.path().join("index.scip");
    fs::write(&scip, b"\x12\x0b\x0a\x09Main.java").unwrap();
    index(
        &mut s,
        t.path(),
        "j",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    let snapshot = s.snapshot("j").unwrap().unwrap();
    assert!(targets(
        snapshot
            .files
            .iter()
            .find(|f| f.path == "Main.java")
            .unwrap()
    )
    .is_empty());
}

#[test]
fn same_unit_package_access_not_a_namesake_or_runtime_promise() {
    let d = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    let head="class Logger { void log() { int a = 1; } }\nclass Use { void run() { Logger lg = new Logger(); lg.log(); } }\n";
    let main = d.path().join("Svc.java");
    fs::write(
        d.path().join("Decoy.java"),
        "package fallback; class Logger { void log() {} }",
    )
    .unwrap();
    for (s, want) in [
        (head.into(), true),
        (head.replace("void log()", "private void log()"), false),
        (
            head.replace(
                "Logger lg = new Logger();",
                "Logger lg = new Logger(); lg = new Logger();",
            ),
            false,
        ),
        (head.replace("void log()", "void log(int n)"), false),
        (
            head.replace("void log()", "private Logger(){} void log()"),
            false,
        ),
        (head.into(), true),
    ] {
        fs::write(&main, &s).unwrap();
        for out in [&mut db, &mut Store::memory().unwrap()] {
            index(out, d.path(), "j", &Default::default()).unwrap();
            let z = out.snapshot("j").unwrap().unwrap();
            let g = z.files.iter().find(|f| f.path == "Svc.java").unwrap();
            let edges: Vec<_> = g
                .edges
                .iter()
                .filter(|e| e.metadata["basis"] == "java-constructed-local-member")
                .collect();
            assert_eq!(edges.len(), usize::from(want), "{s}");
            if let Some(e) = edges.first() {
                assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
                assert!(g
                    .nodes
                    .iter()
                    .any(|n| n.id == e.target && n.qualified_name == "Logger::log"));
            }
        }
    }
    let d2 = tempdir().unwrap();
    let scip = d2.path().join("proof.scip");
    fs::write(&scip, b"\x12\x0a\x0a\x08Svc.java").unwrap();
    index(
        &mut db,
        d.path(),
        "j",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(db
        .snapshot("j")
        .unwrap()
        .unwrap()
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .all(|e| e.metadata["basis"] != "java-constructed-local-member"));
}
