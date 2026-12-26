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

fn fixture_position(source: &str, spelling: &str) -> (u32, u32) {
    let byte = source.find(spelling).unwrap();
    let before = &source[..byte];
    (
        before.bytes().filter(|b| *b == b'\n').count() as u32 + 1,
        before.rsplit('\n').next().unwrap().encode_utf16().count() as u32,
    )
}
fn blank_fixture_layout(source: &str) -> String {
    source
        .chars()
        .map(|c| match c {
            '\r' | '\n' => c.to_string(),
            _ => " ".repeat(c.len_utf16()),
        })
        .collect()
}

#[test]
fn c_guard_physical_body_limit_composes_with_annotation_and_raw_visitor() {
    // The existing simple repeated-line test covers the numerical limit. Here
    // count physical lines that are not individual tokens: blank lines and one
    // multiline comment containing a fake close. Include an overlapping inner
    // annotation and an independent one after the guard.
    for count in [39, 40, 41] {
        for marker in ["ascii", "💡"] {
            let open = "# if defined ( __cplusplus ) // translation-unit guard\r\n";
            let body = format!("/* {marker}\r\n#endif is not a directive in this comment\n*/\r\n\n__init int hidden(void) {{ return suppressed(); }}\r\n{}", "// physical padding\n".repeat(count - 5));
            assert_eq!(body.lines().count(), count);
            let close = "#endif\r\n";
            let tail = "/*🙂*/ __init int visible(void) { return keeper(); }\r\n";
            let source = format!("{open}{body}{close}{tail}");
            let tail_masked = tail.replace("__init", "      ");
            let inside = if count <= 40 {
                blank_fixture_layout(&body)
            } else {
                body.replace("__init", "      ")
            };
            let expected = format!("{open}{inside}{close}{tail_masked}");
            let prepared = prepare("physical.h", &source, "c");
            assert_eq!(
                prepared, expected,
                "physical count={count}, marker={marker}"
            );
            assert_eq!(prepare("physical.h", prepared.as_ref(), "c"), prepared);
            assert_eq!(
                prepared
                    .split_inclusive('\n')
                    .map(|s| s.encode_utf16().count())
                    .collect::<Vec<_>>(),
                source
                    .split_inclusive('\n')
                    .map(|s| s.encode_utf16().count())
                    .collect::<Vec<_>>()
            );
            // Single-rule SDK preserves byte AND UTF16 coordinates. The
            // Unicode mask belongs to aggregate indexing, not that SDK mode.
            let single = if marker == "ascii" && count <= 40 {
                format!("{open}{}{close}{tail}", blank_fixture_layout(&body))
            } else {
                source.clone()
            };
            assert_eq!(CFamilyRule::CplusplusGuard.normalize(&source), single);
            let graph = crate::extract_raw("physical.h", &source, "c").unwrap();
            assert!(graph.diagnostics.is_empty());
            let visible: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.name == "visible" && n.kind == "function")
                .collect();
            assert_eq!(visible.len(), 1);
            assert_eq!(
                (visible[0].start_line, visible[0].start_column),
                fixture_position(&source, "int visible")
            );
            let refs: Vec<_> = graph
                .references
                .iter()
                .filter(|r| r.reference_name == "keeper" && r.reference_kind == "calls")
                .collect();
            assert_eq!(refs.len(), 1);
            assert_eq!(refs[0].from_node_id, visible[0].id);
            assert_eq!(
                (refs[0].line, refs[0].column),
                fixture_position(&source, "keeper()")
            );
            assert_eq!(
                graph
                    .nodes
                    .iter()
                    .filter(|n| n.name == "hidden" && n.kind == "function")
                    .count(),
                usize::from(count > 40)
            );
            assert_eq!(
                graph
                    .references
                    .iter()
                    .filter(|r| r.reference_name == "suppressed" && r.reference_kind == "calls")
                    .count(),
                usize::from(count > 40)
            );
        }
    }
}

