use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::index;
use std::collections::{BTreeMap, BTreeSet};
fn run(fs: &[(&str, &str)]) -> Snapshot {
    let d = tempfile::tempdir().unwrap();
    for (p, s) in fs {
        let f = d.path().join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, s).unwrap();
    }
    let mut store = Store::memory().unwrap();
    index(&mut store, d.path(), "r", &Default::default()).unwrap();
    store.snapshot("r").unwrap().unwrap()
}
fn edges(s: &Snapshot) -> BTreeSet<(String, String, String)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f: &GraphFile| &f.nodes)
        .map(|n| (&n.id, format!("{}:{}", n.file_path, n.qualified_name)))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .map(|e| {
            (
                nodes[&e.source].clone(),
                e.kind.clone(),
                nodes[&e.target].clone(),
            )
        })
        .collect()
}
fn row(a: &str, k: &str, b: &str) -> (String, String, String) {
    (a.into(), k.into(), b.into())
}
const HEADER:&str="class CDetect { public: int Processing(); };\nclass CWidget { public: int Processing(); };\nclass CDetector { CDetect* m_cpAlg = nullptr; public: int RunReturn(); int RunAssign(); };\n";
const CPP:&str="#include \"detect.hpp\"\nint CDetector::RunReturn(){return m_cpAlg->Processing();}\nint CDetector::RunAssign(){int r=m_cpAlg->Processing();return r;}\nint CDetect::Processing(){return 0;}\nint CWidget::Processing(){return 0;}\n";
#[test]
fn typed_receivers_select_the_included_class_not_a_homonymous_method() {
    let s = run(&[
        ("src/detect.cpp", CPP),
        ("src/detect.hpp", HEADER),
        ("alien/detect.hpp", HEADER),
        ("alien/another.cpp", CPP),
    ]);
    let e = edges(&s);
    assert!(e.contains(&row(
        "src/detect.cpp:src/detect.cpp",
        "imports",
        "src/detect.hpp:src/detect.hpp"
    )));
    for caller in ["RunAssign", "RunReturn"] {
        let c = format!("src/detect.cpp:CDetector::{caller}");
        let got = e
            .iter()
            .filter(|(s, k, t)| s == &c && k == "calls" && t.ends_with("::Processing"))
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(
            got,
            vec![row(&c, "calls", "src/detect.cpp:CDetect::Processing")]
        );
    }
}
#[test]
fn ambiguous_overload_shadow_missing_include_and_duplicate_definitions_are_not_evidence() {
    let controls = [
        (
            HEADER.to_string(),
            CPP.replace(
                "int r=m_cpAlg->Processing();",
                "CWidget* m_cpAlg=nullptr; int r=m_cpAlg->Processing();",
            ),
            true,
        ),
        (
            HEADER.replace(
                "int Processing(); };\nclass CWidget",
                "int Processing(); int Processing() const; };\nclass CWidget",
            ),
            CPP.into(),
            false,
        ),
        (
            HEADER.to_owned(),
            CPP.replace("#include \"detect.hpp\"", "// #include \"detect.hpp\""),
            false,
        ),
        (
            HEADER.to_owned(),
            CPP.replace(
                "int r=m_cpAlg->Processing()",
                "int r=elsewhere->Processing()",
            ),
            true,
        ),
    ];
    for (h, c, want_other) in controls {
        let snap = run(&[("detect.hpp", &h), ("detect.cpp", &c)]);
        let e = edges(&snap);
        assert!(
            !e.contains(&row(
                "detect.cpp:CDetector::RunAssign",
                "calls",
                "detect.cpp:CDetect::Processing"
            )),
            "{c}"
        );
        assert_eq!(
            e.contains(&row(
                "detect.cpp:CDetector::RunReturn",
                "calls",
                "detect.cpp:CDetect::Processing"
            )),
            want_other
        );
    }
    let snap = run(&[("detect.hpp", HEADER), ("a.cpp", CPP), ("b.cpp", CPP)]);
    assert!(!edges(&snap)
        .iter()
        .any(|(s, k, t)| s.ends_with("::RunAssign")
            && k == "calls"
            && t.ends_with("::Processing")));
}
#[test]
fn virtual_dispatch_requires_real_base_and_matching_signature_not_name_only() {
    let hdr =
        "class Base {public: virtual int Next(int v) const {return v;} int Same(){return 0;} };\n";
    let good="#include \"base.hpp\"\nclass Child : public Base {public: int Next(int count) const override {return count;} int Same(){return 1;} };\n";
    let snap = run(&[("base.hpp", hdr), ("child.cpp", good)]);
    let e = edges(&snap);
    assert!(e.contains(&row(
        "base.hpp:Base::Next",
        "calls",
        "child.cpp:Child::Next"
    )));
    assert!(!e.contains(&row(
        "base.hpp:Base::Same",
        "calls",
        "child.cpp:Child::Same"
    )));
    for forbidden_base in [
        hdr.replace("const {", "const final {"),
        hdr.replace("class Base {", "class Base final {"),
    ] {
        let graph = run(&[("base.hpp", &forbidden_base), ("child.cpp", good)]);
        assert!(
            !edges(&graph).contains(&row(
                "base.hpp:Base::Next",
                "calls",
                "child.cpp:Child::Next"
            )),
            "{forbidden_base}"
        );
    }
    let implicit = good.replace("const override", "const");
    assert!(
        edges(&run(&[("base.hpp", hdr), ("child.cpp", &implicit)])).contains(&row(
            "base.hpp:Base::Next",
            "calls",
            "child.cpp:Child::Next"
        ))
    );
    for broken in [
        good.replace("int count", "float count"),
        good.replace("const override", "override"),
        good.replace("public Base", "public Other"),
        good.replace("#include \"base.hpp\"", "#include <base.hpp>"),
    ] {
        assert!(
            !edges(&run(&[("base.hpp", hdr), ("child.cpp", &broken)])).contains(&row(
                "base.hpp:Base::Next",
                "calls",
                "child.cpp:Child::Next"
            )),
            "{broken}"
        );
    }
}

