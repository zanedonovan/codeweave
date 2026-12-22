use super::*;
#[test]
fn matches_pinned_preparser_on_real_syntax_inputs() {
    let gold: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../preparse-oracle.json")).unwrap();
    assert_eq!(gold.len(), 17);
    let mut fail = vec![];
    for c in gold {
        let get = |k: &str| c[k].as_str().unwrap();
        let actual = prepare(get("path"), get("source"), get("lang"));
        // The original regex masks macro-looking words *inside* comments
        // and string literals. Lexical preservation is a documented difference.
        if get("name") == "preserve-strings" {
            assert_ne!(
                get("source"),
                get("expected"),
                "original contrast case silently changed"
            );
            assert_eq!(actual, get("source"));
            continue;
        }
        if actual != get("expected") {
            fail.push(format!(
                "{}:\nactual:   {:?}\nexpected: {:?}",
                get("name"),
                actual,
                get("expected")
            ))
        }
    }
    assert!(fail.is_empty(), "{}", fail.join("\n"));
}
#[test]
fn skips_duplicate_zero_width_and_overlapping_edits_in_utf16_units() {
    let source = "A😀BC\r\n";
    let edits = vec![
        Edit {
            span: (0, 1),
            text: Some("Z".into()),
        },
        Edit {
            span: (1, 5),
            text: None,
        },
        Edit {
            span: (5, 6),
            text: None,
        },
        Edit {
            span: (1, 1),
            text: None,
        },
        Edit {
            span: (1, 5),
            text: Some("not chosen".into()),
        },
    ];
    assert_eq!(apply(source, edits), "Z   C\r\n");
}

#[test]
fn cuda_launch_budget_language_scope_and_statement_boundary_are_observable() {
    let launch = |n: usize| {
        format!(
            "void f() {{ kernel<<<{}>>>(x); }}\n",
            format!("1,2{}", " ".repeat(n - 3))
        )
    };
    let limit = launch(394);
    let outside = launch(395);
    assert!(!prepare("x.CUH", &limit, "cpp").contains("<<<")); // exactly 400 bytes with delimiters
    assert_eq!(prepare("x.cu", &outside, "cpp").as_ref(), outside);
    assert_eq!(prepare("plain.cpp", &limit, "cpp").as_ref(), limit);
    let fake = format!("// cudaStream_t is a comment\n{limit}");
    assert_eq!(prepare("plain.cpp", &fake, "cpp").as_ref(), fake);
    let macro_only = format!("#define TAG __global__\n{limit}");
    assert_eq!(prepare("ordinary.h", &macro_only, "cpp"), macro_only);
    let token = format!("cudaStream_t stream;\n{limit}");
    assert!(!prepare("x.h", &token, "cpp").contains("<<<"));
    for s in [
        "void f(){ kernel<<<x; y>>>(arg); }",
        "void f(){ kernel<<<x, y(arg); }",
    ] {
        assert_eq!(prepare("x.cu", s, "cpp").as_ref(), s);
    }
}
#[test]
fn real_metal_attribute_masks_keep_line_endings_and_utf16_locations_but_not_lookalikes() {
    let s = "void shade(float x [[user(\"🙂\"),\r\n buffer(0)]]);\r\nint after;\r\n";
    let p = prepare("x.MeTaL", s, "cpp");
    assert!(!p.contains("buffer"));
    assert_eq!(p.matches("\r\n").count(), s.matches("\r\n").count());
    assert_eq!(
        p.split("\r\n")
            .map(|l| l.encode_utf16().count())
            .collect::<Vec<_>>(),
        s.split("\r\n")
            .map(|l| l.encode_utf16().count())
            .collect::<Vec<_>>()
    );
    assert_eq!(prepare("x.cpp", s, "cpp"), s);
    for text in [
        "void f(int x [[v[1]]]);",
        "void f(int x [[v; y]]);",
        "void f(int x [[v(x));",
        "// [[foo(1)]]\n",
        "const char*s=R\"tag([[foo(1)]])tag\";",
    ] {
        assert_eq!(prepare("x.metal", text, "cpp").as_ref(), text);
    }
}
#[test]
fn c_header_guard_requires_short_standalone_body_and_preserves_c_or_cpp_alternatives() {
    for count in [0, 1, 39, 40, 41] {
        let body = "int guarded;\r\n".repeat(count);
        let source = format!("#ifdef __cplusplus\r\n{body}#endif\r\nint visible;\n");
        let p = prepare("x.h", &source, "c");
        assert_eq!(p.contains("guarded"), count > 40);
        assert!(p.ends_with("#endif\r\nint visible;\n"));
        assert_eq!(p.matches('\n').count(), source.matches('\n').count());
        assert_eq!(prepare("x.hpp", &source, "cpp"), source);
    }
    for source in [
        "#ifdef __cplusplus\n#define FEATURE 1\nint real;\n#endif\n",
        "#ifdef __cplusplus\n#if FLAG\nint real;\n#endif\n#endif\n",
        "#ifdef __cplusplus\nint incomplete;",
    ] {
        assert_eq!(prepare("x.h", source, "c").as_ref(), source);
    }
}
#[test]
fn gnu_named_variadic_only_changes_the_contiguous_macro_parameter() {
    let src="#define TRACE(xs...) call(xs)\n#define ALIAS(xs) xs...\nint x=call(items...);\n#define OUTER(f(x), xs...) x\n";
    let prep = prepare("x.h", src, "c");
    assert!(prep.contains("TRACE(xs   )"));
    assert!(prep.contains("ALIAS(xs) xs..."));
    assert!(prep.contains("call(items...)"));
    assert!(prep.contains("OUTER(f(x), xs...)"));
    assert_eq!(prep.len(), src.len());
}
#[test]
fn pure_virtual_scan_does_not_cross_a_directive_or_the_160_byte_suffix_budget() {
    let source = |gap: &str| format!("struct X {{ virtual int f(){gap}= 0; }};\n");
    let limit = source(&" ".repeat(160));
    let outside = source(&" ".repeat(161));
    assert!(!prepare("x.cpp", &limit, "cpp").contains("= 0;"));
    assert_eq!(prepare("x.cpp", &outside, "cpp"), outside);
    for code in [
        "struct X{ int f() const = 0; };",
        "struct X{ virtual int f() something = 0; };",
        "struct X{ virtual int f\n#define F 1\n() = 0; };",
        "#define F(x) virtual int f() = 0;\n",
    ] {
        assert_eq!(prepare("x.cpp", code, "cpp").as_ref(), code);
    }
}

