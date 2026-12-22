use cg_extract::extract;
use serde_json::Value;

#[test]
fn two_interfaces_and_unicode_positions_are_reported_without_source() {
    // Astral scalar is two UTF-16 columns, unlike its four UTF-8 bytes.
    let src = "/*😀*/ fun interface A {\n fun first()\n}\nfun interface B {\n fun second()\n}\n";
    let g = extract("callbacks.kt", src, "kotlin").unwrap();
    assert!(g
        .nodes
        .iter()
        .any(|n| n.kind == "method" && n.qualified_name == "A::first"));
    let ds = g
        .diagnostics
        .iter()
        .map(|d| serde_json::from_str::<Value>(d).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ds.len(), 2);
    assert_eq!(
        ds[0],
        serde_json::json!({"code":"parse_recovery","reason":"kotlin_fun_interface","partial":true,"line":1,"column":7})
    );
    assert_eq!(ds[1]["line"], 4);
    assert_eq!(ds[1]["column"], 0);
}

#[test]
fn whole_file_certificate_rejects_unrelated_or_imitated_syntax_errors() {
    let valid = "fun interface Worker {\n fun work()\n}\n";
    for bad in [
        format!("{valid}\nclass Broken {{"),
        format!("{valid}\nfun other( = "),
        "/* fun interface Worker */\nclass Broken {".into(),
        "val s = \"fun interface Worker\"\nclass Broken {".into(),
        "fun interface MissingBody {\nfun work(\n".into(),
        (0..33)
            .map(|i| format!("fun interface A{i} {{\n fun exec()\n}}\n"))
            .collect(),
    ] {
        assert!(
            extract("invalid.kt", &bad, "kotlin").is_err(),
            "incorrectly recovered invalid file"
        );
    }
    assert!(
        extract("ordinary.kt", "interface A {\n fun ping()\n}\n", "kotlin")
            .unwrap()
            .diagnostics
            .is_empty()
    );
}
