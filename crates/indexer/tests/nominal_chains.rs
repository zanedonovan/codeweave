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

mod local_receiver_cases {
    use super::*;
    const PY:&str="class Logger:\n    def log(self):\n        return 1\nclass Other:\n    def log(self):\n        return 2\ndef use():\n    lg = Logger()\n    return lg.log()\n";
    const RS:&str="pub struct Logger { n: i32 }\nimpl Logger { pub fn log(&self) -> i32 { self.n } }\npub struct Other { n:i32 }\nimpl Other { pub fn log(&self) -> i32 { self.n } }\npub fn use_it() -> i32 { let lg = Logger { n: 1 }; lg.log() }\npub fn borrowed(o: &Other) -> i32 { o.log() }\n";
    const CS:&str="class Logger { public void Log() { int a = 1; } }\nclass Use { void Run() { var lg = new Logger(); lg.Log(); } }\n";
    fn target(g: &GraphFile, caller: &str, basis: &str) -> Vec<(String, Option<String>)> {
        let ns: std::collections::BTreeMap<_, _> = g.nodes.iter().map(|n| (&n.id, n)).collect();
        g.edges
            .iter()
            .filter(|e| e.metadata["basis"] == basis && ns[&e.source].name == caller)
            .map(|e| {
                (
                    ns[&e.target].qualified_name.clone(),
                    e.dispatch_semantics().map(str::to_owned),
                )
            })
            .collect()
    }
    #[test]
    fn explicit_local_receivers_retarget_or_retract_and_match_a_fresh_snapshot() {
        for (ext, base, caller, basis, good, alt, bad, virtual_) in [
            (
                "py",
                PY,
                "use",
                "python-constructed-local-member",
                "Logger::log",
                PY.replace("= Logger()", "= Other()"),
                PY.replace("return lg.log()", "lg = Other()\n    return lg.log()"),
                true,
            ),
            (
                "rs",
                RS,
                "use_it",
                "rust-local-inherent-receiver",
                "Logger::log",
                RS.replace("let lg = Logger", "let lg = Other"),
                RS.replace("lg.log()", "{ let lg = Other{n:2}; lg.log() }"),
                false,
            ),
            (
                "cs",
                CS,
                "Run",
                "local-nominal-declaration",
                "Logger::Log",
                CS.replace("Logger", "Other"),
                CS.replace("public void Log", "private void Log"),
                false,
            ),
        ] {
            let d = tempdir().unwrap();
            let f = format!("app.{ext}");
            let mut db = Store::memory().unwrap();
            for (s, want) in [
                (base, Some(good)),
                (
                    &alt,
                    Some(if ext == "cs" {
                        "Other::Log"
                    } else {
                        "Other::log"
                    }),
                ),
                (&bad, None),
                (base, Some(good)),
            ] {
                fs::write(d.path().join(&f), s).unwrap();
                let g = snapshot(&mut db, d.path(), &f);
                let w = target(&g, caller, basis);
                assert_eq!(
                    w,
                    want.into_iter()
                        .map(|v| (v.to_string(), virtual_.then(|| "possible-virtual".into())))
                        .collect::<Vec<_>>(),
                    "{s}"
                );
                assert_eq!(
                    w,
                    target(
                        &snapshot(&mut Store::memory().unwrap(), d.path(), &f),
                        caller,
                        basis
                    )
                );
                if ext == "rs" && s == base {
                    assert_eq!(
                        target(&g, "borrowed", basis),
                        vec![("Other::log".into(), None)]
                    )
                }
            }
        }
    }
    #[test]
    fn descriptors_wrong_signatures_and_shadowing_do_not_prove_a_method() {
        for (ext, s, caller, basis) in [
            (
                "py",
                PY.replace("def log(self):", "@staticmethod\n    def log():"),
                "use",
                "python-constructed-local-member",
            ),
            (
                "py",
                PY.replace("def use():", "def use(Logger):"),
                "use",
                "python-constructed-local-member",
            ),
            (
                "py",
                format!("{PY}\nLogger.log = Other.log\n"),
                "use",
                "python-constructed-local-member",
            ),
            (
                "rs",
                RS.replace("fn log(&self)", "fn log(&mut self)"),
                "borrowed",
                "rust-local-inherent-receiver",
            ),
            (
                "rs",
                RS.replace("n: 1", "absent: 1"),
                "use_it",
                "rust-local-inherent-receiver",
            ),
            (
                "rs",
                format!("use std::fmt::Display;\n{RS}"),
                "borrowed",
                "rust-local-inherent-receiver",
            ),
            (
                "rs",
                RS.replace("pub fn log", "#[cfg(any())] pub fn log"),
                "use_it",
                "rust-local-inherent-receiver",
            ),
            (
                "cs",
                CS.replace("void Log()", "static void Log()"),
                "Run",
                "local-nominal-declaration",
            ),
            (
                "cs",
                CS.replace("void Log()", "void Log(int a)"),
                "Run",
                "local-nominal-declaration",
            ),
            (
                "cs",
                CS.replace("lg.Log();", "lg = new Logger(); lg.Log();"),
                "Run",
                "local-nominal-declaration",
            ),
        ] {
            let d = tempdir().unwrap();
            let f = format!("app.{ext}");
            fs::write(d.path().join(&f), s).unwrap();
            assert!(target(
                &snapshot(&mut Store::memory().unwrap(), d.path(), &f),
                caller,
                basis
            )
            .is_empty());
        }
    }
    #[test]
    fn observed_replacement_and_contextual_var_shadow_retract_and_restore() {
        let d = tempdir().unwrap();
        let mut db = Store::memory().unwrap();
        for extra in [
            "",
            "\ndef patch(o):\n    setattr(o, 'log', lambda:0)\n",
            "\ndef patch(o):\n    delattr(o, 'log')\n",
            "",
        ] {
            fs::write(d.path().join("a.py"), format!("{PY}{extra}")).unwrap();
            let g = snapshot(&mut db, d.path(), "a.py");
            assert_eq!(
                !target(&g, "use", "python-constructed-local-member").is_empty(),
                extra.is_empty()
            );
        }
        fs::write(d.path().join("g.cs"), CS).unwrap();
        for sibling in [
            "// harmless\n",
            "class var {}\n",
            "global using var = System.String;\n",
            "// restored\n",
        ] {
            fs::write(d.path().join("Other.cs"), sibling).unwrap();
            let g = snapshot(&mut db, d.path(), "g.cs");
            assert_eq!(
                !target(&g, "Run", "local-nominal-declaration").is_empty(),
                sibling.starts_with("//")
            );
        }
    }
    #[test]
    fn covered_source_cannot_add_a_native_local_method() {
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
        let repo = d.path().join("repo");
        fs::create_dir(&repo).unwrap();
        let mut docs = vec![];
        for (p, s) in [("a.py", PY), ("b.rs", RS), ("c.cs", CS)] {
            fs::write(repo.join(p), s).unwrap();
            docs.push(Doc {
                path: p.into(),
                text: s.into(),
                encoding: 1,
            })
        }
        let scip = d.path().join("proof.scip");
        fs::write(&scip, Idx { documents: docs }.encode_to_vec()).unwrap();
        let mut db = Store::memory().unwrap();
        index(
            &mut db,
            &repo,
            "s",
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        for f in db.snapshot("s").unwrap().unwrap().files {
            assert!(f.edges.iter().all(|e| !matches!(
                e.metadata["basis"].as_str(),
                Some(
                    "rust-local-inherent-receiver"
                        | "python-constructed-local-member"
                        | "local-nominal-declaration"
                )
            )));
        }
    }
}