const OBJH:&str="@interface Calc : NSObject\n+ (int)ping:(int)n;\n- (int)ping:(int)n;\n+ (int)m:(int)n to:(int)x;\n@end\n";
const OBJM:&str="#import \"Calc.h\"\n@implementation Calc\n+ (int)ping:(int)n { return n; }\n- (int)ping:(int)n { return n; }\n+ (int)m:(int)n to:(int)x {return n;}\n@end\n";
const CALLER:&str="#import \"Calc.h\"\n@interface Runner : NSObject\n@end\n@implementation Runner\n- (void)go:(Calc *)obj { [Calc ping:1]; [obj ping:2]; [Calc m:3 to:4]; }\n@end\n";
fn bindings(s: &Snapshot) -> BTreeSet<(String, String, u32)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, (n.qualified_name.clone(), n.start_line)))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["evidence"] == "objc-typed-selector")
        .map(|e| {
            (
                nodes[&e.source].0.clone(),
                nodes[&e.target].0.clone(),
                nodes[&e.target].1,
            )
        })
        .collect()
}
#[test]
fn objective_c_uses_receiver_type_dispatch_sign_and_complete_selector() {
    let files = [
        ("Calc.h", OBJH),
        ("Calc.m", OBJM),
        ("Runner.m", CALLER),
        ("other/Calc.h", OBJH),
        ("other/Calc.m", OBJM),
    ];
    let s = run(&files);
    let got = bindings(&s);
    assert_eq!(
        got,
        BTreeSet::from([
            ("Runner::go:".into(), "Calc::ping:".into(), 3),
            ("Runner::go:".into(), "Calc::ping:".into(), 4),
            ("Runner::go:".into(), "Calc::m:to:".into(), 5)
        ])
    );
    let graph = edges(&s);
    assert!(graph.contains(&row("Runner.m:Runner.m", "imports", "Calc.h:Calc.h")));
    assert!(graph.contains(&row("Runner.m:Runner::go:", "references", "Calc.h:Calc")));
    assert!(!graph
        .iter()
        .any(|(s, k, t)| s.starts_with("Runner.m:") && k == "calls" && t.starts_with("other/")));
}
#[test]
fn objective_c_abstains_for_shadowed_reassigned_unknown_or_ambiguous_receivers() {
    let broken = CALLER.replace(
        "[Calc ping:1]; [obj ping:2]; [Calc m:3 to:4];",
        "id Calc = nil; [Calc ping:1]; obj=nil; [obj ping:2]; [Other ping:2]; [Calc m:1 from:2];",
    );
    assert!(bindings(&run(&[
        ("Calc.h", OBJH),
        ("Calc.m", OBJM),
        ("Runner.m", &broken)
    ]))
    .is_empty());
    assert!(bindings(&run(&[
        ("Calc.h", OBJH),
        ("Calc.m", OBJM),
        ("Copy.m", OBJM),
        ("Runner.m", CALLER)
    ]))
    .is_empty());
    assert!(bindings(&run(&[
        ("Calc.h", OBJH),
        ("Calc.m", OBJM),
        (
            "Runner.m",
            &CALLER.replace("#import \"Calc.h\"", "/* #import \"Calc.h\" */")
        )
    ]))
    .is_empty());
}
#[test]
fn unmodeled_default_and_variadic_overloads_are_not_unique_by_arity() {
    for other in [
        "int Processing(int n=0);",
        "int Processing(...);",
        "template<class T> int Processing(T n);",
    ] {
        let header = HEADER.replacen(
            "int Processing();",
            &format!("int Processing(); {other}"),
            1,
        );
        assert!(
            !edges(&run(&[("detect.cpp", CPP), ("detect.hpp", &header)])).contains(&row(
                "detect.cpp:CDetector::RunAssign",
                "calls",
                "detect.cpp:CDetect::Processing"
            )),
            "{other}"
        );
    }
}
#[test]
fn external_objc_import_points_only_to_its_local_declaration_not_an_sdk_file() {
    let s = run(&[
        (
            "Calc.h",
            &format!("#import <Foundation/Foundation.h>\n{OBJH}"),
        ),
        (
            "Foundation/Foundation.h",
            "@interface Dummy : NSObject\n@end\n",
        ),
    ]);
    let e = edges(&s);
    assert!(e.contains(&row(
        "Calc.h:Calc.h",
        "imports",
        "Calc.h:Foundation/Foundation.h"
    )));
    assert!(!e.contains(&row(
        "Calc.h:Calc.h",
        "imports",
        "Foundation/Foundation.h:Foundation/Foundation.h"
    )));
}