#[test]
fn c_guard_nested_branch_and_continued_opening_are_not_evaluated() {
    use CFamilyRule::CplusplusGuard as G;
    for source in [
        "#ifdef __cplusplus\nint first;\n#if FLAG\nint middle;\n#elif OTHER\nint alternate;\n#else\nint last;\n#endif\nint outer;\n#endif\n",
        "#if defined(__cplusplus)\r\nint left;\r\n#else\r\nint right;\r\n#endif\r\n",
        "#if defined(__cplusplus) \\\r\n && FEATURE\r\nint live;\r\n#endif\r\n",
        "#if defined __cplusplus\n#define INNER 2 \\\n + 3\nint keep;\n#endif\n",
        "#ifdef __cplusplus\n/*\n#endif inside comment\n*/\nint incomplete;\n",
    ] {
        assert_eq!(G.normalize(source),source,"{source}");
        assert_eq!(prepare("nested.h", source, "c"),source,"{source}");
    }
    // A standalone exact inner header guard is a local source-shape rule even
    // inside an unevaluated outer conditional. The outer arms remain verbatim.
    let outer = "#if FEATURE\nint keep_left;\n#if defined __cplusplus // inner\r\n";
    let inner = "int inner_only;\r\n";
    let end = "# endif\r\n#else\nint keep_right;\n#endif\n";
    let source = format!("{outer}{inner}{end}");
    let expected = format!("{outer}{}{end}", blank_fixture_layout(inner));
    assert_eq!(G.normalize(&source), expected);
    assert_eq!(prepare("nested.h", &source, "c"), expected);
    assert_eq!(G.normalize(&expected), expected);
}

#[test]
fn cpp_raw_literal_prefix_delimiter_and_unterminated_token_boundaries() {
    // Test the lexical boundary used by the normalizer, not a second C++ parser.
    let body = "first \" quote )wrong\"\r\nclass DECOY_API Dummy {};\n/* comment-like */";
    for prefix in ["R", "u8R", "uR", "UR", "LR"] {
        for delimiter in ["", "tag", "0123456789ABCDEF"] {
            let literal = format!("{prefix}\"{delimiter}({body}){delimiter}\"");
            let source = format!("{literal}; class ACTUAL_API Kept {{}};");
            assert_eq!(
                cpp_raw_literal::end(&source, prefix, prefix.len()),
                Some(literal.len())
            );
            let tokens = tokenize(&source);
            assert_eq!(
                (tokens[0].s, tokens[0].lo, tokens[0].hi),
                (literal.as_str(), 0, literal.len())
            );
            assert!(!tokens.iter().any(|t| t.s == "DECOY_API" || t.s == "Dummy"));
            assert!(tokens.iter().any(|t| t.s == "ACTUAL_API"));
            assert_eq!(
                CFamilyRule::CppClassExport.normalize(&source),
                source.replace("ACTUAL_API", "          ")
            );
        }
    }
    for (prefix, tail) in [
        ("r", "\"tag(x)tag\""),
        ("u8", "\"tag(x)tag\""),
        ("R", " tag(x)tag\""),
        ("R", "\"0123456789ABCDEFG(x)0123456789ABCDEFG\""),
        ("R", "\"bad space(x)bad space\""),
        ("R", "\"bad\\slash(x)bad\\slash\""),
        ("R", "\"bad)tag(x)bad)tag\""),
        ("R", "\"é(x)é\""),
        ("R", "\"no_open"),
        ("R", "\"bad\ttab(x)bad\ttab\""),
    ] {
        let source = format!("{prefix}{tail}");
        assert_eq!(
            cpp_raw_literal::end(&source, prefix, prefix.len()),
            None,
            "{source:?}"
        );
    }
    // An unterminated *recognized* raw token protects through EOF. Do not
    // claim that malformed delimiter syntax is a valid C++ literal.
    let unclosed = "u8R\"tag(unclosed\nclass DECOY_API Dummy {};\n)other\" remainder";
    assert_eq!(
        cpp_raw_literal::end(unclosed, "u8R", 3),
        Some(unclosed.len())
    );
    let tokens = tokenize(unclosed);
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].s, unclosed);
    assert_eq!(prepare("literal.cpp", unclosed, "cpp"), unclosed);
}

