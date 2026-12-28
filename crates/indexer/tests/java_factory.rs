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

#[test]
fn split_original_java_conformance_resolves_only_the_declared_sibling_and_retracts() {
    let t = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let run = |s: &mut Store| {
        index(s, t.path(), "j", &Default::default()).unwrap();
        let graph = s.snapshot("j").unwrap().unwrap();
        let main = graph.files.iter().find(|f| f.path == "Main.java").unwrap();
        let mut targets = main
            .edges
            .iter()
            .filter(|e| {
                e.kind == "calls"
                    && main
                        .nodes
                        .iter()
                        .any(|n| n.name == "run" && n.id == e.source)
            })
            .filter_map(|e| {
                graph
                    .files
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .find(|n| n.id == e.target)
                    .filter(|n| n.name == "draw")
                    .map(|n| {
                        (
                            n.qualified_name.clone(),
                            e.metadata["basis"].as_str().unwrap_or("").to_owned(),
                            e.metadata["runtimeVerified"].clone(),
                        )
                    })
            })
            .collect::<Vec<_>>();
        targets.sort_by(|a, b| a.0.cmp(&b.0));
        targets
    };
    for (name, relation, declaration) in [
        ("Base", "extends", "class Base { void draw() {} }\n"),
        (
            "Drawable",
            "implements",
            "interface Drawable { default void draw() {} }\n",
        ),
    ] {
        let parent = t.path().join(format!("{name}.java"));
        let main = t.path().join("Main.java");
        let caller = format!("class Widget {relation} {name} {{}}\nclass Decoy {{ void draw() {{}} }}\nclass Factory {{ static Widget create() {{ return new Widget(); }} }}\nclass Caller {{\n    void run() {{ Factory.create().draw(); }}\n}}\n");
        fs::write(&main, &caller).unwrap();
        fs::write(&parent, declaration).unwrap();
        let wanted = vec![(
            format!("{name}::draw"),
            "java-sibling-static-factory-result".to_owned(),
            serde_json::json!(false),
        )];
        assert_eq!(run(&mut store), wanted);
        assert_eq!(run(&mut Store::memory().unwrap()), wanted);
        fs::write(t.path().join("Duplicate.java"), declaration).unwrap();
        assert!(run(&mut store).is_empty());
        fs::remove_file(t.path().join("Duplicate.java")).unwrap();
        assert_eq!(run(&mut store), wanted);
        fs::write(
            &main,
            caller.replace("{}\nclass Decoy", "{ public void draw() {} }\nclass Decoy"),
        )
        .unwrap();
        let own = run(&mut store);
        assert_eq!(own.len(), 1);
        assert_eq!(own[0].0, "Widget::draw");
        assert_eq!(own[0].1, "java-local-static-factory-result");
        fs::write(
            &main,
            caller.replace(
                "{}\nclass Decoy",
                "{ public void draw(int x) {} }\nclass Decoy",
            ),
        )
        .unwrap();
        assert!(run(&mut store).is_empty());
        fs::write(&main, &caller).unwrap();
        // Both compiler ownership endpoints independently block a heuristic.
        for path in ["Main.java", &format!("{name}.java")] {
            let scip_file = tempfile::NamedTempFile::new().unwrap();
            let mut proto = vec![0x12, (path.len() + 2) as u8, 0x0a, path.len() as u8];
            proto.extend(path.as_bytes());
            fs::write(scip_file.path(), proto).unwrap();
            let mut scip = Store::memory().unwrap();
            index(
                &mut scip,
                t.path(),
                "j",
                &IndexOptions {
                    scip: vec![scip_file.path().into()],
                    ..Default::default()
                },
            )
            .unwrap();
            let snap = scip.snapshot("j").unwrap().unwrap();
            assert!(snap
                .files
                .iter()
                .flat_map(|f| &f.edges)
                .all(|e| e.metadata["basis"] != "java-sibling-static-factory-result"));
        }
        fs::remove_file(&parent).unwrap();
        assert!(run(&mut store).is_empty());
        assert!(run(&mut Store::memory().unwrap()).is_empty());
        fs::create_dir_all(t.path().join("other")).unwrap();
        fs::write(
            t.path().join("other").join(format!("{name}.java")),
            declaration,
        )
        .unwrap();
        assert!(run(&mut store).is_empty());
        fs::remove_dir_all(t.path().join("other")).unwrap();
        fs::write(&parent, format!("package foreign; {declaration}")).unwrap();
        assert!(run(&mut store).is_empty());
        fs::write(&parent, declaration).unwrap();
        assert_eq!(run(&mut store), wanted);
        fs::remove_file(&parent).unwrap();
    }
}