#[test]
fn translation_unit_local_and_static_members_require_an_inline_accessible_definition() {
    let local =
        "class Logger { public: void log() { int a=1; } };\nvoid useA(){Logger lg; lg.log();}\n";
    let stat =
        "class Logger { public: static void log() { int b=2; } };\nvoid useB(){Logger::log();}\n";
    let d = tempfile::tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let pa = d.path().join("a.cpp");
    std::fs::write(d.path().join("b.cpp"), stat).unwrap();
    for (src, yes) in [
        (local.to_owned(), true),
        (local.replace("public:", "private:"), false),
        (
            local.replace("void log()", "void log(int){} void log()"),
            false,
        ),
        (local.replace("public:", "public: Logger(int){}"), false),
        (format!("#define MACRO 1\n{local}"), false),
        (
            local.replace("void useA()", "void Logger() {}\nvoid useA()"),
            false,
        ),
        (local.replace("lg.log();", "{Logger lg; lg.log();}"), false),
        (local.into(), true),
    ] {
        std::fs::write(&pa, &src).unwrap();
        index(&mut store, d.path(), "r", &Default::default()).unwrap();
        let s = store.snapshot("r").unwrap().unwrap();
        let es = edges(&s);
        assert_eq!(
            es.contains(&row("a.cpp:useA", "calls", "a.cpp:Logger::log")),
            yes,
            "{src}"
        );
        assert!(es.contains(&row("b.cpp:useB", "calls", "b.cpp:Logger::log")));
        assert!(!es.contains(&row("a.cpp:useA", "calls", "b.cpp:Logger::log")));
        assert_eq!(es, edges(&run(&[("a.cpp", &src), ("b.cpp", stat)])));
    }
    let a = tempfile::tempdir().unwrap();
    let artifact = a.path().join("proof.scip");
    let p = "a.cpp";
    let mut b = vec![0x12, 2 + p.len() as u8, 0x0a, p.len() as u8];
    b.extend(p.as_bytes());
    std::fs::write(&artifact, b).unwrap();
    index(
        &mut store,
        d.path(),
        "r",
        &cg_indexer::IndexOptions {
            scip: vec![artifact],
            ..Default::default()
        },
    )
    .unwrap();
    let e = edges(&store.snapshot("r").unwrap().unwrap());
    assert!(!e.contains(&row("a.cpp:useA", "calls", "a.cpp:Logger::log")));
    assert!(e.contains(&row("b.cpp:useB", "calls", "b.cpp:Logger::log")));
}

