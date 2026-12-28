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

mod ruby_dart_local {
    use super::*;
    const RUBY: &str =
        "class Logger\n  def log\n    1\n  end\nend\ndef use\n  lg = Logger.new\n  lg.log\nend\n";
    const DART: &str = "class Logger { int log() { return 1; } }\nint use() { var lg = Logger(); return lg.log(); }\n";
    const TYPED: &str = "class Logger { int log() { return 1; } }\nclass Other { int log() { return 2; } }\nint useIt(Logger lg) { return lg.log(); }\nint useOther(Other o) { return o.log(); }\n";
    const RUBY_BASIS: &str = "ruby-local-constructed-receiver";
    const DART_BASIS: &str = "dart-local-declared-receiver";
    type Row = (String, String, u32, u32);
    fn rows(f: &GraphFile, basis: &str) -> BTreeSet<Row> {
        let map: std::collections::BTreeMap<_, _> =
            f.nodes.iter().map(|n| (&n.id, &n.qualified_name)).collect();
        f.edges
            .iter()
            .filter(|e| e.metadata["basis"] == basis)
            .map(|e| {
                assert_eq!(e.kind, "calls");
                assert_eq!(e.provenance, "heuristic");
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
                (
                    map[&e.source].to_string(),
                    map[&e.target].to_string(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect()
    }
    fn row(a: &str, b: &str, line: u32, col: u32) -> Row {
        (a.into(), b.into(), line, col)
    }
    fn put(root: &Path, name: &str, s: &str) {
        fs::write(root.join(name), s).unwrap();
    }
    #[test]
    fn ruby_actual_constructed_receiver_preserves_instantiation_and_exact_method_site() {
        let d = tempdir().unwrap();
        let p = d.path();
        let mut store = Store::memory().unwrap();
        put(p, "svc.rb", RUBY);
        let got = snapshot(&mut store, p, "svc.rb");
        assert_eq!(
            rows(&got, RUBY_BASIS),
            BTreeSet::from([row("use", "Logger::log", 8, 2)])
        );
        let caller = got
            .nodes
            .iter()
            .find(|n| n.qualified_name == "use")
            .unwrap();
        let ty = got
            .nodes
            .iter()
            .find(|n| n.qualified_name == "Logger")
            .unwrap();
        let inst: Vec<_> = got
            .edges
            .iter()
            .filter(|e| e.kind == "instantiates" && e.source == caller.id && e.target == ty.id)
            .collect();
        assert_eq!(inst.len(), 1);
        assert_eq!((inst[0].line, inst[0].column), (Some(7), Some(7)));
        let extra = "class Other\n  def log\n    2\n  end\nend\ndef useOther\n  o = Other.new\n  o.log\nend\n";
        // Separate same-named member in the same source, not a global lookup.
        put(p, "svc.rb", &format!("{RUBY}{extra}"));
        let got = snapshot(&mut store, p, "svc.rb");
        assert_eq!(
            rows(&got, RUBY_BASIS),
            BTreeSet::from([
                row("use", "Logger::log", 8, 2),
                row("useOther", "Other::log", 17, 2)
            ])
        );
    }
    #[test]
    fn ruby_visible_mutation_constructor_and_binding_withhold_then_restore() {
        let d = tempdir().unwrap();
        let p = d.path();
        let mut store = Store::memory().unwrap();
        put(p, "svc.rb", RUBY);
        let base = rows(&snapshot(&mut store, p, "svc.rb"), RUBY_BASIS);
        assert_eq!(base.len(), 1);
        for extra in [
            "class Logger\n  def log; 2; end\nend\n",
            "def Logger.new; Other.new; end\n",
            "Logger.class_eval { define_method(:log) { 2 } }\n",
            "require 'opaque'\n",
            "Logger, Other = Other, Logger\n",
            "Logger ||= Other\n",
            "Logger += 1\n",
            "for Logger in [Other]; end\n",
        ] {
            put(p, "patch.rb", extra);
            let graph = snapshot(&mut store, p, "svc.rb");
            assert!(rows(&graph, RUBY_BASIS).is_empty(), "{extra}");
            fs::remove_file(p.join("patch.rb")).unwrap();
            assert_eq!(rows(&snapshot(&mut store, p, "svc.rb"), RUBY_BASIS), base);
        }
        for altered in [
            RUBY.replace("  def log", "  private\n  def log"),
            RUBY.replace("  def log", "  def initialize; end\n  def log"),
            RUBY.replace("  lg.log", "  lg = Logger.new\n  lg.log"),
            RUBY.replace("lg.log", "lg.log(1)"),
            RUBY.replace("lg.log", "lg&.log"),
            RUBY.replace("def use\n", "def use(lg)\n"),
            RUBY.replace("class Logger\n", "class Logger < Unknown\n"),
        ] {
            put(p, "svc.rb", &altered);
            assert!(
                rows(&snapshot(&mut store, p, "svc.rb"), RUBY_BASIS).is_empty(),
                "{altered}"
            );
        }
        put(p, "svc.rb", RUBY);
        let warm = snapshot(&mut store, p, "svc.rb");
        let fresh = snapshot(&mut Store::memory().unwrap(), p, "svc.rb");
        assert_eq!(rows(&warm, RUBY_BASIS), rows(&fresh, RUBY_BASIS));
        assert_eq!(rows(&warm, RUBY_BASIS), base);
    }
    #[test]
    fn dart_actual_fresh_local_and_typed_parameters_route_only_to_their_owner() {
        let d = tempdir().unwrap();
        let p = d.path();
        let mut store = Store::memory().unwrap();
        put(p, "svc.dart", DART);
        let f = snapshot(&mut store, p, "svc.dart");
        assert_eq!(
            rows(&f, DART_BASIS),
            BTreeSet::from([row("use", "Logger::log", 2, 44)])
        );
        put(p, "svc.dart", TYPED);
        let f = snapshot(&mut store, p, "svc.dart");
        assert_eq!(
            rows(&f, DART_BASIS),
            BTreeSet::from([
                row("useIt", "Logger::log", 3, 36),
                row("useOther", "Other::log", 4, 36)
            ])
        );
        let changed = TYPED.replace("useIt(Logger lg)", "useIt(Other lg)");
        put(p, "svc.dart", &changed);
        let f = snapshot(&mut store, p, "svc.dart");
        assert_eq!(
            rows(&f, DART_BASIS),
            BTreeSet::from([
                row("useIt", "Other::log", 3, 35),
                row("useOther", "Other::log", 4, 36)
            ])
        );
    }
    #[test]
    fn dart_nullable_dynamic_rebound_or_unproved_constructor_withhold_then_restore() {
        let d = tempdir().unwrap();
        let p = d.path();
        let mut store = Store::memory().unwrap();
        put(p, "svc.dart", DART);
        let base = rows(&snapshot(&mut store, p, "svc.dart"), DART_BASIS);
        assert_eq!(base.len(), 1);
        for bad in [
            DART.replace("var lg = Logger();", "var lg = Logger(); lg = Logger();"),
            DART.replace("class Logger {", "class Logger { Logger.named();"),
            DART.replace("int log()", "int log(int arg)"),
            DART.replace("int log()", "int log<T>()"),
            DART.replace("int log()", "int? log()"),
            DART.replace("int log() {", "int log() async {"),
            DART.replace("int log() { return 1; }", "String log() { return 'a'; }"),
            DART.replace("lg.log()", "lg.log(1)"),
            DART.replace("class Logger {", "class Logger extends Unknown {"),
            DART.replace("var lg = Logger()", "var lg = Logger(7)"),
            format!(
                "{}\nclass Other {{ static int log() {{ return 2; }} }}",
                DART.replace("return lg.log();", "return Other.log();")
            ),
        ] {
            put(p, "svc.dart", &bad);
            assert!(
                rows(&snapshot(&mut store, p, "svc.dart"), DART_BASIS).is_empty(),
                "{bad}"
            );
        }
        for bad in [
            TYPED.replace("Logger lg", "Logger? lg"),
            TYPED.replace("Logger lg", "dynamic lg"),
            TYPED.replace("Logger lg", "{required Logger lg}"),
            TYPED
                .replace("Logger lg", "Logger lg")
                .replace("return lg.log();", "lg = Logger(); return lg.log();"),
        ] {
            put(p, "svc.dart", &bad);
            let f = snapshot(&mut store, p, "svc.dart");
            assert!(
                !rows(&f, DART_BASIS).iter().any(|r| r.0 == "useIt"),
                "{bad}"
            );
        }
        put(p, "svc.dart", DART);
        put(p, "decoy.dart", "class Logger { int log() { return 2; } }");
        assert!(rows(&snapshot(&mut store, p, "svc.dart"), DART_BASIS).is_empty());
        fs::remove_file(p.join("decoy.dart")).unwrap();
        let warm = snapshot(&mut store, p, "svc.dart");
        let fresh = snapshot(&mut Store::memory().unwrap(), p, "svc.dart");
        assert_eq!(rows(&warm, DART_BASIS), rows(&fresh, DART_BASIS));
        assert_eq!(rows(&warm, DART_BASIS), base);
    }
    #[test]
    fn ruby_and_dart_compiler_owned_source_never_gets_possible_local_edges() {
        let d = tempdir().unwrap();
        let p = d.path();
        put(p, "svc.rb", RUBY);
        put(p, "svc.dart", DART);
        let mut db = Store::memory().unwrap();
        let proof = p.join("proof.scip");
        for (path, basis) in [("svc.rb", RUBY_BASIS), ("svc.dart", DART_BASIS)] {
            let mut bytes = vec![0x12, 2 + path.len() as u8, 0x0a, path.len() as u8];
            bytes.extend(path.as_bytes());
            fs::write(&proof, bytes).unwrap();
            let mut authority = Store::memory().unwrap();
            index(
                &mut authority,
                p,
                "sample",
                &IndexOptions {
                    scip: vec![proof.clone()],
                    ..Default::default()
                },
            )
            .unwrap();
            let snap = authority.snapshot("sample").unwrap().unwrap();
            let f = snap.files.iter().find(|f| f.path == path).unwrap();
            assert!(rows(f, basis).is_empty());
        }
        fs::remove_file(proof).unwrap();
        assert_eq!(rows(&snapshot(&mut db, p, "svc.rb"), RUBY_BASIS).len(), 1);
        assert_eq!(rows(&snapshot(&mut db, p, "svc.dart"), DART_BASIS).len(), 1);
    }
}

#[test]
fn ruby_explicit_local_mixin_warm_fresh_and_impact() {
    const MODEL: &str = "require_relative 'concerns'\nclass Model\n  include Trackable\n  prepend Cacheable\n  extend Loggable\nend\n";
    const CONCERNS: &str = "module Trackable\n  def track; end\nend\n\nmodule Cacheable\n  def cache; end\nend\n\nmodule Loggable\n  def log; end\nend\n";
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("lib")).unwrap();
    let model = root.join("lib/model.rb");
    let concerns = root.join("lib/concerns.rb");
    fs::write(&model, MODEL).unwrap();
    fs::write(&concerns, CONCERNS).unwrap();
    let rows = |db: &mut Store, options: &IndexOptions| {
        let report = index(db, root, "sample", options).unwrap();
        let graph = db.snapshot("sample").unwrap().unwrap();
        assert!(graph.files.iter().all(|f| f.source.is_none()));
        let names: std::collections::BTreeMap<_, _> = graph
            .files
            .iter()
            .flat_map(|f| f.nodes.iter())
            .map(|n| (&n.id, n))
            .collect();
        let rows: BTreeSet<_> = graph
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "ruby-explicit-local-mixin")
            .map(|e| {
                assert_eq!(names[&e.source].name, "Model");
                assert_eq!(names[&e.source].file_path, "lib/model.rb");
                assert_eq!(e.kind, "implements");
                assert_eq!(e.metadata["runtimeVerified"], false);
                (
                    names[&e.target].name.clone(),
                    names[&e.target].file_path.clone(),
                    e.metadata["mixinKind"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        (report.revision, rows)
    };
    let mut db = Store::memory().unwrap();
    let opts = IndexOptions::default();
    let check = |db: &mut Store, options: &IndexOptions| {
        let warm = rows(db, options);
        assert_eq!(warm, rows(&mut Store::memory().unwrap(), options));
        warm
    };
    let base = check(&mut db, &opts);
    let expected: BTreeSet<_> = [
        ("Trackable", "include"),
        ("Cacheable", "prepend"),
        ("Loggable", "extend"),
    ]
    .into_iter()
    .map(|(n, op)| (n.to_string(), "lib/concerns.rb".to_string(), op.to_string()))
    .collect();
    assert_eq!(base.1, expected);
    assert_eq!(rows(&mut db, &opts), base);
    let noop = index(&mut db, root, "sample", &opts).unwrap();
    assert!(!noop.published);
    assert_eq!(noop.revision, base.0);
    for name in ["Trackable", "Cacheable", "Loggable"] {
        let impact = db
            .query(
                Some("sample"),
                "impact",
                &serde_json::json!({"symbol":name,"file":"lib/concerns.rb","depth":1}),
            )
            .unwrap();
        assert_eq!(impact["root"]["name"], name);
        assert!(impact["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "implements"));
    }
    fs::remove_file(&concerns).unwrap();
    assert!(check(&mut db, &opts).1.is_empty());
    fs::write(&concerns, CONCERNS).unwrap();
    assert_eq!(check(&mut db, &opts).1, expected);
    let renamed = root.join("lib/renamed.rb");
    fs::rename(&concerns, &renamed).unwrap();
    assert!(check(&mut db, &opts).1.is_empty());
    fs::write(&model, MODEL.replace("'concerns'", "'renamed'")).unwrap();
    let retargeted = check(&mut db, &opts).1;
    assert_eq!(retargeted.len(), 3);
    assert!(retargeted.iter().all(|(_, p, _)| p == "lib/renamed.rb"));
    fs::write(root.join("extra.rb"), "module Trackable; end").unwrap();
    assert_eq!(check(&mut db, &opts).1.len(), 2);
    fs::remove_file(root.join("extra.rb")).unwrap();
    assert_eq!(check(&mut db, &opts).1, retargeted);
    let excluded = IndexOptions {
        excludes: vec!["lib/renamed.rb".into()],
        ..Default::default()
    };
    assert!(check(&mut db, &excluded).1.is_empty());
    assert_eq!(check(&mut db, &opts).1, retargeted);
}

const CS_NS_BASIS: &str = "csharp-block-namespace-nominal-declaration";
fn block_ns(s: &str) -> String {
    format!("namespace Product {{\n{s}}}\n")
}
fn namespace_links(g: &GraphFile) -> Vec<&cg_core::Edge> {
    g.edges
        .iter()
        .filter(|e| e.metadata["basis"] == CS_NS_BASIS)
        .collect()
}
fn check_ns(g: &GraphFile, db: &Store, factory: &str, member: &str) {
    let links = namespace_links(g);
    let [e] = links.as_slice() else {
        panic!("expected one namespace link")
    };
    let caller = g
        .nodes
        .iter()
        .find(|n| n.qualified_name == "Product::Caller::Run")
        .unwrap();
    let target_qn = format!("Product::Foo::{member}");
    let target = g
        .nodes
        .iter()
        .find(|n| n.qualified_name == target_qn)
        .unwrap();
    assert_eq!(
        (
            &e.source,
            &e.target,
            e.kind.as_str(),
            e.provenance.as_str(),
            e.line,
            e.column
        ),
        (
            &caller.id,
            &target.id,
            "calls",
            "heuristic",
            Some(8),
            Some(17)
        )
    );
    assert_eq!(
        e.metadata,
        serde_json::json!({"basis":CS_NS_BASIS,"language":"csharp","namespace":"Product","runtimeVerified":false})
    );
    let raw = db.raw_cache("sample").unwrap();
    let f = &raw.iter().find(|(_, f)| f.path == "Main.cs").unwrap().1;
    let raw_name = format!("Foo.{factory}().{member}");
    let refs = f
        .references
        .iter()
        .filter(|r| {
            r.from_node_id == caller.id
                && r.reference_name == raw_name
                && r.reference_kind == "calls"
        })
        .collect::<Vec<_>>();
    let [r] = refs.as_slice() else {
        panic!("expected exact raw site: {refs:?}")
    };
    assert_eq!((r.line, r.column), (8, 17));
    assert!(r.scip_symbol.is_none());
    assert_eq!(
        g.edges
            .iter()
            .filter(|a| a.kind == "calls"
                && a.source == caller.id
                && a.line == Some(r.line)
                && a.column == Some(r.column)
                && g.nodes.iter().any(|n| n.id == a.target && n.name == member))
            .count(),
        1
    );
}
#[test]
fn csharp_block_namespace_exact_factory_and_warm_fresh() {
    for (source, factory, member) in [(CS, "Create", "Bar"), (CA, "Make", "Build")] {
        let d = tempdir().unwrap();
        let p = d.path().join("Main.cs");
        let mut db = Store::memory().unwrap();
        let wrapped = block_ns(source);
        fs::write(&p, &wrapped).unwrap();
        let g = snapshot(&mut db, d.path(), "Main.cs");
        check_ns(&g, &db, factory, member);
        let first = db.snapshot("sample").unwrap().unwrap();
        assert_eq!(
            snapshot(&mut Store::memory().unwrap(), d.path(), "Main.cs"),
            g
        );
        assert!(
            !index(&mut db, d.path(), "sample", &Default::default())
                .unwrap()
                .published
        );
        fs::write(&p, source).unwrap();
        let unwrapped = snapshot(&mut db, d.path(), "Main.cs");
        assert!(namespace_links(&unwrapped).is_empty());
        assert!(ids(&unwrapped).contains(&(
            "Caller::Run".into(),
            "calls".into(),
            format!("Foo::{member}")
        )));
        assert_ne!(
            db.snapshot("sample").unwrap().unwrap().revision,
            first.revision
        );
        let private = wrapped.replace(
            &format!(
                "{} void {member}",
                if factory == "Create" {
                    "public"
                } else {
                    "internal"
                }
            ),
            &format!("private void {member}"),
        );
        assert_ne!(private, wrapped);
        fs::write(&p, &private).unwrap();
        let absent = snapshot(&mut db, d.path(), "Main.cs");
        assert!(namespace_links(&absent).is_empty());
        assert_eq!(
            snapshot(&mut Store::memory().unwrap(), d.path(), "Main.cs"),
            absent
        );
        fs::write(&p, &wrapped).unwrap();
        assert_eq!(snapshot(&mut db, d.path(), "Main.cs"), g);
        assert_eq!(db.snapshot("sample").unwrap().unwrap(), first);
        assert!(
            !index(&mut db, d.path(), "sample", &Default::default())
                .unwrap()
                .published
        );
    }
}
#[test]
fn csharp_block_namespace_refuses_ambiguous_or_opaque_authority() {
    let d = tempdir().unwrap();
    let p = d.path().join("Main.cs");
    let mut db = Store::memory().unwrap();
    let wrapped = block_ns(CS);
    fs::write(&p, &wrapped).unwrap();
    let before = snapshot(&mut db, d.path(), "Main.cs");
    check_ns(&before, &db, "Create", "Bar");
    for source in [
        format!("namespace Outer {{\n{wrapped}}}\n"),
        format!("using System;\n{wrapped}"),
        wrapped.replace("class Foo {", "partial class Foo {"),
        wrapped.replace("class Caller {", "class Parent {} class Caller : Parent {"),
        wrapped.replace("class Foo {", "class Foo { class Nested {}"),
        wrapped
            .replace(
                "class Caller {",
                "class OtherFactory { public Foo Create() { return new Foo(); } } class Caller {",
            )
            .replace("void Run()", "void Run(OtherFactory Foo)"),
        wrapped.replace(
            "public void Bar()",
            "public void Bar(int x) {} public void Bar()",
        ),
        wrapped.replace(
            "Foo.Create().Bar();",
            "System.Action action = () => Foo.Create().Bar();",
        ),
        format!("{wrapped}namespace Other {{ class Decoy {{}} }}\n"),
    ] {
        fs::write(&p, &source).unwrap();
        let graph = snapshot(&mut db, d.path(), "Main.cs");
        assert!(namespace_links(&graph).is_empty(), "{source}");
    }
    fs::write(&p, &wrapped).unwrap();
    let decoy = d.path().join("Decoy.cs");
    fs::write(
        &decoy,
        "namespace Other { class Decoy { public void Bar() {} } }\n",
    )
    .unwrap();
    let stable = snapshot(&mut db, d.path(), "Main.cs");
    check_ns(&stable, &db, "Create", "Bar");
    // Even a namesake type under another namespace defeats this deliberately
    // conservative project census. A same-named member on a different type does not.
    for source in [
        "namespace Other { class Foo {} }\n",
        "namespace Product { partial class Foo {} }\n",
        "namespace Other { class Container { class Foo {} } }\n",
    ] {
        fs::write(&decoy, source).unwrap();
        let blocked = snapshot(&mut db, d.path(), "Main.cs");
        assert!(namespace_links(&blocked).is_empty(), "{source}");
        assert_eq!(
            snapshot(&mut Store::memory().unwrap(), d.path(), "Main.cs"),
            blocked
        );
    }
    fs::remove_file(&decoy).unwrap();
    assert_eq!(snapshot(&mut db, d.path(), "Main.cs"), before);
}
#[test]
fn csharp_block_namespace_covered_source_and_target_are_not_heuristic() {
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
    let wrapped = block_ns(CS);
    fs::write(root.join("Main.cs"), &wrapped).unwrap();
    let mut db = Store::memory().unwrap();
    let g = snapshot(&mut db, &root, "Main.cs");
    check_ns(&g, &db, "Create", "Bar");
    let scip = d.path().join("test.scip");
    fs::write(
        &scip,
        Idx {
            documents: vec![Doc {
                path: "Main.cs".into(),
                text: wrapped,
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
    let snap = db.snapshot("sample").unwrap().unwrap();
    assert!(snap.files.iter().all(|f| namespace_links(f).is_empty()));
}

const CS_NS_LOCAL: &str = "class Logger { public void Log() { int a = 1; } }\nclass Use { void Run() { var lg = new Logger(); lg.Log(); } }\n";
fn check_ns_local(g: &GraphFile, db: &Store) {
    let links = namespace_links(g);
    let [e] = links.as_slice() else {
        panic!("expected one implicit local namespace link")
    };
    let caller = g
        .nodes
        .iter()
        .find(|n| n.qualified_name == "Product::Use::Run")
        .unwrap();
    let target = g
        .nodes
        .iter()
        .find(|n| n.qualified_name == "Product::Logger::Log")
        .unwrap();
    assert_eq!(
        (
            &e.source,
            &e.target,
            e.kind.as_str(),
            e.provenance.as_str(),
            e.line,
            e.column
        ),
        (
            &caller.id,
            &target.id,
            "calls",
            "heuristic",
            Some(3),
            Some(48)
        )
    );
    assert_eq!(
        e.metadata,
        serde_json::json!({"basis":CS_NS_BASIS,"language":"csharp","namespace":"Product","receiverBinding":"implicit-local","runtimeVerified":false})
    );
    let raw = db.raw_cache("sample").unwrap();
    let f = &raw.iter().find(|(_, f)| f.path == "Svc.cs").unwrap().1;
    let observations = f
        .references
        .iter()
        .filter(|r| {
            r.from_node_id == caller.id
                && matches!(r.reference_kind.as_str(), "calls" | "instantiates")
        })
        .map(|r| {
            (
                r.reference_kind.as_str(),
                r.reference_name.as_str(),
                r.line,
                r.column,
            )
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        observations,
        BTreeSet::from([
            ("instantiates", "Logger", 3, 34),
            ("calls", "lg.Log", 3, 48)
        ])
    );
    assert_eq!(
        g.edges
            .iter()
            .filter(|a| a.kind == "calls"
                && a.source == caller.id
                && a.line == Some(3)
                && a.column == Some(48))
            .count(),
        1
    );
}
#[test]
fn csharp_block_namespace_implicit_local_exact_owner_and_convergence() {
    let d = tempdir().unwrap();
    let path = d.path().join("Svc.cs");
    let decoy = d.path().join("Decoy.cs");
    let wrapped = block_ns(CS_NS_LOCAL);
    fs::write(&path, &wrapped).unwrap();
    let mut db = Store::memory().unwrap();
    let g = snapshot(&mut db, d.path(), "Svc.cs");
    check_ns_local(&g, &db);
    let before = db.snapshot("sample").unwrap().unwrap();
    assert_eq!(
        snapshot(&mut Store::memory().unwrap(), d.path(), "Svc.cs"),
        g
    );
    assert!(
        !index(&mut db, d.path(), "sample", &Default::default())
            .unwrap()
            .published
    );
    fs::write(
        &decoy,
        "namespace Product { class Other { public void Log() {} } }\n",
    )
    .unwrap();
    let with_decoy = snapshot(&mut db, d.path(), "Svc.cs");
    check_ns_local(&with_decoy, &db);
    assert_eq!(
        snapshot(&mut Store::memory().unwrap(), d.path(), "Svc.cs"),
        with_decoy
    );
    let with_decoy_snapshot = db.snapshot("sample").unwrap().unwrap();
    fs::write(
        &path,
        wrapped.replace("lg.Log();", "lg = new Logger(); lg.Log();"),
    )
    .unwrap();
    let absent = snapshot(&mut db, d.path(), "Svc.cs");
    assert!(namespace_links(&absent).is_empty());
    assert_eq!(
        snapshot(&mut Store::memory().unwrap(), d.path(), "Svc.cs"),
        absent
    );
    fs::write(&path, &wrapped).unwrap();
    assert_eq!(snapshot(&mut db, d.path(), "Svc.cs"), with_decoy);
    assert_eq!(db.snapshot("sample").unwrap().unwrap(), with_decoy_snapshot);
    fs::remove_file(&decoy).unwrap();
    assert_eq!(snapshot(&mut db, d.path(), "Svc.cs"), g);
    assert_eq!(db.snapshot("sample").unwrap().unwrap(), before);
    fs::write(&path, CS_NS_LOCAL).unwrap();
    let global = snapshot(&mut db, d.path(), "Svc.cs");
    assert!(namespace_links(&global).is_empty());
    assert!(ids(&global).contains(&("Use::Run".into(), "calls".into(), "Logger::Log".into())));
    assert_eq!(
        snapshot(&mut Store::memory().unwrap(), d.path(), "Svc.cs"),
        global
    );
    fs::write(&path, &wrapped).unwrap();
    assert_eq!(snapshot(&mut db, d.path(), "Svc.cs"), g);
    assert_eq!(db.snapshot("sample").unwrap().unwrap(), before);
    assert!(
        !index(&mut db, d.path(), "sample", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn csharp_block_namespace_implicit_local_refuses_unproved_authority() {
    let d = tempdir().unwrap();
    let path = d.path().join("Svc.cs");
    let decoy = d.path().join("Decoy.cs");
    let wrapped = block_ns(CS_NS_LOCAL);
    fs::write(&path, &wrapped).unwrap();
    let mut db = Store::memory().unwrap();
    let g = snapshot(&mut db, d.path(), "Svc.cs");
    check_ns_local(&g, &db);
    for variant in [
        wrapped.replace("public void Log", "private void Log"),
        wrapped.replace("public void Log", "public static void Log"),
        wrapped.replace("lg.Log();", "lg = new Logger(); lg.Log();"),
        wrapped.replace("new Logger()", "new Logger { }"),
        wrapped.replace("var lg", "Logger lg"),
        wrapped.replace("class Logger {", "partial class Logger {"),
        format!("namespace Outer {{\n{wrapped}}}\n"),
        format!("using System;\n{wrapped}"),
    ] {
        fs::write(&path, &variant).unwrap();
        let absent = snapshot(&mut db, d.path(), "Svc.cs");
        assert!(namespace_links(&absent).is_empty(), "{variant}");
    }
    fs::write(&path, &wrapped).unwrap();
    for source in [
        "namespace Elsewhere { class Logger {} }\n",
        "namespace Product { class var {} }\n",
        "class var {}\n",
    ] {
        fs::write(&decoy, source).unwrap();
        let absent = snapshot(&mut db, d.path(), "Svc.cs");
        assert!(namespace_links(&absent).is_empty(), "{source}");
        // Both actual raw observations remain, yet no other call authority
        // may guess a target at the managed member coordinate.
        let raw = db.raw_cache("sample").unwrap();
        let f = &raw.iter().find(|(_, f)| f.path == "Svc.cs").unwrap().1;
        let refs = f
            .references
            .iter()
            .filter(|r| r.reference_kind == "calls" && r.reference_name == "lg.Log")
            .collect::<Vec<_>>();
        let [r] = refs.as_slice() else {
            panic!("raw call missing")
        };
        assert!(
            !absent.edges.iter().any(|e| e.kind == "calls"
                && e.source == r.from_node_id
                && e.line == Some(r.line)
                && e.column == Some(r.column)),
            "arbitrary fallback: {source}"
        );
    }
    fs::remove_file(&decoy).unwrap();
    assert_eq!(snapshot(&mut db, d.path(), "Svc.cs"), g);
}
#[test]
fn csharp_block_namespace_implicit_local_scip_covered() {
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
    let wrapped = block_ns(CS_NS_LOCAL);
    fs::write(root.join("Svc.cs"), &wrapped).unwrap();
    let mut db = Store::memory().unwrap();
    let g = snapshot(&mut db, &root, "Svc.cs");
    check_ns_local(&g, &db);
    let scip = d.path().join("test.scip");
    fs::write(
        &scip,
        Idx {
            documents: vec![Doc {
                path: "Svc.cs".into(),
                text: wrapped,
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
    assert!(db
        .snapshot("sample")
        .unwrap()
        .unwrap()
        .files
        .iter()
        .all(|f| namespace_links(f).is_empty()));
}

#[test]
fn dart_explicit_sibling_factory_conformance_is_path_qualified_and_retracts() {
    let t = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let main = t.path().join("main.dart");
    let base = t.path().join("base.dart");
    let caller = "import 'base.dart';\nclass Widget extends Base {\n  static Widget make() => Widget();\n}\nclass Decoy {\n  void render() {}\n}\nvoid run() {\n  Widget.make().render();\n}\n";
    let provider = "class Base {\n  void render() {}\n}\n";
    fs::write(&main, caller).unwrap();
    fs::write(&base, provider).unwrap();
    let run = |db: &mut Store, o: &IndexOptions| {
        index(db, t.path(), "sample", o).unwrap();
        let graph = db.snapshot("sample").unwrap().unwrap();
        let main = graph.files.iter().find(|f| f.path == "main.dart").unwrap();
        let mut found = main
            .edges
            .iter()
            .filter(|e| e.metadata["basis"] == "dart-explicit-import-factory-result")
            .map(|e| {
                assert_eq!(e.metadata["runtimeVerified"], false);
                let dest = graph
                    .files
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .find(|n| n.id == e.target)
                    .unwrap();
                (dest.file_path.clone(), dest.qualified_name.clone())
            })
            .collect::<Vec<_>>();
        found.sort();
        found
    };
    let normal = IndexOptions::default();
    let wanted = vec![("base.dart".to_owned(), "Base::render".to_owned())];
    assert_eq!(run(&mut store, &normal), wanted);
    assert_eq!(run(&mut Store::memory().unwrap(), &normal), wanted);
    fs::write(t.path().join("unrelated.dart"), provider).unwrap();
    assert_eq!(run(&mut store, &normal), wanted);
    fs::remove_file(t.path().join("unrelated.dart")).unwrap();
    fs::write(t.path().join("BASE.dart"), provider).unwrap();
    if fs::read_dir(t.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case("base.dart")
        })
        .count()
        == 2
    {
        assert!(run(&mut store, &normal).is_empty());
        fs::remove_file(t.path().join("BASE.dart")).unwrap();
    }
    fs::write(&base, provider.replace("render", "_render")).unwrap();
    fs::write(&main, caller.replace("render", "_render")).unwrap();
    assert!(run(&mut store, &normal).is_empty());
    fs::write(&base, provider).unwrap();
    let actual = "class Other { void render() {} } class Actual { Other make() => Other(); }\n";
    for variant in [
        caller.replace("static Widget make()", "Widget make()"),
        caller.replace("import 'base.dart';", "import 'missing.dart';"),
        caller.replace("import 'base.dart';", "import 'base.dart' as alias;"),
        caller.replace("import 'base.dart';", "import 'base.dart' hide Base;"),
        caller.replace(
            "import 'base.dart';",
            "import 'base.dart'; import 'other.dart';",
        ),
        caller.replace("import 'base.dart';", "export 'base.dart';"),
        caller.replace("extends Base", "extends _Base"),
        caller.replace("render();", "render(1);"),
        caller.replace("static Widget make()", "static dynamic make()"),
        caller.replace(
            "static Widget make() => Widget();",
            "static Widget make() => Widget(); void render(int x) {}",
        ),
        caller
            .replace("void run() {", &format!("{actual}void run() {{"))
            .replace(
                "Widget.make().render();",
                "for (final Widget in [Actual()]) { Widget.make().render(); }",
            ),
        caller
            .replace("void run() {", &format!("{actual}void run() {{"))
            .replace(
                "Widget.make().render();",
                "final (Widget,x) = (Actual(),1); Widget.make().render();",
            ),
        caller
            .replace("void run() {", &format!("{actual}void run() {{"))
            .replace(
                "Widget.make().render();",
                "try { throw Actual(); } catch (Widget) { Widget.make().render(); }",
            ),
        caller.replace(
            "void run() {",
            &format!("{actual}void run(Actual Widget) {{"),
        ),
    ] {
        fs::write(&main, &variant).unwrap();
        assert!(run(&mut store, &normal).is_empty(), "{variant}");
        assert!(
            run(&mut Store::memory().unwrap(), &normal).is_empty(),
            "{variant}"
        );
    }
    fs::write(
        &main,
        caller.replace(
            "static Widget make() => Widget();",
            "static Widget make() => Widget(); void render() {}",
        ),
    )
    .unwrap();
    assert_eq!(
        run(&mut store, &normal),
        vec![("main.dart".into(), "Widget::render".into())]
    );
    fs::write(&main, caller).unwrap();
    for variant in [
        "class Base {}",
        "class Base { void render(int x) {} }",
        "class Base { static void render() {} }",
        "class Base { void render() {} void render(int x) {} }",
        "class _Base { void render() {} }",
        "import 'other.dart'; class Base { void render() {} }",
    ] {
        fs::write(&base, variant).unwrap();
        assert!(run(&mut store, &normal).is_empty(), "{variant}");
    }
    fs::write(&base, "class Base { void render() {").unwrap();
    let partial = IndexOptions {
        allow_parse_errors: true,
        ..Default::default()
    };
    assert!(run(&mut store, &partial).is_empty());
    assert!(run(&mut Store::memory().unwrap(), &partial).is_empty());
    fs::write(&base, provider).unwrap();
    for path in ["main.dart", "base.dart"] {
        let scip = tempfile::NamedTempFile::new().unwrap();
        let mut proto = vec![0x12, (path.len() + 2) as u8, 0x0a, path.len() as u8];
        proto.extend(path.as_bytes());
        fs::write(scip.path(), proto).unwrap();
        assert!(run(
            &mut Store::memory().unwrap(),
            &IndexOptions {
                scip: vec![scip.path().into()],
                ..Default::default()
            }
        )
        .is_empty());
    }
    let excluded = IndexOptions {
        excludes: vec!["base.dart".into()],
        ..Default::default()
    };
    assert!(run(&mut store, &excluded).is_empty());
    assert_eq!(run(&mut store, &normal), wanted);
    fs::remove_file(&base).unwrap();
    assert!(run(&mut store, &normal).is_empty());
    assert!(run(&mut Store::memory().unwrap(), &normal).is_empty());
    fs::write(&base, provider).unwrap();
    assert_eq!(run(&mut store, &normal), wanted);
}
