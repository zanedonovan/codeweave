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
pub(super) fn edits(src: &str, ts: &[Token<'_>], pairs: &[Option<usize>], out: &mut Vec<Edit>) {
    for (i, &t) in ts.iter().enumerate() {
        if t.directive || !uppercase(t.s) {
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