mod compilation_search {
    use super::*;
    use cg_indexer::IndexOptions;
    use std::{collections::BTreeSet, fs, path::Path};
    fn put(root: &Path, p: &str, s: &str) {
        let p = root.join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap()
    }
    const A: &str = "#include \"api/t.h\"\n#include <api/u.hpp>\nint a(){return 1;}\n";
    const B: &str = "#include \"api/t.h\"\nint b(){return 2;}\n";
    fn command(p: &Path, file: &str, args: &[&str]) -> serde_json::Value {
        serde_json::json!({"directory":p,"file":file,"arguments":args})
    }
    fn snapshot(
        st: &mut Store,
        p: &Path,
        opts: &IndexOptions,
    ) -> (String, BTreeSet<(String, String, u32)>) {
        index(st, p, "r", opts).unwrap();
        let s = st.snapshot("r").unwrap().unwrap();
        let mut links = BTreeSet::new();
        for f in &s.files {
            for e in &f.edges {
                if e.kind == "imports" && e.source == format!("file:{}", f.path) {
                    if let Some(to) = e.target.strip_prefix("file:") {
                        links.insert((f.path.clone(), to.into(), e.line.unwrap_or(0)));
                    }
                }
            }
        }
        (s.revision, links)
    }
    fn wanted(a: &[(&str, &str, u32)]) -> BTreeSet<(String, String, u32)> {
        a.iter()
            .map(|(f, t, n)| (f.to_string(), t.to_string(), *n))
            .collect()
    }
    #[test]
    fn transitive_search_order_is_per_translation_unit_and_shadowed_by_ignored_header() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path();
        put(p, "src/a.cpp", A);
        put(p, "src/b.cpp", B);
        for d in ["q", "i1", "i2"] {
            for f in ["t.h", "u.hpp"] {
                put(p, &format!("{d}/api/{f}"), "int declared();\n")
            }
        }
        put(p, ".gitignore", "src/api/\n");
        let mut db = Store::memory().unwrap();
        let a = command(
            p,
            "src/a.cpp",
            &["clang++", "-Ii1", "-iquote", "q", "-Ii2", "-c", "src/a.cpp"],
        );
        let b = command(
            &p.join("src"),
            "b.cpp",
            &["g++", "-I", p.join("i2").to_str().unwrap(), "-c", "b.cpp"],
        );
        let c = p.join("compile_commands.json");
        let original = serde_json::json!([a, b]).to_string();
        fs::write(&c, &original).unwrap();
        let mut check = |w: &[(&str, &str, u32)]| {
            let s = snapshot(&mut db, p, &Default::default());
            assert_eq!(s.1, wanted(w));
            assert_eq!(
                s,
                snapshot(&mut Store::memory().unwrap(), p, &Default::default())
            );
            s.0
        };
        let both = [
            ("src/a.cpp", "q/api/t.h", 1),
            ("src/a.cpp", "i1/api/u.hpp", 2),
            ("src/b.cpp", "i2/api/t.h", 1),
        ];
        let initial = check(&both);
        assert_eq!(initial, check(&both));
        put(p, "src/api/t.h", "int ignored();\n");
        let only_angle = check(&[both[1]]);
        assert_ne!(initial, only_angle);
        fs::remove_file(p.join("src/api/t.h")).unwrap();
        assert_eq!(check(&both), initial);
        let other = command(p, "src/a.cpp", &["g++", "-I", "i2", "-c", "src/a.cpp"]);
        fs::write(&c, serde_json::json!([other, b]).to_string()).unwrap();
        check(&[
            ("src/a.cpp", "i2/api/t.h", 1),
            ("src/a.cpp", "i2/api/u.hpp", 2),
            both[2],
        ]);
        fs::write(&c, serde_json::json!([a, other, b]).to_string()).unwrap();
        check(&[both[2]]);
        fs::write(&c, "{").unwrap();
        check(&[]);
        fs::remove_file(&c).unwrap();
        check(&[]);
        fs::write(&c, &original).unwrap();
        assert_eq!(check(&both), initial);
        let dst = tempfile::tempdir().unwrap();
        let scip = dst.path().join("a.scip");
        let file = "q/api/t.h";
        let mut doc = vec![0x12, 2 + file.len() as u8, 0x0a, file.len() as u8];
        doc.extend(file.as_bytes());
        fs::write(&scip, doc).unwrap();
        assert_eq!(
            snapshot(
                &mut db,
                p,
                &IndexOptions {
                    scip: vec![scip],
                    ..Default::default()
                }
            )
            .1,
            wanted(&[both[1], both[2]])
        );
    }
    #[cfg(unix)]
    #[test]
    fn shell_forms_symlinks_hardlinks_and_unsupported_options_do_not_change_trusted_roots() {
        use std::os::unix::fs::symlink;
        let t = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let p = t.path();
        put(p, "x.cpp", A);
        put(p, "good/api/t.h", "int found();\n");
        put(outside.path(), "api/t.h", "int external();\n");
        let cfg = p.join("compile_commands.json");
        let mut db = Store::memory().unwrap();
        for extra in [
            "-I-",
            "-include x.h",
            "-Xclang -load tool",
            "@other",
            "-isystem good",
            "-Ibad -Igood ; echo foreign",
        ] {
            let row = serde_json::json!([{"directory":p,"file":"x.cpp","command":format!("clang++ {extra} -Igood -c x.cpp")}]);
            fs::write(&cfg, row.to_string()).unwrap();
            assert!(
                snapshot(&mut db, p, &Default::default()).1.is_empty(),
                "{extra}"
            );
        }
        let j=serde_json::json!([{"directory":p,"file":"x.cpp","command":"g++ -Ibad -Igood -isystem /usr/include -c x.cpp"}]).to_string();
        fs::write(&cfg, &j).unwrap();
        let expected = wanted(&[("x.cpp", "good/api/t.h", 1)]);
        assert_eq!(snapshot(&mut db, p, &Default::default()).1, expected);
        symlink(outside.path(), p.join("bad")).unwrap();
        assert!(snapshot(&mut db, p, &Default::default()).1.is_empty());
        // A declared working directory must itself resolve under the held checkout,
        // even if file and -I are otherwise usable absolute paths.
        let redirected = serde_json::json!([{"directory":p.join("bad"),"file":p.join("x.cpp"),"arguments":["g++","-I",p.join("good"),"-c",p.join("x.cpp")]}]);
        fs::write(&cfg, redirected.to_string()).unwrap();
        assert!(snapshot(&mut db, p, &Default::default()).1.is_empty());
        fs::remove_file(p.join("bad")).unwrap();
        fs::remove_file(&cfg).unwrap();
        let foreign = outside.path().join("compile_commands.json");
        fs::write(&foreign, &j).unwrap();
        symlink(&foreign, &cfg).unwrap();
        assert!(snapshot(&mut db, p, &Default::default()).1.is_empty());
        fs::remove_file(&cfg).unwrap();
        fs::hard_link(&foreign, &cfg).unwrap();
        assert!(snapshot(&mut db, p, &Default::default()).1.is_empty());
        fs::remove_file(&cfg).unwrap();
        fs::write(&cfg, j).unwrap();
        assert_eq!(snapshot(&mut db, p, &Default::default()).1, expected);
    }
}

