use cg_extract::extract;
use serde_json::Value;

#[test]
fn explicit_operator_reference_uses_original_source_and_all_recovery_positions() {
    let source = "struct V {};\r\n/*🙂*/ V f(const V& a,const V* p){ a.operator+(a); return p->operator[](1); }\n";
    let g = extract("input.cpp", source, "cpp").unwrap();
    let v = g
        .diagnostics
        .iter()
        .map(|d| serde_json::from_str::<Value>(d).unwrap())
        .collect::<Vec<_>>();
    let line = source.lines().nth(1).unwrap();
    for (n, (byte, _)) in line.match_indices("operator").enumerate() {
        assert_eq!(v[n]["line"], 2);
        assert_eq!(v[n]["column"], line[..byte].encode_utf16().count());
        assert_eq!(v[n]["partial"], true);
        assert_eq!(v[n]["reason"], "cpp_explicit_member_operator");
    }
    assert_eq!(v.len(), 2);
    let refs = g
        .references
        .iter()
        .map(|r| r.reference_name.as_str())
        .collect::<Vec<_>>();
    assert!(refs.contains(&"a.operator+"));
    assert!(refs.contains(&"p.operator[]"));
    assert!(!refs.iter().any(|r| r.contains("xxxxxxxx")));
}
#[test]
fn recover_only_explicit_simple_member_errors_and_never_let_an_unrelated_error_through() {
    let single = "V f(const V& a){return a.operator+(a);}";
    for s in [
        "V f(const V& a){return a.operator=(a);}",
        "V f(const V& a){return a.operator+(a;}",
        "V f(const V& a){return a.operator+(a); } int bad=(;",
        "V f(const V& a){return (a).operator+(a);}",
        "// x.operator+(y)",
        "V f(V a,V b){ return a+b; }",
    ] {
        assert!(cg_kernel::certified_cpp_member_tree(s).is_none(), "{s}");
    }
    assert!(cg_kernel::certified_cpp_member_tree(&single.repeat(32)).is_some());
    assert!(cg_kernel::certified_cpp_member_tree(&single.repeat(33)).is_none());
    assert!(cg_kernel::certified_cpp_member_tree(&" ".repeat(4 * 1024 * 1024 + 1)).is_none());
    assert!(extract("err.cpp", &format!("{single}\n int bad=(;"), "cpp").is_err());
}
#[test]
fn empty_kotlin_member_has_same_complete_graph_as_its_explicit_semicolon_control() {
    let s = "/*🙂*/ class A { fun bar() {} }\r\nclass Friend\r\n";
    let g = extract("Main.kt", s, "kotlin").unwrap();
    let ctrl = extract("Main.kt", &s.replace("{} }", "{};}"), "kotlin").unwrap();
    assert_eq!(g.nodes, ctrl.nodes);
    assert_eq!(g.edges, ctrl.edges);
    assert_eq!(g.references, ctrl.references);
    let v: Value = serde_json::from_str(&g.diagnostics[0]).unwrap();
    assert_eq!(
        v["column"],
        s.split(" }").next().unwrap().encode_utf16().count()
    );
    assert!(ctrl.diagnostics.is_empty());
    for src in [
        "class A { fun bar() {} }\nval v=(",
        "class A { fun bar() {} }\nclass B { fun g() = 1+ }",
        "class A { fun bar() { print(1) } }",
        "class A { fun bar() { /*x*/ } }",
        "class A { fun bar() {}}",
    ] {
        assert!(
            cg_kernel::certified_kotlin_member_tree(src).is_none(),
            "{src}"
        );
    }
}
#[test]
fn explicit_operator_raw_refs_keep_inner_call_and_do_not_guess_a_complex_receiver() {
    let s="struct V { V twice() const { return this->operator+(*this); } };\r\n/*🙂*/ bool cmp(const V& a,const V& b){ return a.operator == (b); }\r\nV index(V& a){return a.operator [] (1);}\nV call(V& a){return a.operator()(1);}\nV indirect(W& w,V& b){return w.obj()->operator+(b);}";
    let g = extract("shapes.cpp", s, "cpp").unwrap();
    let refs = g
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls")
        .map(|r| r.reference_name.as_str())
        .collect::<Vec<_>>();
    for name in [
        "operator+",
        "a.operator==",
        "a.operator[]",
        "a.operator()",
        "w.obj",
    ] {
        assert!(refs.contains(&name), "{refs:?}")
    }
    assert_eq!(refs.iter().filter(|r| r.contains("operator+")).count(), 1);
    assert_eq!(g.diagnostics.len(), 5);
    let d: Value = serde_json::from_str(&g.diagnostics[1]).unwrap();
    let line = s.lines().nth(1).unwrap();
    assert_eq!(
        d["column"],
        line[..line.find("operator").unwrap()]
            .encode_utf16()
            .count()
    );
    for call in [
        "a.operator /* comment */ ==(b)",
        "a.operator\n ==(b)",
        "a.operator                 ==(b)",
        "(a).operator+(b)",
        "w.make(1)->operator+(b)",
        "w.make<V>()->operator+(b)",
        "w.make().another()->operator+(b)",
        "this.operator+(b)",
        "a.operator=(b)",
    ] {
        let code = format!("V f(V a,V b){{return {call};}}");
        assert!(
            cg_kernel::certified_cpp_member_tree(&code).is_none(),
            "{call}"
        );
    }
}
#[test]
fn only_simple_immutable_integer_kotlin_property_uses_terminal_member_certificate() {
    let s = "/*🙂*/ class Full { val x = 1 }\r\nclass Empty\r\n";
    let g = extract("Empty.kt", s, "kotlin").unwrap();
    let e = extract("Empty.kt", &s.replace("1 }", "1;}"), "kotlin").unwrap();
    assert_eq!(g.nodes, e.nodes);
    assert_eq!(g.references, e.references);
    assert_eq!(g.edges, e.edges);
    assert!(g.nodes.iter().any(|n| n.name == "Empty"));
    assert!(g.nodes.iter().any(|n| n.name == "Full"));
    assert_eq!(g.diagnostics.len(), 1);
    let at = s.lines().next().unwrap();
    let d: Value = serde_json::from_str(&g.diagnostics[0]).unwrap();
    assert_eq!(d["line"], 1);
    assert_eq!(
        d["column"],
        at[..at.rfind(" }").unwrap()].encode_utf16().count()
    );
    for x in [
        "var x = 1",
        "val x = foo()",
        "val (x,y) = other",
        "val x by lazy { 1 }",
        "val x:Long = 1",
        "val x = 0xFF",
        "val x = 1L",
        "val x =",
        "val x = 1 get() = 0",
        "val x = 1; val y = 2",
        "val x = +",
    ] {
        assert!(
            cg_kernel::certified_kotlin_member_tree(&format!("class Full {{ {x} }}\n")).is_none(),
            "{x}"
        );
    }
    assert!(extract("err.kt", &format!("{s} val bad=("), "kotlin").is_err());
}