#[test]
fn cpp_literal_directive_comment_decoys_and_real_annotation_keep_exact_raw_identity() {
    let continued = "#define MAKE \\\r\n  class MACRO_API FromMacro {};\r\n";
    let escaped =
        "const char *quoted = \"escaped \\\" quote \\\r\nclass STRING_API FromString {};\";\r\n";
    let block = "/* block decoy\r\nclass BLOCK_API FromBlock {};\r\n*/\r\n";
    let raw =
        "auto value = u8R\"tag(first \" quote )other\"\nclass RAW_API FromRaw {};\r\n)tag\";\r\n";
    let tail = "/*💡*/ class REAL_API RealClass { public: int read() { return RealCall(); } };\r\n";
    let source = format!("{continued}{escaped}{block}{raw}{tail}");
    let expected = format!(
        "{continued}{escaped}{block}{raw}{}",
        tail.replace("REAL_API", "        ")
    );
    assert_eq!(CFamilyRule::CppClassExport.normalize(&source), expected);
    let tokens = tokenize(&source);
    assert!(tokens.iter().any(|t| t.s == "MACRO_API" && t.directive));
    assert!(tokens.iter().any(|t| t.s == "REAL_API" && !t.directive));
    for decoy in ["STRING_API", "BLOCK_API", "RAW_API"] {
        assert!(!tokens.iter().any(|t| t.s == decoy));
    }
    let prepared = prepare("literal.cpp", &source, "cpp");
    assert_eq!(prepared, expected);
    assert_eq!(prepare("literal.cpp", prepared.as_ref(), "cpp"), prepared);
    // The graph visitor witness uses ordinary valid raw literal/comment/class
    // syntax; separate token tests above own the continued directive and splice.
    let graph_source = format!("{block}{raw}{tail}");
    let graph = crate::extract_raw("literal.cpp", &graph_source, "cpp").unwrap();
    assert!(graph.diagnostics.is_empty());
    let classes: Vec<_> = graph.nodes.iter().filter(|n| n.kind == "class").collect();
    assert_eq!(classes.len(), 1);
    assert_eq!(classes[0].name, "RealClass");
    assert_eq!(
        (classes[0].start_line, classes[0].start_column),
        fixture_position(&graph_source, "class REAL_API")
    );
    let method = graph
        .nodes
        .iter()
        .find(|n| n.kind == "method" && n.qualified_name == "RealClass::read")
        .unwrap();
    let calls: Vec<_> = graph
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls" && r.reference_name == "RealCall")
        .collect();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].from_node_id, method.id);
    assert_eq!(
        (calls[0].line, calls[0].column),
        fixture_position(&graph_source, "RealCall()")
    );
}