mod qualified_static {
    use super::*;
    use std::{fs, path::Path};
    const H:&str="#pragma once\nnamespace atlas { class Engine { public: struct Request { int x; int y; }; struct Result { int total; }; static Result sum(const Request& req); }; }\n";
    const D:&str="#include \"api.hpp\"\nnamespace atlas { Engine::Result Engine::sum(const Request& req) { return Result{req.x+req.y}; } }\n";
    const C:&str="#include \"api.hpp\"\nint calculate() { const auto v = atlas::Engine::sum({3,5}); return v.total; }\n";
    fn facts(s: &Snapshot) -> Vec<(String, String, u32, u32)> {
        let nodes = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect::<BTreeMap<_, _>>();
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| {
                e.kind == "calls"
                    && nodes[&e.source].name == "calculate"
                    && nodes[&e.target].name == "sum"
            })
            .map(|e| {
                assert_eq!(e.metadata["evidence"], "cpp-qualified-static-aggregate");
                assert_eq!(e.provenance, "heuristic");
                (
                    nodes[&e.source].qualified_name.clone(),
                    format!(
                        "{}:{}",
                        nodes[&e.target].file_path, nodes[&e.target].qualified_name
                    ),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect()
    }
    fn put(r: &Path, p: &str, s: &str) {
        let p = r.join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap()
    }
    fn update(st: &mut Store, r: &Path) -> Snapshot {
        index(st, r, "r", &Default::default()).unwrap();
        st.snapshot("r").unwrap().unwrap()
    }
    #[test]
    fn header_signature_and_visible_unique_body_are_required_at_the_actual_site() {
        let positive = run(&[
            ("src/api.hpp", H),
            ("src/method.cpp", D),
            ("src/caller.cpp", C),
        ]);
        let expected = vec![(
            "calculate".into(),
            "src/method.cpp:atlas::Engine::sum".into(),
            2,
            C.lines().nth(1).unwrap().find("atlas::").unwrap() as u32,
        )];
        assert_eq!(facts(&positive), expected);
        for (h, d, c) in [
            (H.replace("public:", "private:"), D.into(), C.into()),
            (
                H.replace("static Result sum", "Result sum"),
                D.into(),
                C.into(),
            ),
            (
                H.replace(
                    "static Result sum",
                    "static Result sum(int); static Result sum",
                ),
                D.into(),
                C.into(),
            ),
            (H.replace("int x;", "unsigned x;"), D.into(), C.into()),
            (
                H.into(),
                D.replace("const Request& req", "Request req"),
                C.into(),
            ),
            (H.into(), D.into(), C.replace("{3,5}", "{3,5,7}")),
            (H.into(), D.into(), C.replace("{3,5}", "{3.5}")),
            (
                H.into(),
                D.into(),
                C.replace("atlas::Engine::sum", "elsewhere::Engine::sum"),
            ),
            (H.into(), D.replace("api.hpp", "missing.hpp"), C.into()),
            (H.into(), D.into(), C.replace("api.hpp", "other/api.hpp")),
        ] {
            let got = run(&[
                ("src/api.hpp", &h),
                ("src/other/api.hpp", H),
                ("src/method.cpp", &d),
                ("src/caller.cpp", &c),
            ]);
            assert!(facts(&got).is_empty(), "{h}\n{d}\n{c}");
        }
    }
    #[test]
    fn warm_duplicate_dialect_or_compiler_ownership_withdraws_and_regular_repair_restores() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path().join("repo");
        fs::create_dir(&r).unwrap();
        for (p, s) in [("api.hpp", H), ("method.cpp", D), ("caller.cpp", C)] {
            put(&r, p, s)
        }
        let mut st = Store::memory().unwrap();
        let baseline = facts(&update(&mut st, &r));
        assert_eq!(baseline.len(), 1);
        put(&r, "other.cpp", D);
        assert!(facts(&update(&mut st, &r)).is_empty());
        fs::remove_file(r.join("other.cpp")).unwrap();
        assert_eq!(facts(&update(&mut st, &r)), baseline);
        for p in ["method.cpp", "caller.cpp"] {
            let cfg = serde_json::json!([{"directory":r,"file":p,"arguments":["g++","-std=c++98","-c",p]}]);
            put(&r, "compile_commands.json", &cfg.to_string());
            assert!(facts(&update(&mut st, &r)).is_empty());
            fs::remove_file(r.join("compile_commands.json")).unwrap();
            assert_eq!(facts(&update(&mut st, &r)), baseline);
        }
        for f in ["api.hpp", "caller.cpp", "method.cpp"] {
            let mut store = Store::memory().unwrap();
            let len = f.len() as u8;
            let mut wire = vec![0x12, 2 + len, 0x0a, len];
            wire.extend_from_slice(f.as_bytes());
            let scip = tmp.path().join("one.scip");
            fs::write(&scip, wire).unwrap();
            let rep = index(
                &mut store,
                &r,
                "r",
                &cg_indexer::IndexOptions {
                    scip: vec![scip],
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(rep.scip.covered_files, 1);
            assert!(
                facts(&store.snapshot("r").unwrap().unwrap()).is_empty(),
                "{f}"
            );
        }
    }
}

#[test]
fn shared_primitive_header_calls_withdraw_and_recover_on_warm_index() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let header = "int Name(int);\n";
    let impl_ = "#include \"api.h\"\nint Name(int x){return x;}\n";
    let caller = "#include \"api.h\"\nint use(void){return Name(7);}\n";
    let write = |path: &str, body: &str| std::fs::write(root.join(path), body).unwrap();
    write("api.h", header);
    write("impl.c", impl_);
    write("user.c", caller);
    let mut store = Store::memory().unwrap();
    let update = |s: &mut Store| {
        index(s, root, "r", &Default::default()).unwrap();
        s.snapshot("r").unwrap().unwrap()
    };
    let facts = |s: &Snapshot| {
        s.files
            .iter()
            .flat_map(|f| f.edges.iter())
            .filter(|e| e.metadata["basis"] == "c-family-shared-header-primitive-call")
            .cloned()
            .collect::<Vec<_>>()
    };
    let first = update(&mut store);
    let baseline = facts(&first);
    assert_eq!(baseline.len(), 1);
    let noop = update(&mut store);
    assert_eq!(noop.revision, first.revision);
    assert_eq!(facts(&noop), baseline);
    assert_eq!(facts(&update(&mut Store::memory().unwrap())), baseline);

    // Header edits/removal, duplicate implementations, and explicit TU
    // configurations must withdraw only this static source proof.
    write("api.h", "void Name(int);\n");
    assert!(facts(&update(&mut store)).is_empty());
    assert!(facts(&update(&mut Store::memory().unwrap())).is_empty());
    write("api.h", header);
    assert_eq!(facts(&update(&mut store)), baseline);
    std::fs::remove_file(root.join("api.h")).unwrap();
    assert!(facts(&update(&mut store)).is_empty());
    write("api.h", header);
    assert_eq!(facts(&update(&mut store)), baseline);
    write("duplicate.c", impl_);
    assert!(facts(&update(&mut store)).is_empty());
    std::fs::remove_file(root.join("duplicate.c")).unwrap();
    assert_eq!(facts(&update(&mut store)), baseline);
    for path in ["impl.c", "user.c"] {
        let config = serde_json::json!([{"directory":root,"file":path,
            "arguments":["cc","-std=c17","-c",path]}]);
        write("compile_commands.json", &config.to_string());
        assert!(facts(&update(&mut store)).is_empty());
        assert!(facts(&update(&mut Store::memory().unwrap())).is_empty());
        std::fs::remove_file(root.join("compile_commands.json")).unwrap();
        assert_eq!(facts(&update(&mut store)), baseline);
    }
}