#[test]
fn original_unscoped_friend_remains_refused_but_scoped_forward_declaration_is_not_a_class() {
    let bad = "class Hero;\nfriend class Hero;\nclass Hero { void hit(){} };";
    assert!(extract("type.cc", bad, "cpp").is_err());
    let good = "class Hero;\nstruct Guard { friend class Hero; };\nclass Hero { void hit(){} };";
    let g = extract("type.cc", good, "cpp").unwrap();
    let heroes: Vec<_> = g
        .nodes
        .iter()
        .filter(|n| n.name == "Hero" && n.kind == "class")
        .collect();
    assert_eq!(heroes.len(), 1);
    assert_eq!(heroes[0].start_line, 3);
    assert!(g.nodes.iter().any(|n| n.name == "hit"));
}
#[test]
fn companion_const_requires_single_decimal_declaration_and_clean_surroundings() {
    let source="/*🙂*/ class Owner {\r\n  companion object { const val MAX = 3 }\r\n  fun read() = MAX\r\n}\r\n";
    let x = extract("owner.kt", source, "kotlin").unwrap();
    let y = extract("owner.kt", &source.replace("3 }", "3;}"), "kotlin").unwrap();
    assert_eq!(
        (x.nodes, x.edges, x.references),
        (y.nodes, y.edges, y.references)
    );
    assert_eq!(x.diagnostics.len(), 1);
    let diagnostic: Value = serde_json::from_str(&x.diagnostics[0]).unwrap();
    assert_eq!(diagnostic["line"], 2);
    for declaration in [
        "const var MAX = 3",
        "const val MAX = 0xff",
        "val MAX = 3",
        "const val MAX = 3L",
        "const val MAX=make()",
        "const val MAX =",
        "fun max() = 3",
        "const val A=1; const val MAX=2",
    ] {
        let s = source.replace("const val MAX = 3", declaration);
        assert!(
            cg_kernel::certified_kotlin_member_tree(&s).is_none(),
            "{declaration}"
        );
    }
    assert!(cg_kernel::certified_kotlin_member_tree(&format!("{source} val broken = (")).is_none());
}