#[test]
fn aggregate_unicode_mask_and_isolated_byte_preserving_rule_are_distinct() {
    let source = "#ifdef __cplusplus\r\nextern \"C\" { /* 💡 */\r\n#endif\r\nint after;\r\n";
    let aggregate = prepare("api.h", source, "c");
    assert!(!aggregate.contains("extern"));
    assert!(aggregate.ends_with("#endif\r\nint after;\r\n"));
    let columns = |s: &str| {
        s.split("\r\n")
            .map(|line| line.encode_utf16().count())
            .collect::<Vec<_>>()
    };
    assert_eq!(columns(&aggregate), columns(source));
    assert_ne!(aggregate.find("int after"), source.find("int after"));
    assert_eq!(CFamilyRule::CplusplusGuard.normalize(source), source);
    let ascii = source.replace("💡", "ok");
    let single = CFamilyRule::CplusplusGuard.normalize(&ascii);
    assert!(!single.contains("extern"));
    assert_eq!(single.find("int after"), ascii.find("int after"));
}

#[test]
fn plain_free_cpp_inline_is_scoped_complete_and_does_not_shift_names() {
    let source = "/* 💡 */\r\n_ALWAYS_INLINE_ Vector2 get_pos(int x) { if (x) { return H(); } return {}; }\r\n";
    let view = CFamilyRule::CppInline.normalize(source);
    assert!(!view.contains("_ALWAYS_INLINE_"));
    assert_eq!(view.find("get_pos"), source.find("get_pos"));
    assert_eq!(view.matches("\r\n").count(), 2);
    let graph = crate::extract("subject.cpp", source, "cpp").unwrap();
    let node = graph.nodes.iter().find(|n| n.name == "get_pos").unwrap();
    assert_eq!(node.kind, "function");
    assert_eq!(node.start_line, 2);
    let member = "struct M { _FORCE_INLINE_ String getter() const { return H(); } };";
    assert!(!CFamilyRule::CppInline
        .normalize(member)
        .contains("_FORCE_INLINE_"));
    for input in [
        "_FORCE_INLINE_ String getter() const { return H(); }",
        "_ALWAYS_INLINE_ Vector2 get_pos() volatile {}",
        "_ALWAYS_INLINE_ Vector2 get_pos() ;",
        "_ALWAYS_INLINE_ Vector2 get_pos() {",
        "_ALWAYS_INLINE_ Vector2 get_pos( {}",
        "_ALWAYS_INLINE_ Vector2* get_pos() { return nullptr; }",
        "_ALWAYS_INLINE_ int value;",
        "void f(){ _ALWAYS_INLINE_ Vector2 get_pos() { return H(); } }",
        "x =\n_ALWAYS_INLINE_ Vector2 get_pos() {}",
        "#define S _ALWAYS_INLINE_ Vector2 get_pos() {}\n",
        "/* _ALWAYS_INLINE_ Vector2 get_pos() {} */",
        "const char* text=R\"raw(_ALWAYS_INLINE_ Vector2 get_pos() {})raw\";",
        "_ALWAYS_INLINE_ Vector2 get_pos() {\n#if FLAG\n return H();\n#endif\n}",
    ] {
        assert_eq!(CFamilyRule::CppInline.normalize(input), input, "{input}");
    }
    let too_large = format!("_ALWAYS_INLINE_ Vector2 get_pos() {{{}}}", ";".repeat(256));
    assert_eq!(CFamilyRule::CppInline.normalize(&too_large), too_large);
}

