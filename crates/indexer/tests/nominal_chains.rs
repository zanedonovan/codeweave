use cg_core::{GraphFile, Store};
use cg_indexer::{index, IndexOptions};
use std::{collections::BTreeSet, fs, path::Path};
use tempfile::tempdir;
macro_rules! src {
    ($n:literal) => {
        include_str!(concat!("fixtures/nominal_chains/", $n))
    };
}
const SW: &str = src!("swift-factory.swift");
const SWA: &str = src!("swift-args.swift");
const DA: &str = src!("dart-static.dart");
const DN: &str = src!("dart-named.dart");
const DI: &str = src!("dart-inherit.dart");
const AL: &str = src!("dart-allocate.dart");
const CS: &str = src!("csharp-create-accessible.cs");
const CA: &str = src!("csharp-config-accessible.cs");
fn ids(g: &GraphFile) -> BTreeSet<(String, String, String)> {
    let ids: std::collections::BTreeMap<_, _> =
        g.nodes.iter().map(|n| (&n.id, &n.qualified_name)).collect();
    g.edges
        .iter()
        .filter(|e| e.metadata["basis"] == "local-nominal-declaration")
        .map(|e| {
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.provenance, "heuristic");
            (
                ids[&e.source].to_string(),
                e.kind.clone(),
                ids[&e.target].to_string(),
            )
        })
        .collect()
}
fn snapshot(db: &mut Store, root: &Path, path: &str) -> GraphFile {
    index(db, root, "sample", &IndexOptions::default()).unwrap();
    db.snapshot("sample")
        .unwrap()
        .unwrap()
        .files
        .into_iter()
        .find(|f| f.path == path)
        .unwrap()
}
fn test(src: &str, ext: &str, caller: &str, expected: &[(&str, &str)]) {
    let tmp = tempdir().unwrap();
    let path = format!("Main.{ext}");
    fs::write(tmp.path().join(&path), src).unwrap();
    let g = snapshot(&mut Store::memory().unwrap(), tmp.path(), &path);
    let wanted = expected
        .iter()
        .map(|(k, n)| (caller.into(), k.to_string(), n.to_string()))
        .collect();
    assert_eq!(ids(&g), wanted, "{src}");
}
#[test]
fn unchanged_local_swift_and_dart_sources_and_repaired_csharp_targets() {
    for (s, ext, caller, wanted) in [
        (SW, "swift", "runCaller", vec![("calls", "Foo::draw")]),
        (
            SWA,
            "swift",
            "runCaller",
            vec![("calls", "Foo::draw"), ("calls", "Foo::render")],
        ),
        (src!("swift-miss.swift"), "swift", "runCaller", vec![]),
        (DA, "dart", "run", vec![("calls", "Bar::doIt")]),
        (DN, "dart", "run", vec![("calls", "Foo::ship")]),
        (
            src!("dart-ctor.dart"),
            "dart",
            "run",
            vec![("calls", "Bar::doIt")],
        ),
        (DI, "dart", "run", vec![("calls", "Base::render")]),
        (AL, "dart", "run", vec![("instantiates", "Widget")]),
        (src!("dart-miss.dart"), "dart", "run", vec![]),
        (CS, "cs", "Caller::Run", vec![("calls", "Foo::Bar")]),
        (CA, "cs", "Caller::Run", vec![("calls", "Foo::Build")]),
        (src!("csharp-create.cs"), "cs", "Caller::Run", vec![]),
        (src!("csharp-config.cs"), "cs", "Caller::Run", vec![]),
    ] {
        test(s, ext, caller, &wanted)
    }
}
#[test]
fn there_is_no_call_on_a_name_match_inaccessible_member_wrong_type_or_shadow() {
    for (ext, s) in [
        ("cs", CS.replace("public void Bar", "private void Bar")),
        ("cs", CS.replace("public static Foo", "public Foo")),
        ("cs", CA.replace("new Config()", "new Caller()")),
        ("cs", CS.replace("void Run()", "void Run(Foo Foo)")),
        (
            "cs",
            CS.replace(
                "public void Bar()",
                "public void Bar(int x) {} public void Bar()",
            ),
        ),
        (
            "swift",
            SW.replace("    func draw()", "    private func draw()"),
        ),
        ("swift", SW.replace("static func make()", "func make()")),
        ("swift", SW.replace("class Foo {", "@MainActor class Foo {")),
        ("swift", SW.replace("-> Foo {", "-> Foo? {")),
        ("swift", SW.replace("() -> Foo {", "() throws -> Foo {")),
        (
            "cs",
            CS.replace("class Caller {", "class Caller : UnknownBase {"),
        ),
        ("cs", CS.replace("public static Foo", "static Foo")),
        (
            "swift",
            SW.replace("func runCaller()", "func runCaller(Foo: Foo)"),
        ),
        (
            "swift",
            SW.replace(
                "    func draw()",
                "    func draw(_ x: Int) {}\n    func draw()",
            ),
        ),
        ("dart", DA.replace("static Bar makeBar", "Bar makeBar")),
        ("dart", DA.replace("void run()", "void run(Foo Foo)")),
        (
            "dart",
            DA.replace("static Bar makeBar()", "static dynamic makeBar()"),
        ),
        ("dart", DI.replace("extends Base", "extends DecoyMissing")),
        ("dart", AL.replace("Widget(3);", "Widget('three');")),
        (
            "dart",
            AL.replace("class Widget", "class int {}\nclass Widget"),
        ),
        (
            "dart",
            DN.replace("factory Foo.create()", "factory Foo.other()"),
        ),
    ] {
        test(&s, ext, "", &[])
    }
}
#[test]
fn swift_arguments_labels_and_constructor_eligibility_are_not_just_spellings() {
    let named = SWA
        .replace("build(_ c", "build(value c")
        .replace("Foo.build(Config())", "Foo.build(value: Config())");
    test(
        &named,
        "swift",
        "runCaller",
        &[("calls", "Foo::draw"), ("calls", "Foo::render")],
    );
    for invalid in [
        named.replace("value: Config()", "wrong: Config()"),
        named.replace("value: Config()", "value: Foo()"),
        named.replace("class Config {}", "class Config { private init() {} }"),
        named.replace("class Config {}", "class Config { init?() {} }"),
        named.replace("class Config {}", "class Config { init() throws {} }"),
        named.replace(
            "class Config {}",
            "class Config { let id: Int; init(id: Int) { self.id = id } }",
        ),
    ] {
        test(&invalid, "swift", "runCaller", &[("calls", "Foo::draw")]);
    }
}
#[test]
fn retained_declared_nominal_target_warm_rebinding_and_unicode_site() {
    let d = tempdir().unwrap();
    let p = d.path().join("Main.dart");
    let mut db = Store::memory().unwrap();
    let src = DA.replace("  Foo.makeBar()", "  /*🪴*/ Foo.makeBar()");
    fs::write(&p, &src).unwrap();
    let g = snapshot(&mut db, d.path(), "Main.dart");
    let e = g
        .edges
        .iter()
        .find(|e| e.metadata["basis"] == "local-nominal-declaration")
        .unwrap();
    let l = src.lines().find(|v| v.contains("/*")).unwrap();
    assert_eq!(
        Some(l[..l.rfind('(').unwrap()].encode_utf16().count() as u32),
        e.column
    );
    let changed = src.replace(
        "static Bar makeBar() => Bar()",
        "static Decoy makeBar() => Decoy()",
    );
    fs::write(&p, &changed).unwrap();
    let g = snapshot(&mut db, d.path(), "Main.dart");
    assert!(ids(&g).contains(&("run".into(), "calls".into(), "Decoy::doIt".into())));
    fs::write(d.path().join("Other.dart"), "class Decoy {}\n").unwrap();
    assert!(ids(&snapshot(&mut db, d.path(), "Main.dart")).is_empty());
}
#[test]
fn authoritative_scip_document_suppresses_noncompiler_source_dispatch() {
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
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("Main.swift"), SW).unwrap();
    let mut db = Store::memory().unwrap();
    assert_eq!(ids(&snapshot(&mut db, &root, "Main.swift")).len(), 1);
    let scip = d.path().join("test.scip");
    fs::write(
        &scip,
        Idx {
            documents: vec![Doc {
                path: "Main.swift".into(),
                text: SW.into(),
                encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    index(
        &mut db,
        &root,
        "sample",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(ids(&db.snapshot("sample").unwrap().unwrap().files[0]).is_empty());
}
#[test]
fn same_owner_default_private_and_sibling_extension_ambiguity() {
    let src="class Foo { static Foo Create(){return new Foo();} void Bar(){} void Run(){Foo.Create().Bar();} }\n";
    test(src, "cs", "Foo::Run", &[("calls", "Foo::Bar")]);
    let t = tempdir().unwrap();
    let mut db = Store::memory().unwrap();
    fs::write(t.path().join("Main.swift"), SW).unwrap();
    assert_eq!(ids(&snapshot(&mut db, t.path(), "Main.swift")).len(), 1);
    fs::write(
        t.path().join("Extension.swift"),
        "extension Foo { func draw(_ n:Int) {} }\n",
    )
    .unwrap();
    assert!(ids(&snapshot(&mut db, t.path(), "Main.swift")).is_empty());
}