#[test]
fn c_guard_requires_a_new_logical_directive_not_a_continued_hash() {
    // GCC/G++ syntax-only witness: translation phase line splicing leaves
    // `#ifdef __cplusplus` as unused object-like macro replacement tokens,
    // not a real directive. FLAG is defined, so keep is ordinary live source.
    let source="#define FLAG 1\r\n#if FLAG\r\n#define UNUSED_REPLACEMENT \\\r\n#ifdef __cplusplus\r\n/*💡*/ int keep(void) { return 7; }\r\n#endif\r\n/*💡*/ int sentinel(void) { return keep(); }\r\n";
    let tokens = tokenize(source);
    assert_eq!(
        tokens
            .iter()
            .filter(|t| t.directive_start)
            .map(|t| t.line)
            .collect::<Vec<_>>(),
        vec![0, 1, 2, 5]
    );
    let fake = tokens.iter().find(|t| t.line == 3 && t.s == "#").unwrap();
    assert!(fake.first && fake.directive && !fake.directive_start);
    assert_eq!(CFamilyRule::CplusplusGuard.normalize(source), source);
    assert_eq!(prepare("fixture.c", source, "c"), source);
    assert_eq!(prepare("fixture.cpp", source, "cpp"), source);
    for (path, language) in [("fixture.c", "c"), ("fixture.cpp", "cpp")] {
        let graph = crate::extract_raw(path, source, language).unwrap();
        assert!(graph.diagnostics.is_empty());
        for name in ["keep", "sentinel"] {
            let nodes: Vec<_> = graph
                .nodes
                .iter()
                .filter(|n| n.name == name && n.kind == "function")
                .collect();
            assert_eq!(nodes.len(), 1);
            assert_eq!(
                (nodes[0].start_line, nodes[0].start_column),
                fixture_position(source, &format!("int {name}"))
            );
        }
        let sentinel = graph
            .nodes
            .iter()
            .find(|n| n.name == "sentinel" && n.kind == "function")
            .unwrap();
        let refs: Vec<_> = graph
            .references
            .iter()
            .filter(|r| r.reference_name == "keep" && r.reference_kind == "calls")
            .collect();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].from_node_id, sentinel.id);
        assert_eq!(
            (refs[0].line, refs[0].column),
            fixture_position(source, "keep();")
        );
    }
    // Spliced comment is a separate lexical control; no new extraction or
    // compiler acceptance claim is made for this witness.
    let comment = source.replace("#define UNUSED_REPLACEMENT", "// continued comment");
    let ts = tokenize(&comment);
    let fake = ts.iter().find(|t| t.line == 3 && t.s == "#").unwrap();
    assert!(fake.first && fake.directive && !fake.directive_start);
    assert_eq!(CFamilyRule::CplusplusGuard.normalize(&comment), comment);
    assert_eq!(prepare("comment.c", &comment, "c"), comment);
    // Do not disable genuine standalone guard masking after a decoy, nor
    // reinterpret a genuinely continued compound condition as standalone.
    let open = "#ifdef __cplusplus\r\n";
    let body = "int cpp_only(void) { return 3; }\r\n";
    let close = "#endif\r\n";
    let compound = "#if defined(__cplusplus) \\\r\n && FLAG\r\nint leave_compound;\r\n#endif\r\n";
    let combined = format!("{source}{open}{body}{close}{compound}");
    let expected = format!(
        "{source}{open}{}{close}{compound}",
        blank_fixture_layout(body)
    );
    assert_eq!(CFamilyRule::CplusplusGuard.normalize(&combined), expected);
    assert_eq!(prepare("combined.c", &combined, "c"), expected);
    assert_eq!(prepare("combined.c", &expected, "c"), expected);
}

#[test]
fn csharp_directive_looking_prose_and_verbatim_interpolation_keep_raw_identity() {
    // Library-only Mono C#6 witness. The genuine conditional remains the
    // existing branch-neutral source view; the literal lines are not directives.
    let source = r#"#define FLAG
namespace Fixture {
    /*
Class heading.
#if DOC_MARKER 💡
#else DOC_ALT
#endif
Class conclusion.
    */
    public class Notebook {
        private string HiddenIf() { return "a"; }
        private string HiddenElse() { return "b"; }
        public string Render() { return $@"prefix
#if {HiddenIf()}
#else {HiddenElse()}
#endif
suffix"; }
#if FLAG
        public string Enabled() { return "on"; }
#else
        public string Disabled() { return "off"; }
#endif
    }
}
"#
    .replace('\n', "\r\n");
    let (before, tail) = source.split_once("#if FLAG\r\n").unwrap();
    let expected = format!(
        "{before}        \r\n{}",
        tail.replace("\r\n#else\r\n", "\r\n     \r\n")
            .replace("\r\n#endif\r\n", "\r\n      \r\n")
    );
    let prepared = prepare("Fixture.cs", &source, "csharp");
    assert_eq!(prepared, expected);
    assert_eq!(prepared.len(), source.len());
    assert_eq!(prepare("Fixture.cs", prepared.as_ref(), "csharp"), prepared);
    let graph = crate::extract_raw("Fixture.cs", &source, "csharp").unwrap();
    assert!(graph.diagnostics.is_empty());
    let class = graph
        .nodes
        .iter()
        .find(|n| n.name == "Notebook" && n.kind == "class")
        .unwrap();
    assert_eq!(
        (class.start_line, class.start_column),
        fixture_position(&source, "public class Notebook")
    );
    assert_eq!(
        class.docstring.as_deref(),
        Some("Class heading.\r\nif DOC_MARKER 💡\r\nelse DOC_ALT\r\nendif\r\nClass conclusion.")
    );
    let render = graph
        .nodes
        .iter()
        .find(|n| n.name == "Render" && n.kind == "method")
        .unwrap();
    assert_eq!(
        (render.start_line, render.start_column),
        fixture_position(&source, "public string Render")
    );
    let calls: Vec<_> = graph
        .references
        .iter()
        .filter(|r| r.from_node_id == render.id && r.reference_kind == "calls")
        .map(|r| (r.reference_name.as_str(), r.line, r.column))
        .collect();
    assert_eq!(calls, vec![("HiddenIf", 14, 5), ("HiddenElse", 15, 7)]);
    for name in ["Enabled", "Disabled"] {
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|n| n.name == name && n.kind == "method")
                .count(),
            1
        );
    }
}