#[test]
fn isolated_shader_helpers_protect_malformed_lexemes_ordinary_cpp_and_unicode() {
    use CFamilyRule::{CudaConstructs as C, MetalAttributes as M};
    for src in [
        "f<<<1+,2>>>(v);",
        "f<<< ,2>>>(v);",
        "f<<<1,>>>(v);",
        "f<<<  >>>(v);",
        "f<<<1,2,3,4,5>>>(v);",
        "f<<<a],b>>>(v);",
        "f<<<a{,b>>>(v);",
        "f<<<grid,block>>> x;",
        "x > <<<grid,block>>>(v);",
        "// f<<<dim3{1},2>>>(y)\n",
        "#define LAUNCH \\\n f<<<1,2>>>(z)",
        "auto s=R\"raw(f<<<3,4>>>(v))raw\";",
        "f<<<a/* preserve */,b>>>(v);",
        "f<<<1,[[index]]>>>(v);",
        "if<<<1,2>>>(v);",
    ] {
        assert_eq!(C.normalize(src), src, "{src}");
    }
    for src in [
        "p [[buffer(1+)]];",
        "p [[attr(2,,3)]];",
        "p [[x(y]];",
        "p [[x + y]];",
        "p [[one,]];",
        "p [[x((1))]];",
        "#define A \\\n [[attr(3)]]",
        "auto s=R\"str([[user(x)]])str\";",
        "p [[x/* kept */]];",
        "p [[user(\"🙂\")]];",
    ] {
        assert_eq!(M.normalize(src), src, "{src}");
    }
    let raw = "/*🙂*/ templ<float,32><<<dim3{1,2},\r\n block(2)>>>(y);";
    let p = C.normalize(raw);
    assert!(!p.contains("<<<"));
    assert!(p.ends_with("(y);"));
    assert_eq!(p.len(), raw.len());
    assert_eq!(p.find("\r\n"), raw.find("\r\n"));
    assert_eq!(M.normalize(raw), raw);
    let attr = "float x [[position]]; f<<<1,2>>>(v);";
    assert!(M.normalize(attr).contains("<<<"));
    assert!(C.normalize(attr).contains("[[position]]"));
}

#[test]
fn actual_shader_stage_is_not_a_return_type_or_a_cross_dialect_keyword() {
    let source="// 🙂\r\nstruct Uniform {};\r\n  fragment float shade(constant Uniform &u [[buffer(0)]]) { return 1; }\r\n";
    let f = crate::extract("skin.metal", source, "cpp").unwrap();
    let n = f.nodes.iter().find(|n| n.name == "shade").unwrap();
    assert_eq!((n.start_line, n.start_column), (3, 2));
    assert_eq!(n.metadata["metalStage"], "fragment");
    assert_eq!(n.metadata["returnType"], "float");
    let plain = "struct vertex {}; vertex shade() { return {}; }\n";
    let f = crate::extract("skin.cpp", plain, "cpp").unwrap();
    assert!(f
        .nodes
        .iter()
        .all(|n| n.metadata.get("metalStage").is_none()));
    for src in [
        "#define fragment\nfragment float f() {return 1;}",
        "// fragment float f() { }",
        "struct S {\nfragment float f() {return 1;} };",
        "#if 0\nfragment float f() {}\n#endif",
        "fragment float f();",
        "fragment float f() { return 1+; }",
        "fragment float f( { }",
        "fragment float f(weird Uniform &u) { return 1; }",
    ] {
        match crate::extract("probe.metal", src, "cpp") {
            Err(_) => {}
            Ok(f) => assert!(
                f.nodes
                    .iter()
                    .all(|n| n.metadata.get("metalStage").is_none()),
                "{src}"
            ),
        }
    }
    let mut many = String::new();
    for i in 0..180 {
        many.push_str(&format!("kernel void job{i}() {{}}\n"));
    }
    let f = crate::extract("many.metal", &many, "cpp").unwrap();
    assert_eq!(
        f.nodes
            .iter()
            .filter(|n| n.metadata["metalStage"] == "kernel")
            .count(),
        180
    );
}
