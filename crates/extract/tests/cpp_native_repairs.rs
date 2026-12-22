use cg_extract::extract;
use serde_json::Value;

#[test]
fn missing_newline_only_for_a_complete_quoted_or_system_include() {
    for (lang, file, src) in [
        ("cpp", "a.cpp", "#include <a>"),
        ("c", "a.c", "#include \"b.h\""),
        ("cpp", "a.hpp", "int x;\n#include \"ä.h\""),
    ] {
        let g = extract(file, src, lang).unwrap();
        assert_eq!(g.diagnostics.len(), 1);
        let d: Value = serde_json::from_str(&g.diagnostics[0]).unwrap();
        assert_eq!(d["code"], "parse_recovery");
        assert_eq!(d["reason"], "cpp_include_eof_newline");
        assert_eq!(d["partial"], true);
        assert!(g.nodes.iter().any(|n| n.kind == "import"));
        assert_eq!(
            d["column"],
            src.rsplit('\n').next().unwrap().encode_utf16().count()
        );
    }
    for bad in [
        "#include <broken",
        "#include \"unclosed",
        "#include <",
        "int bad( = ;\n#include <a>",
    ] {
        assert!(extract("invalid.cpp", bad, "cpp").is_err());
    }
    assert!(extract("a.cpp", "#include <a>\n", "cpp")
        .unwrap()
        .diagnostics
        .is_empty());
}

#[test]
fn virtual_methods_without_definitions_are_not_ordinary_member_initializers() {
    // Shapes from original cpp-preparse-defusal.test.ts (MIT), with string
    // decoys and a multiline override for token/range coverage.
    let src = r#"class Base {
public:
 virtual int Read(int i) const = 0;
 virtual ~Base() = 0;
 int no_virtual(int i) = 0;
 void (*callback)(int) = 0;
 int plain = 0;
 void default_arg(int x = 0);
 virtual int existing(){ return 1;}
};
class Child : public Base {
public:
 int Read(int i) const override
 = 0;
};
const char *s = "virtual int decoy() = 0;";
"#;
    let g = extract("shapes.hpp", src, "cpp").unwrap();
    let methods = g
        .nodes
        .iter()
        .filter(|n| n.kind == "method")
        .map(|n| n.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(methods.iter().filter(|&&s| s == "Read").count(), 2);
    assert!(methods.contains(&"~Base") && methods.contains(&"existing"));
    for not_method in ["callback", "no_virtual", "default_arg", "decoy", "plain"] {
        assert!(!methods.contains(&not_method));
    }
    assert!(g.diagnostics.is_empty());
}