#[test]
fn swift_selector_candidates_are_source_attached_owner_qualified_and_readonly_aware() {
    use cg_extract::swift_objc as s;
    let src="import Foundation // 🙂\nclass Chart: NSObject {\r\n @objc(drawX:andY:) func animate(x: Double, y: Double) {}\r\n @objc static func play(song x:String) {}\n @objc var title: String { \"visible\" }\n @objc var label: String = \"\"\n // @objc(decoy:)\n func hidden(n:Int) {}\n @nonobjc func never() {}\n}\nclass Decoy: NSObject {\n @objc(drawX:andY:) func wrong(x:Double,y:Double) {}\n}\n";
    let g = extract("Chart.swift", src, "swift").unwrap();
    let raw = cg_extract::extract_raw("Chart.swift", src, "swift").unwrap();
    assert!(raw
        .nodes
        .iter()
        .all(|n| n.metadata.get("objcSelectorCandidate").is_none()));
    let files = [g];
    let id = |name: &str| {
        files[0]
            .nodes
            .iter()
            .find(|n| n.qualified_name == name)
            .unwrap()
            .id
            .as_str()
    };
    let owner = Some(id("Chart"));
    let find = |sel, cl| s::lookup(&files, owner, cl, sel).map(|n| n.qualified_name.as_str());
    assert_eq!(find("drawX:andY:", false), Some("Chart::animate"));
    assert_eq!(find("playWithSong:", true), Some("Chart::play"));
    assert_eq!(find("playWithSong:", false), None);
    assert_eq!(find("title", false), Some("Chart::title"));
    assert_eq!(find("setTitle:", false), None);
    assert_eq!(find("setLabel:", false), Some("Chart::label"));
    assert_eq!(find("label", false), Some("Chart::label"));
    for k in [
        "decoy:",
        "hiddenWithN:",
        "never",
        "animateWithX:y:",
        "drawX:",
        "",
    ] {
        assert_eq!(find(k, false), None, "{k}")
    }
    assert!(s::lookup(&files, None, false, "drawX:andY:").is_none());
    assert_eq!(
        s::lookup(&files, Some(id("Decoy")), false, "drawX:andY:")
            .unwrap()
            .name,
        "wrong"
    );
    let a = files[0].nodes.iter().find(|n| n.name == "animate").unwrap();
    assert_eq!((a.start_line, a.start_column), (3, 1));
    assert!(!files[0]
        .edges
        .iter()
        .any(|e| e.metadata.get("objcSelectorCandidate").is_some()));
}
#[test]
fn swift_selector_refuses_invalid_or_colliding_attributes_and_competing_source() {
    use cg_extract::swift_objc as s;
    for src in [
        "func a() { print(\"@objc(fake:)\") }",
        "// @objc(fake)\nfunc a(){}",
        "@objc func a(){}\nfunc b(){}",
        "@nonobjc @objc func f(){}",
        "@objc(\"bad\") func f(){}",
        "/* @objc */func f( ",
        "@objc @objc func f(){}",
    ] {
        assert!(s::exposure(src).is_none(), "{src}");
    }
    for (name, l, override_) in [
        ("bad!", vec![None], None),
        ("good", vec![Some("a"), None], None),
        ("good", vec![None], Some("wrong")),
        ("good", vec![], Some("wrong:")),
        ("good", vec![Some("x")], Some(":")),
    ] {
        assert!(s::method(name, &l, override_).is_none())
    }
    assert!(s::initializer(&[None], &[], None).is_none());
    assert!(s::initializer(&[None], &["_"], None).is_none());
    assert!(s::accessors("", None, true).is_none());
    assert!(s::accessors("safe", Some("bad:"), false).is_none());
    assert!(s::swift_names("bad::").is_empty());
    assert!(!s::selector_shaped("a::"));
    assert_eq!(s::swift_names("set:"), vec!["set"]);
    let src="class A {\n@objc(tick:) func a(_ x: Int){}\n@objc(tick:) func b(_ x: Int){}\n@objc(bad:) func wrong(){}\n}\n";
    for input in [src.to_owned(), format!("#if DEBUG\n{src}\n#endif")] {
        let g = extract("dups.swift", &input, "swift").unwrap();
        assert!(g
            .nodes
            .iter()
            .all(|n| n.metadata.get("objcSelectorCandidate").is_none()));
    }
}
#[test]
fn objective_c_actual_site_needs_explicit_scoped_owner_and_matching_selector() {
    use cg_extract::swift_objc as s;
    let swift = extract(
        "Chart.swift",
        "@objc(PublicChart) class Chart: NSObject {\n@objc(ping:) func foo(_ x:Int) {}\n}\n",
        "swift",
    )
    .unwrap();
    let input = "@implementation Caller\n- (void)go:(PublicChart*)c { [c ping:1]; }\n@end\n";
    let mut objc = extract("Caller.m", input, "objc").unwrap();
    objc.source = Some(input.into());
    let owner = swift
        .nodes
        .iter()
        .find(|n| n.name == "Chart")
        .unwrap()
        .id
        .clone();
    let site = objc
        .references
        .iter()
        .find(|r| r.reference_name == "c.ping:")
        .unwrap()
        .clone();
    let mut files = vec![swift, objc];
    assert_eq!(
        s::lookup_for_site(&files, "Caller.m", &site, Some(&owner), false)
            .unwrap()
            .name,
        "foo"
    );
    assert!(s::lookup_for_site(&files, "Caller.m", &site, None, false).is_none());
    assert!(s::lookup_for_site(&files, "Other.m", &site, Some(&owner), false).is_none());
    assert!(s::lookup_for_site(&files, "Caller.m", &site, Some(&owner), true).is_none());
    let mut fake = site.clone();
    fake.column += 1;
    assert!(s::lookup_for_site(&files, "Caller.m", &fake, Some(&owner), false).is_none());
    for wrong in [
        input.replace("PublicChart*", "Decoy*"),
        input.replace("[c ping:1];", "c=nil; [c ping:1];"),
    ] {
        let mut f = extract("Caller.m", &wrong, "objc").unwrap();
        let at = f
            .references
            .iter()
            .find(|r| r.reference_name == "c.ping:")
            .unwrap()
            .clone();
        f.source = Some(wrong);
        assert!(
            s::lookup_for_site(&[files[0].clone(), f], "Caller.m", &at, Some(&owner), false)
                .is_none()
        );
    }
    let text = files[1].source.take().unwrap();
    assert!(s::lookup_for_site(&files, "Caller.m", &site, Some(&owner), false).is_none());
    files[1].source = Some(text);
    files[0].nodes[0].scip_symbol = Some("test marker".into());
    assert!(s::lookup_for_site(&files, "Caller.m", &site, Some(&owner), false).is_none());
}

