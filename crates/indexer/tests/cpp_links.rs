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