#[test]
fn sibling_conformance_walks_a_unique_named_package_chain_but_never_skips_an_opaque_member() {
    let t = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let main = t.path().join("Main.java");
    let middle = t.path().join("Middle.java");
    let base = t.path().join("Base.java");
    let caller = "package sample; class Widget extends Middle {} class Decoy { void draw() {} } class Factory { static Widget create() { return new Widget(); } } class Caller { void run() { Factory.create().draw(); } }";
    fs::write(&main, caller).unwrap();
    fs::write(&base, "package sample; class Base { void draw() {} }").unwrap();
    let targets = |s: &mut Store| {
        index(s, t.path(), "j", &Default::default()).unwrap();
        let graph = s.snapshot("j").unwrap().unwrap();
        graph
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "java-sibling-static-factory-result")
            .map(|e| {
                graph
                    .files
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .find(|n| n.id == e.target)
                    .unwrap()
                    .qualified_name
                    .clone()
            })
            .collect::<Vec<_>>()
    };
    fs::write(&middle, "package sample; class Middle extends Base {}").unwrap();
    assert_eq!(targets(&mut store), vec!["sample::Base::draw"]);
    for code in [
        "package sample; class Middle extends Base { private void draw() {} }",
        "package sample; class Middle extends Base { void draw(int x) {} }",
        "package sample; abstract class Middle extends Base { abstract void draw(); }",
        "package sample; class Middle extends Widget {}",
        "package sample; import other.Base; class Middle extends Base {}",
        "package foreign; class Middle extends Base {}",
    ] {
        fs::write(&middle, code).unwrap();
        assert!(targets(&mut store).is_empty(), "{code}");
        assert!(targets(&mut Store::memory().unwrap()).is_empty(), "{code}");
    }
    fs::write(
        &middle,
        "package sample; class Middle extends Base { void draw() {} }",
    )
    .unwrap();
    assert_eq!(targets(&mut store), vec!["sample::Middle::draw"]);
    fs::write(&middle, "package sample; class Middle extends Base {}").unwrap();
    assert_eq!(targets(&mut store), vec!["sample::Base::draw"]);
}

#[test]
fn omitted_same_directory_java_sources_retract_shared_candidates_without_changing_local_edges() {
    let t = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    fs::write(t.path().join("Main.java"), "class Widget extends Base {} class Factory { static Widget create() { return new Widget(); } } class Caller { void run() { Factory.create().draw(); } } class Own { void draw() {} } class OwnFactory { static Own make() { return new Own(); } } class OwnCaller { void run() { OwnFactory.make().draw(); } }").unwrap();
    fs::write(t.path().join("Base.java"), "class Base { void draw() {} }").unwrap();
    let run = |db: &mut Store, options: &IndexOptions| {
        index(db, t.path(), "j", options).unwrap();
        let graph = db.snapshot("j").unwrap().unwrap();
        let count = |basis: &str| {
            graph
                .files
                .iter()
                .flat_map(|f| &f.edges)
                .filter(|e| e.metadata["basis"] == basis)
                .count()
        };
        (
            graph.revision.clone(),
            count("java-sibling-static-factory-result"),
            count("java-local-static-factory-result"),
        )
    };
    let normal = IndexOptions::default();
    let partial = IndexOptions {
        allow_parse_errors: true,
        ..Default::default()
    };
    let excluded = IndexOptions {
        excludes: vec!["Duplicate.java".into()],
        ..Default::default()
    };
    let baseline = run(&mut store, &normal);
    assert_eq!((baseline.1, baseline.2), (1, 1));
    let oversize = vec![b' '; 4 * 1024 * 1024 + 1];
    for (bytes, options) in [
        (b"class Base { void draw() {".as_slice(), &partial),
        (b"\0\xff", &normal),
        (oversize.as_slice(), &normal),
        (b"class Base { void draw() {} }", &excluded),
    ] {
        let omitted = t.path().join("Duplicate.java");
        fs::write(&omitted, bytes).unwrap();
        let warm = run(&mut store, options);
        assert_eq!((warm.1, warm.2), (0, 1));
        assert_ne!(baseline.0, warm.0);
        assert_eq!(warm, run(&mut Store::memory().unwrap(), options));
        fs::remove_file(&omitted).unwrap();
        assert_eq!(baseline, run(&mut store, &normal));
    }
}