#[test]
fn c_family_single_rule_requires_its_own_shape_and_preserves_literal_directive_coordinates() {
    use cg_extract::CFamilyRule::*;
    let src="/*🙂*/\r\nclass EXAMPLE_API Widget {};\r\nMY_API int answer();\r\n#define X class DOC_API Doc {}\nconst char *r=R \"raw\";\n";
    let class = CppClassExport.normalize(src);
    let member = CppMemberExport.normalize(src);
    assert!(!class.contains("EXAMPLE_API") && class.contains("MY_API int answer"));
    assert!(member.contains("class EXAMPLE_API") && !member.contains("MY_API int answer"));
    for normalized in [class, member] {
        assert_eq!(normalized.len(), src.len());
        assert_eq!(
            normalized.encode_utf16().count(),
            src.encode_utf16().count()
        );
        assert_eq!(normalized.find("Widget"), src.find("Widget"));
        assert!(normalized.contains("#define X class DOC_API Doc {}"));
        assert_eq!(src.lines().count(), normalized.lines().count());
    }
    let raw = "auto x=u8R\"custom(literal \" text\nclass FAKE_API Dummy {};\n)custom\";\n";
    assert_eq!(CppClassExport.normalize(raw), raw);
    let cont = "#define BODY \\\nclass DOC_API More {};\n";
    assert_eq!(CppClassExport.normalize(cont), cont);
    let utf8 = "UPROPERTY(🙂)\nint field;\n";
    assert_eq!(CppReflection.normalize(utf8), utf8);
    let huge = "X".repeat(4 * 1024 * 1024 + 1);
    assert!(matches!(
        CppClassExport.normalize(&huge),
        std::borrow::Cow::Borrowed(_)
    ));
}
#[test]
fn c_guards_and_cpp_type_names_do_not_hide_independent_semantics() {
    use cg_extract::CFamilyRule::*;
    for src in [
        "/*\n#ifdef __cplusplus\nnot code\n#endif\n*/\n",
        "#if defined(__cplusplus) || FEATURE\nint true_for_c;\n#endif\n",
        "#ifndef __cplusplus\nint c;\n#endif\n",
        "#ifdef __cplusplus\n#define A 3\n#endif\n",
    ] {
        assert_eq!(CplusplusGuard.normalize(src), src);
    }
    let guard = "#ifdef __cplusplus\r\nextern \"C\" {\r\n#endif\r\nint c_api(void);\r\n";
    assert!(!CplusplusGuard.normalize(guard).contains("extern"));
    assert!(CplusplusGuard.normalize(guard).contains("int c_api(void);"));
    let classes="class FOO final { public: int value; };\nstruct Base {}; struct BAR final : Base {};\nclass API Named final {};\n";
    let class_view = CppClassExport.normalize(classes);
    assert!(class_view.contains("class FOO final"));
    assert!(class_view.contains("struct BAR final"));
    assert!(class_view.contains("Named final") && !class_view.contains(" API "));
    let graph = extract("classes.hpp", classes, "cpp").unwrap();
    for name in ["FOO", "BAR", "Named"] {
        assert!(
            graph
                .nodes
                .iter()
                .any(|n| n.name == name && matches!(n.kind.as_str(), "class" | "struct")),
            "{name}"
        );
    }
    let decoys =
        "using MY_API = int;\nMY_API value;\nint flag = MY_API + 1;\nint IDLE(int UNUSED);\n";
    assert_eq!(CppMemberExport.normalize(decoys), decoys);
    assert_eq!(CTrailingParameter.normalize(decoys), decoys);
    let valid_parameter_names="typedef int T; struct Item { int x; }; void inspect(const T UNUSED, struct Item MAYBE_UNUSED);";
    assert_eq!(
        CTrailingParameter.normalize(valid_parameter_names),
        valid_parameter_names
    );
    assert_eq!(
        CNamedVariadic.normalize("#define F(a, ...) f(a,__VA_ARGS__)"),
        "#define F(a, ...) f(a,__VA_ARGS__)"
    );
    let cc = "static int run(int argc UNUSED) { return argc; }";
    assert!(CTrailingParameter
        .normalize(cc)
        .contains("int argc       )"));
    assert_eq!(CAutoInference.normalize(cc), cc);
    assert_eq!(
        cg_kernel::strip_cpp_template_args("p::Outer<int>::Inner"),
        "p::Outer::Inner"
    );
    assert_eq!(
        cg_kernel::recover_mangled_cpp_name("operator unsigned int".into()),
        "operator unsigned int"
    );
}

#[test]
fn explicit_dereference_member_is_a_source_use_not_blanket_operator_recovery() {
    let source = "struct It { int operator*() const { return 1; } };\r\n/* 🧭 */ int read_it(const It &it) { return it.operator *(); }\r\n";
    let g = extract("fixture.cpp", source, "cpp").unwrap();
    let r = g
        .references
        .iter()
        .find(|r| r.reference_name == "it.operator*")
        .unwrap();
    assert_eq!(
        (r.line, r.column),
        (
            2,
            source
                .lines()
                .nth(1)
                .unwrap()
                .split("it.operator")
                .next()
                .unwrap()
                .encode_utf16()
                .count() as u32
        )
    );
    assert!(g
        .diagnostics
        .iter()
        .any(|d| d.contains("cpp_explicit_member_operator")));
    for bad in [
        source.replace("operator *()", "operator *(other)"),
        source.replace("operator *()", "operator /* ambiguous */ *()"),
        source.replace("operator *()", "operator **()"),
        format!("{} int missing = (;", source),
    ] {
        assert!(extract("fixture.cpp", &bad, "cpp").is_err(), "{bad}");
    }
}
