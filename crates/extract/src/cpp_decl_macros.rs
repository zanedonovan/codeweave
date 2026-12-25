//! Layout-preserving, nonexecuting handling of the two C++ macro statement
//! families in the pinned reference's cpp-preparse-defusal tests. Preserve
//! the outer call and its expression argument whenever it can be inspected.
use super::{mask, uppercase, Edit, Token};
use regex::Regex;
use std::sync::OnceLock;

fn declaration() -> &'static Regex {
    static DECL: OnceLock<Regex> = OnceLock::new();
    DECL.get_or_init(||Regex::new(r"^\s*(?:(?:const|constexpr|volatile|struct|class|typename)\s+)*(?:auto|[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)(?:\s*<[^;]*>)?(?:\s*(?:const|volatile))*(?:\s*[*&]+\s*|\s+)(?:const\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*$").unwrap())
}
fn mock_method(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("MOCK_") else {
        return false;
    };
    let Some(mut n) = rest
        .strip_prefix("CONST_")
        .unwrap_or(rest)
        .strip_prefix("METHOD")
    else {
        return false;
    };
    n = n.strip_suffix("_T").unwrap_or(n);
    n.bytes().all(|c| c.is_ascii_digit())
}
pub(super) fn lone(ts: &[Token<'_>], i: usize) -> bool {
    let t = ts[i];
    if !t.first
        || t.s.len() < 4
        || !t.s.contains('_')
        || ts.get(i + 1).is_some_and(|x| x.line == t.line)
    {
        return false;
    }
    if i > 0
        && ts[i - 1].s.ends_with([
            '=', '+', '-', '*', '/', '%', '&', '|', '^', '<', '>', '?', ':', ',', '(', '\\',
        ])
    {
        return false;
    }
    ts.get(i + 1).is_none_or(|x| {
        x.s.starts_with("//")
            || x.s.starts_with("/*")
            || x.s
                .as_bytes()
                .first()
                .is_some_and(|c| c.is_ascii_alphabetic() || b"_#{}~".contains(c))
    })
}
fn flag_name(s: &str) -> bool {
    s.len() <= 128
        && super::ident(s)
        && !matches!(
            s,
            "alignas" | "alignof" | "and" | "and_eq" | "asm" | "auto" | "bitand"
                | "bitor" | "bool" | "break" | "case" | "catch" | "char" | "char8_t"
                | "char16_t" | "char32_t" | "class" | "compl" | "concept" | "const"
                | "consteval" | "constexpr" | "constinit" | "const_cast" | "continue"
                | "co_await" | "co_return" | "co_yield" | "decltype" | "default"
                | "delete" | "do" | "double" | "dynamic_cast" | "else" | "enum"
                | "explicit" | "export" | "extern" | "false" | "float" | "for"
                | "friend" | "goto" | "if" | "inline" | "int" | "long" | "mutable"
                | "namespace" | "new" | "noexcept" | "not" | "not_eq" | "nullptr"
                | "operator" | "or" | "or_eq" | "private" | "protected" | "public"
                | "register" | "reinterpret_cast" | "requires" | "return" | "short"
                | "signed" | "sizeof" | "static" | "static_assert" | "static_cast"
                | "struct" | "switch" | "template" | "this" | "thread_local" | "throw"
                | "true" | "try" | "typedef" | "typeid" | "typename" | "union"
                | "unsigned" | "using" | "virtual" | "void" | "volatile" | "wchar_t"
                | "while" | "xor" | "xor_eq"
        )
}

fn ordinary_description(s: &str) -> bool {
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .is_some_and(|body| {
            body.bytes().all(|b| {
                (b.is_ascii_graphic() || b == b' ') && !matches!(b, b'"' | b'\\')
            })
        })
}

/// Recognize the one observed opaque Abseil flag declaration. This is not a
/// preprocessor: we neither expand the macro nor infer a flag definition.
fn bool_flag(src: &str, ts: &[Token<'_>], i: usize) -> Option<(usize, usize)> {
    let [name, open, ty, comma1, flag, comma2, default, comma3, help, close, semi] =
        ts.get(i..i + 11)?
    else {
        return None;
    };
    let span = (name.lo, close.hi);
    if name.s != "ABSL_FLAG"
        || open.s != "("
        || ty.s != "bool"
        || comma1.s != ","
        || !flag_name(flag.s)
        || comma2.s != ","
        || !matches!(default.s, "true" | "false")
        || comma3.s != ","
        || !ordinary_description(help.s)
        || close.s != ")"
        || semi.s != ";"
        || semi.hi - name.lo > 4096
        || !src[span.0..span.1].is_ascii()
        || ts[i..i + 11].iter().any(|t| t.directive)
    {
        return None;
    }
    Some(span)
}

/// No preprocessing is evaluated. Allow only an unmistakable standalone
/// include directive, never a conditional, definition, or continued line.
fn ordinary_include(src: &str, hash: &Token<'_>) -> bool {
    static INCLUDE: OnceLock<Regex> = OnceLock::new();
    let include = INCLUDE.get_or_init(|| {
        Regex::new(r#"^#[ \t]*include[ \t]+(?:<[A-Za-z0-9_./+\-]+>|"[A-Za-z0-9_./+\-]+")[ \t]*\r?$"#)
            .unwrap()
    });
    if !hash.first || !hash.directive {
        return false;
    }
    let line_start = src[..hash.lo].rfind('\n').map_or(0, |i| i + 1);
    if line_start > 0 {
        let before = &src[..line_start - 1];
        if before.trim_end_matches([' ', '\t', '\r']).ends_with('\\') {
            return false;
        }
    }
    let line = src[hash.lo..].split('\n').next().unwrap_or_default();
    include.is_match(line)
}

/// Restrict this recovery to complete translation-unit statements. Unknown
/// scopes/conditionals and other uses of the same spelling are not authority
/// to erase a declaration. Stage all spans before applying any recovery.
fn bool_flag_edits(src: &str, ts: &[Token<'_>], out: &mut Vec<Edit>) {
    if !src.contains("ABSL_FLAG") {
        return;
    }
    // The tokenizer observes physical lines, not translation-phase splicing.
    // Any possible splice can change comment, literal or directive ownership.
    if src.split_inclusive('\n').any(|line| {
        line.strip_suffix('\n').is_some_and(|line| {
            let end = line.trim_end_matches([' ', '\t', '\r']);
            end.ends_with('\\') || end.ends_with("??/")
        })
    }) {
        return;
    }
    if ts.iter().any(|t| t.s == "#" && !ordinary_include(src, t))
        || ts.windows(2).any(|p| {
            p[0].s == "%" && p[1].s == ":" && p[0].hi == p[1].lo
        })
        || ts.windows(3).any(|p| {
            p[0].s == "?" && p[1].s == "?" && p[2].s == "="
                && p[0].hi == p[1].lo && p[1].hi == p[2].lo
        })
    {
        return;
    }
    let mut scopes = Vec::new();
    let mut spans = Vec::new();
    let mut previous = None;
    for (i, t) in ts.iter().enumerate() {
        if t.directive || t.s.starts_with("//") || t.s.starts_with("/*") {
            continue;
        }
        if t.s == "ABSL_FLAG" {
            if !scopes.is_empty() || !matches!(previous, None | Some(";")) {
                return;
            }
            let Some(span) = bool_flag(src, ts, i) else {
                return;
            };
            spans.push(span);
        }
        match t.s {
            "(" => scopes.push(")"),
            "{" => scopes.push("}"),
            "[" => scopes.push("]"),
            "[[" => scopes.push("]]"),
            ")" | "}" | "]" | "]]" => {
                if scopes.pop() != Some(t.s) {
                    return;
                }
            }
            _ => (),
        }
        previous = Some(t.s);
    }
    if scopes.is_empty() {
        for span in spans {
            mask(out, span);
        }
    }
}

pub(super) fn edits(src: &str, ts: &[Token<'_>], pairs: &[Option<usize>], out: &mut Vec<Edit>) {
    bool_flag_edits(src, ts, out);
    for (i, &t) in ts.iter().enumerate() {
        // Unsupported ABSL_FLAG shapes must not fall through to the generic
        // declaration-argument or lone-macro normalization.
        if t.directive || t.s == "ABSL_FLAG" || !uppercase(t.s) {
            continue;
        }
        if lone(ts, i) {
            mask(out, (t.lo, t.hi));
            continue;
        }
        let Some(open) = ts.get(i + 1).filter(|x| x.s == "(") else {
            continue;
        };
        let Some(end) = pairs[i + 1] else {
            continue;
        };
        if mock_method(t.s) && ts[end].hi - open.hi <= 2000 {
            let last = ts
                .get(end + 1)
                .filter(|x| x.s == ";" && x.line == ts[end].line)
                .map_or(ts[end].hi, |x| x.hi);
            mask(out, (t.lo, last));
            continue;
        }
        // The reference declaration opener admits only horizontal padding.
        if src[t.hi..open.lo]
            .bytes()
            .any(|b| !matches!(b, b' ' | b'\t'))
        {
            continue;
        }
        let mut angle = 0usize;
        for x in ts[i + 2..end].iter().take_while(|x| x.lo - open.hi < 400) {
            match x.s {
                "<" => angle += 1,
                ">" => angle = angle.saturating_sub(1),
                ">>>" => angle = angle.saturating_sub(3),
                "," if angle == 0 => {
                    let arg = &src[open.hi..x.lo];
                    if let Some(name) = declaration().captures(arg).and_then(|c| c.get(1)) {
                        mask(out, (open.hi, open.hi + name.start()));
                    }
                    break;
                }
                "(" | ")" | "=" | "{" | "}" | "[" | "]" | ";" => break,
                s if s.starts_with(['"', '\'']) || s.starts_with("//") || s.starts_with("/*") => {
                    break
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::prepare;
    #[test]
    fn absl_bool_flag_original_preserves_real_function_and_no_phantom() {
        let source = r#"ABSL_FLAG(bool, enable_foo, false, "help");
TEST_P(Fixture, Name) { EXPECT_EQ(1, 1); }
MOCK_METHOD(int, Foo, (int), (override));
void f() {
  CHECK_GT(x * y, 0);
  INSTANTIATE_TEST_SUITE_P(Prefix, Fixture, testing::Values(1));
}
"#;
        let graph = crate::extract_raw("test.cc", source, "cpp").unwrap();
        let functions: Vec<_> = graph.nodes.iter().filter(|n| n.name == "f").collect();
        assert_eq!(functions.len(), 1);
        assert_eq!((functions[0].start_line, functions[0].end_line), (4, 7));
        assert!(!graph
            .nodes
            .iter()
            .any(|n| matches!(n.name.as_str(), "enable_foo" | "ABSL_FLAG")));
    }

    #[test]
    fn absl_bool_flag_isolated_literals_keep_byte_utf16_and_crlf_offsets() {
        let text = concat!(
            "/* 💡 */\r\n",
            "ABSL_FLAG(bool, feature_enabled, true, \"feature enabled\");\r\n",
            "ABSL_FLAG(\r\n bool, second_flag, false, \"other flag\");\r\n",
            "void f() {}\r\n",
        );
        let prepared = prepare("flags.cc", text, "cpp");
        let starts: Vec<_> = text.match_indices("ABSL_FLAG").map(|(i, _)| i).collect();
        assert_eq!(starts.len(), 2);
        for start in starts {
            let end = text[start..].find(';').unwrap() + start;
            assert!(prepared[start..end].bytes().all(|b| matches!(b, b' ' | b'\n' | b'\r')));
            assert_eq!(prepared.as_bytes()[end], b';');
        }
        assert_eq!(prepared.len(), text.len());
        assert_eq!(prepared.encode_utf16().count(), text.encode_utf16().count());
        assert_eq!(
            prepared.match_indices('\n').collect::<Vec<_>>(),
            text.match_indices('\n').collect::<Vec<_>>()
        );
        assert_eq!(
            prepared.match_indices('\r').collect::<Vec<_>>(),
            text.match_indices('\r').collect::<Vec<_>>()
        );
        assert!(prepared.starts_with("/* 💡 */\r\n"));
        assert!(prepared.ends_with("void f() {}\r\n"));
        let graph = crate::extract_raw("flags.cc", text, "cpp").unwrap();
        assert!(graph
            .nodes
            .iter()
            .any(|n| n.name == "f" && n.start_line == 5 && n.end_line == 5));
        assert!(!graph.nodes.iter().any(|n| matches!(
            n.name.as_str(),
            "feature_enabled" | "second_flag" | "ABSL_FLAG"
        )));
        let with_include = "#include <absl/flags/flag.h>\nint previous;\nABSL_FLAG(bool, next_flag, true, \"help\");\n";
        let prepared = prepare("flags.cc", with_include, "cpp");
        assert!(prepared.starts_with("#include <absl/flags/flag.h>\nint previous;\n"));
        assert!(!prepared.contains("ABSL_FLAG"));
    }

    #[test]
    fn absl_bool_flag_rejects_unproved_shapes_scopes_and_decoys() {
        for text in [
            r#"OTHER_FLAG(bool, flag, true, "description");"#,
            r#"ABSL_FLAG(int, flag, 1, "description");"#,
            r#"ABSL_FLAG(bool, flag, makeDefault(), "description");"#,
            r#"ABSL_FLAG(bool, flag, 1, "description");"#,
            r#"ABSL_FLAG(bool, flag, true, description);"#,
            r#"ABSL_FLAG(bool, flag, true, "description" "more");"#,
            r#"ABSL_FLAG(bool, flag, true, "\x");"#,
            r#"ABSL_FLAG(bool, flag, true, "escaped \"quote\"");"#,
            r#"ABSL_FLAG(bool, 123flag, true, "description");"#,
            r#"ABSL_FLAG(bool, class, true, "description");"#,
            r#"ABSL_FLAG(bool, flag, TRUE, "description");"#,
            r#"ABSL_FLAG(bool, flag, true, "unterminated);"#,
            r#"ABSL_FLAG(bool, flag, true, "💡");"#,
            r#"ABSL_FLAG(bool, flag, true);"#,
            r#"ABSL_FLAG(bool, flag, true, "description", extra);"#,
            r#"ABSL_FLAG(bool, qualified::flag, true, "description");"#,
            r#"ABSL_FLAG(bool, flag, true, "description")"#,
            r#"ABSL_FLAG(bool, flag, true, "description") + other;"#,
            r#"int x = ABSL_FLAG(bool, flag, true, "description");"#,
            r#"void f() { ABSL_FLAG(bool, flag, true, "description"); }"#,
            r#"namespace flags { ABSL_FLAG(bool, flag, true, "description"); }"#,
            r#"struct S { ABSL_FLAG(bool, flag, true, "description"); };"#,
            r#"void f() { unknown(ABSL_FLAG(bool, flag, true, "description")); }"#,
            r#"void ABSL_FLAG(); ABSL_FLAG(bool, flag, true, "description");"#,
            "#define ABSL_FLAG(...) other\nABSL_FLAG(bool, flag, true, \"description\");\n",
            "#if ENABLED\nABSL_FLAG(bool, flag, true, \"description\");\n#endif\n",
            "int previous;\n#/**/if ENABLED\nABSL_FLAG(bool, flag, true, \"description\");\n#endif\n",
            "int previous;\n/*c*/ #if ENABLED\nABSL_FLAG(bool, flag, true, \"description\");\n#endif\n",
            "int previous;\n#unknown context\nABSL_FLAG(bool, flag, true, \"description\");\n",
            "%:if ENABLED\nint previous;\nABSL_FLAG(bool, flag, true, \"description\");\n%:endif\n",
            "??=if ENABLED\nint previous;\nABSL_FLAG(bool, flag, true, \"description\");\n??=endif\n",
            concat!(
                "// continuation \\",
                "\nABSL_FLAG(bool, flag, true, \"description\");\n"
            ),
            concat!(
                "%\\",
                "\n:if ENABLED\nint previous;\nABSL_FLAG(bool, flag, true, \"description\");\n%:endif\n"
            ),
            "// continuation ??/ \r\nABSL_FLAG(bool, flag, true, \"description\");\n",
            concat!(
                "int previous;\n#include \\",
                "\n <absl/flags/flag.h>\nABSL_FLAG(bool, flag, true, \"description\");\n"
            ),
            "int previous;\n#include MACRO_HEADER\nABSL_FLAG(bool, flag, true, \"description\");\n",

            "const char *r = R\"raw(ABSL_FLAG(bool, flag, true, \"description\");)raw\";",
            "// ABSL_FLAG(bool, flag, true, \"description\");\n",
            "/* ABSL_FLAG(bool, flag, true, \"description\"); */\n",
        ] {
            assert_eq!(prepare("flags.cc", text, "cpp").as_ref(), text, "{text}");
        }
        let oversized = format!("ABSL_FLAG(bool, flag, true, \"{}\");", "x".repeat(4096));
        assert_eq!(prepare("flags.cc", &oversized, "cpp").as_ref(), oversized);
    }

    #[test]
    fn absl_bool_flag_does_not_hide_unrelated_syntax_errors() {
        for trailing in [
            "void real() { if (x) { H();\n",
            "class APXCharacter;\nfriend class APXCharacter;\nclass APXCharacter { int hp; };\n",
            "_FORCE_INLINE_ String get_name() const { return H(); }\n",
        ] {
            let text = format!("ABSL_FLAG(bool, flag, true, \"description\");\n{trailing}");
            assert!(crate::extract_raw("flags.cc", &text, "cpp").is_err(), "{text}");
        }
    }

    #[test]
    fn raw_and_quoted_decoys_and_directives_are_untouched() {
        let text = r###"const char *r = u8R"custom(quote " break
MOCK_METHOD(int, Fake, (), (override));
VENDOR_BEGIN_NAMESPACE
virtual int bogus() = 0;
)custom";
#define EXAMPLE(x) ASSIGN_OR_RETURN(Type var, x)
const char *s = "MOCK_METHOD(int, Fake, (), (override))";
"###;
        assert_eq!(prepare("data.cc", text, "cpp").as_ref(), text);
    }
    #[test]
    fn declaration_arguments_are_bounded_and_keep_offsets() {
        let text="void f(){\r\n ASSIGN_OR_RETURN(std::pair<int, int> value, Build(1));\n USE(left, Keep());\n USE(f(x), Keep());\n}\n";
        let got = prepare("code.cc", text, "cpp");
        assert!(got.contains(&format!(
            "ASSIGN_OR_RETURN({}value, Build(1))",
            " ".repeat("std::pair<int, int> ".len())
        )));
        assert!(got.contains("USE(left, Keep());") && got.contains("USE(f(x), Keep());"));
        assert_eq!(got.len(), text.len());
    }
    #[test]
    fn lone_capital_identifier_in_a_multiline_expression_is_not_a_macro() {
        for text in [
            "int x =\n SOME_VALUE\n + 1;\n",
            "int x =\n SOME_VALUE\n;\n",
            "const char *s=R\"end(\nMOCK_METHOD(int, m, (), (override));\n)end\";\n",
        ] {
            assert_eq!(prepare("test.cpp", text, "cpp").as_ref(), text);
        }
    }
}
