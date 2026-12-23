//! Comment projections for source inspection, never evidence of execution.
//! Use Bytes for consumers indexing original UTF-8 byte/line positions. UTF16
//! instead keeps UTF-16 offsets; its byte indices cannot index the source.
use std::{borrow::Cow, ops::Range};
use tree_sitter::{Node, Parser};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Coordinates {
    Bytes,
    Utf16,
}
const LIMIT: usize = 4 * 1024 * 1024;

struct Projection<'s> {
    src: &'s str,
    out: Option<String>,
    cursor: usize,
    units: Coordinates,
}
impl<'s> Projection<'s> {
    fn new(src: &'s str, units: Coordinates) -> Self {
        Self {
            src,
            out: None,
            cursor: 0,
            units,
        }
    }
    fn hide(&mut self, r: Range<usize>) -> Option<()> {
        if r.start < self.cursor {
            return None;
        }
        let before = self.src.get(self.cursor..r.start)?;
        let span = self.src.get(r.clone())?;
        let out = self
            .out
            .get_or_insert_with(|| String::with_capacity(self.src.len()));
        out.push_str(before);
        for c in span.chars() {
            if c == '\n' {
                out.push('\n')
            } else {
                let width = match self.units {
                    Coordinates::Bytes => c.len_utf8(),
                    Coordinates::Utf16 => c.len_utf16(),
                };
                out.push_str(&"    "[..width])
            }
        }
        self.cursor = r.end;
        Some(())
    }
    fn finish(self) -> Cow<'s, str> {
        match self.out {
            None => Cow::Borrowed(self.src),
            Some(mut out) => {
                out.push_str(&self.src[self.cursor..]);
                Cow::Owned(out)
            }
        }
    }
}
fn document_string(n: Node<'_>, src: &str) -> bool {
    if n.kind() != "string" {
        return false;
    }
    let Some(text) = src.get(n.byte_range()) else {
        return false;
    };
    if !(text.starts_with("\"\"\"") || text.starts_with("'''")) {
        return false;
    }
    let Some(stmt) = n
        .parent()
        .filter(|s| s.kind() == "expression_statement" && s.named_child_count() == 1)
    else {
        return false;
    };
    let Some(scope) = stmt
        .parent()
        .filter(|s| matches!(s.kind(), "block" | "module"))
    else {
        return false;
    };
    if scope.kind() == "block"
        && !scope
            .parent()
            .is_some_and(|p| matches!(p.kind(), "class_definition" | "function_definition"))
    {
        return false;
    }
    let mut previous = stmt.prev_named_sibling();
    while let Some(p) = previous {
        if !p.is_extra() {
            return false;
        };
        previous = p.prev_named_sibling()
    }
    true
}
fn from_tree<'s>(
    src: &'s str,
    root: Node<'_>,
    units: Coordinates,
    py: bool,
) -> Option<Cow<'s, str>> {
    if root.end_byte() > src.len() {
        return None;
    }
    let mut out = Projection::new(src, units);
    let mut cursor = root.walk();
    loop {
        let n = cursor.node();
        let k = n.kind();
        if matches!(
            k,
            "comment" | "line_comment" | "block_comment" | "multiline_comment"
        ) || (py && document_string(n, src))
        {
            out.hide(n.byte_range())?
        } else if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return Some(out.finish());
            }
        }
    }
}
pub(super) fn c_tree_projection<'s>(src: &'s str, root: Node<'_>) -> Option<Cow<'s, str>> {
    if src.len() > LIMIT || root.has_error() {
        return None;
    }
    from_tree(src, root, Coordinates::Bytes, false)
}
/// Diagnostic projection of directly observed comment spans. C/JS-family
/// *lexical* mode also operates on arbitrary fragments: C does not interpret
/// single quotes as strings (historical scanner behavior). The graph uses the
/// actual C/C++ syntax tree instead. Other modes use recovered CST comment
/// nodes only; an invalid fragment can have incomplete comment coverage.
pub fn project<'s>(language: &str, src: &'s str, units: Coordinates) -> Option<Cow<'s, str>> {
    if src.len() > LIMIT {
        return None;
    }
    if matches!(language, "c" | "cpp" | "typescript" | "javascript") {
        let mut out = Projection::new(src, units);
        let mut valid = true;
        crate::cfnptr::lexical_c_comments(
            src.as_bytes(),
            matches!(language, "typescript" | "javascript"),
            |r| valid &= out.hide(r).is_some(),
        );
        return valid.then(|| out.finish());
    }
    if !matches!(
        language,
        "java" | "csharp" | "swift" | "python" | "php" | "ruby" | "go" | "rust" | "erlang"
    ) {
        return None;
    }
    let lang = if language == "php" && !src.contains("<?") {
        tree_sitter_php::LANGUAGE_PHP_ONLY.into()
    } else {
        crate::grammar_for(language)?
    };
    let mut p = Parser::new();
    p.set_language(&lang).ok()?;
    let t = p.parse(src, None)?;
    from_tree(src, t.root_node(), units, language == "python")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_coordinates_do_not_mix_utf8_bytes_and_utf16_units() {
        let src = "pré/*🧭\r\n中*/post // x\r\n";
        let bytes = project("c", src, Coordinates::Bytes).unwrap();
        let utf16 = project("c", src, Coordinates::Utf16).unwrap();
        assert_eq!(bytes.find("post"), src.find("post"));
        let prefix = |s: &str| s.split_once("post").unwrap().0.encode_utf16().count();
        assert_eq!(prefix(&utf16), prefix(src));
        assert_ne!(bytes.find("post"), utf16.find("post"));
        assert_eq!(bytes.matches('\n').count(), 2);
        // Original scanner masks CR inside comments, preserving LF (not CRLF).
        assert!(!bytes.contains('\r'));
        assert!(matches!(
            project("c", "no comments", Coordinates::Bytes),
            Some(Cow::Borrowed(_))
        ));
        assert!(project("unknown", "", Coordinates::Bytes).is_none());
        assert!(project("c", &"x".repeat(LIMIT + 1), Coordinates::Utf16).is_none());
    }

    #[test]
    fn structural_cpp_mask_retains_literal_and_char_even_after_apparent_comment_openers() {
        let src = r###"const char *r = R"tag(raw " /*keep*/ //keep)tag";
const char q = '"'; /* 🧭 remove */ int next;
"###;
        let mut parser = Parser::new();
        parser
            .set_language(&crate::grammar_for("cpp").unwrap())
            .unwrap();
        let t = parser.parse(src, None).unwrap();
        let mask = c_tree_projection(src, t.root_node()).unwrap();
        assert!(mask.contains("/*keep*/ //keep"));
        assert!(!mask.contains("remove"));
        assert_eq!(src.find("int next"), mask.find("int next"));
        let rejected = parser.parse("int f(;", None).unwrap();
        assert!(c_tree_projection("int f(;", rejected.root_node()).is_none());
    }

    #[test]
    fn swift_and_rust_string_literals_are_not_comment_nodes() {
        for (lang, src) in [
            ("swift", "let marker = #\"// keep 🧭 /*keep*/\"# /* outer /* hidden */ removed */\n"),
            ("rust", "const MARKER: &str = r#\"// keep 🧭 /*keep*/\"#; /* outer /* hidden */ removed */\n"),
        ] {
            let projected = project(lang, src, Coordinates::Bytes).unwrap();
            assert!(projected.contains("// keep 🧭 /*keep*/"), "{lang}: {projected}");
            assert!(!projected.contains("removed"), "{lang}: {projected}");
            assert_eq!(projected.len(), src.len());
        }
    }

    #[test]
    fn python_masks_only_standalone_leading_suite_docstrings_and_trivia() {
        let src = "# heading\n\"\"\"module doc\"\"\"\nx = \"\"\"value\"\"\"\nclass C:\n  # prefix\n  \"\"\"type doc\"\"\"\n  y = 1\n  \"\"\"later\"\"\"\n  def f(self):\n    \"\"\"method doc\"\"\"\n    if self:\n      \"\"\"not suite docs\"\"\"\n";
        let mask = project("python", src, Coordinates::Bytes).unwrap();
        for word in ["heading", "module doc", "prefix", "type doc", "method doc"] {
            assert!(!mask.contains(word), "{word}: {mask}");
        }
        for word in ["value", "later", "not suite docs"] {
            assert!(mask.contains(word), "{word}: {mask}");
        }
        assert_eq!(mask.len(), src.len());
    }
}
