use cg_extract::extract;
use serde_json::{json, Value};

#[test]
fn original_offsets_node_identities_and_zero_based_utf16_columns_are_preserved() {
    let source = "package demo\r\nclass Bar { fun who() = \"👋alpha\" }\r\nclass Other { fun who() = \"beta\"\t}\n";
    let g = extract("a.kt", source, "kotlin").unwrap();
    let clean = source
        .replace(" \"👋alpha\" }", " \"👋alpha\";}")
        .replace("\"beta\"\t}", "\"beta\";}");
    let explicit = extract("a.kt", &clean, "kotlin").unwrap();
    assert_eq!(g.nodes, explicit.nodes);
    assert_eq!(g.references, explicit.references);
    assert_eq!(g.edges, explicit.edges);
    assert!(g.nodes.iter().any(|n| n.qualified_name == "demo::Bar::who"));
    assert!(explicit.diagnostics.is_empty());
    let want: Vec<_> = source.lines().enumerate().skip(1).map(|(row,line)|{
        let at=line.rfind('}').unwrap()-1;
        json!({"code":"parse_recovery","reason":"kotlin_terminal_member_semicolon","partial":true,
               "line":row+1,"column":line[..at].encode_utf16().count()})
    }).collect();
    let ds: Vec<_> = g
        .diagnostics
        .iter()
        .map(|v| serde_json::from_str::<Value>(v).unwrap())
        .collect();
    assert_eq!(ds, want);
}

#[test]
fn refuses_other_error_shapes_and_never_rewrites_original_input() {
    let supported = "class Bar { fun who() = \"alpha\" }";
    for denied in [
        "class Bar { fun f() = 1+ }",
        "class Bar { fun f() { println(0) } }",
        "class Bar { fun f() = 0 /* keep */ }",
        "class Bar { fun f() = 0}",
        "class Bar { fun f() = 0 \u{00a0}}",
        "class Bar { var v = 0 }",
        "class Bar { fun f() = 0",
        "val broken = (",
        "// class Bar { fun who() = 0 }",
    ] {
        assert!(
            cg_kernel::certified_kotlin_member_tree(denied).is_none(),
            "{denied}"
        );
    }
    // A package comment glued to a following class triggers an unrelated
    // hidden missing token in package_header and must not be certified.
    assert!(cg_kernel::certified_kotlin_member_tree(&format!(
        "package demo\n/*👋*/ {supported}\n"
    ))
    .is_none());
    for bad in ["val broken = (", "fun interface I {\n fun f()\n}"] {
        let mixed = format!("{supported}\n{bad}\n");
        assert!(extract("invalid.kt", &mixed, "kotlin").is_err(), "{bad}");
    }
    assert!(cg_kernel::certified_kotlin_member_tree("class Bar { fun f() = 0;}").is_none());
    assert!(cg_kernel::certified_kotlin_member_tree(&" ".repeat(4 * 1024 * 1024 + 1)).is_none());
}

#[test]
fn at_most_thirty_two_complete_single_member_class_bodies_per_file() {
    let src = (0..32)
        .map(|i| format!("class C{i} {{ fun f() = {i} }}\n"))
        .collect::<String>();
    assert_eq!(
        extract("ok.kt", &src, "kotlin").unwrap().diagnostics.len(),
        32
    );
    let excess = format!("{src}class Overflow {{ fun f() = 1 }}\n");
    assert!(extract("no.kt", &excess, "kotlin").is_err());
}