#[test]
fn csharp_complete_literal_spans_do_not_exempt_directives_in_interpolation_code() {
    // C#11/raw and newer interpolation forms are parser-only controls, not
    // claims of compiler acceptance or arbitrary language-version coverage.
    let raw = r####"public class RawSample {
 public string Raw() {return """
#if literal
#else literal
#endif
""";}
 public string Render() {return $$"""
#if {{Hidden()}}
#endif
""";}
 private string Hidden() {return "x";}
}
#if FLAG
class Kept {}
#endif
"####;
    let raw_expected = raw.replace(
        "\n#if FLAG\nclass Kept {}\n#endif\n",
        "\n        \nclass Kept {}\n      \n",
    );
    let nested = r#"public class C { string M()=> $@"prefix {F(@"nested ""quote""
#if nested literal
#endif
")} tail
#if outer literal
"; string F(string n)=>n; }
"#;
    let alternate = r#"public class C { string M()=> @$"prefix
#if {F()}
#endif
"; string F()=>"x"; }
"#;
    let code_directives = r#"public class C { string M()=> $@"prefix {F(
#if FLAG
1
#else
2
#endif
)} tail"; string F(int n)=>"x"; }
"#;
    let code_expected = code_directives
        .replace("#if FLAG", "        ")
        .replace("#else", "     ")
        .replace("#endif", "      ");
    for (source, expected) in [
        (raw, raw_expected.as_str()),
        (nested, nested),
        (alternate, alternate),
        (code_directives, code_expected.as_str()),
    ] {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&cg_kernel::grammar_for("csharp").unwrap())
            .unwrap();
        let original = parser.parse(source, None).unwrap();
        assert!(!original.root_node().has_error(), "{source}");
        assert_eq!(
            prepare("literal.cs", source, "csharp"),
            expected,
            "{source}"
        );
    }
}

#[test]
fn csharp_incomplete_and_erroring_shapes_cannot_supply_a_literal_exemption() {
    for (source, line) in [
        (
            "class C { string x = @\"unterminated\n#if FLAG\n",
            "#if FLAG",
        ),
        (
            "class C { string x = $@\"prefix\n#if {Call(}\n",
            "#if {Call(}",
        ),
        ("/* unclosed\n#if FLAG\n", "#if FLAG"),
        ("class C { string x = \"\"\"\n#if raw\n", "#if raw"),
    ] {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&cg_kernel::grammar_for("csharp").unwrap())
            .unwrap();
        let original = parser.parse(source, None).unwrap();
        assert!(original.root_node().has_error());
        assert!(!csharp_literal_hash(
            source,
            original.root_node(),
            source.find(line).unwrap()
        ));
        let expected = source.replace(line, &" ".repeat(line.len()));
        assert_eq!(
            prepare("incomplete.cs", source, "csharp"),
            expected,
            "{source}"
        );
    }
    let malformed =
        "/* ordinary complete comment */\n#if FLAG\nclass A {\n#else\nclass B {\n#endif\n";
    assert_eq!(
        prepare("malformed.cs", malformed, "csharp"),
        malformed
            .replace("#if FLAG", "        ")
            .replace("#else", "     ")
            .replace("#endif", "      ")
    );
}
