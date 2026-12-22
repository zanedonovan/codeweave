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
