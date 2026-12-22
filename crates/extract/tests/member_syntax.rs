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
