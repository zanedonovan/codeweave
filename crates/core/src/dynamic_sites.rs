//! Query-time syntax observations, never persisted edges or evidence of runtime execution.
use cg_kernel::ts::{Node, Parser};
use serde::Serialize;
mod explore;
pub(crate) use explore::{reports, reports_verified};
const MAX_INPUT: usize = 60_000;
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hint {
    pub form: &'static str,
    pub line: u32,
    pub column: u32,
    pub snippet: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub key_is_type: bool,
    pub more_sites: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_basis: Option<&'static str>,
}
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn text<'a>(n: Node, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|v| v == b'_' || v == b'$' || v.is_ascii_alphanumeric())
}
fn literal<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let t = text(n, s);
    if matches!(n.kind(), "simple_symbol") {
        return t.strip_prefix(':').filter(|v| ident(v));
    }
    if !matches!(n.kind(), "string" | "string_literal") || t.len() < 2 {
        return None;
    }
    let first = *t.as_bytes().first()?;
    if !matches!(first, b'\'' | b'"') || t.as_bytes().last() != Some(&first) {
        return None;
    }
    let v = &t[1..t.len() - 1];
    (v.len() <= 96
        && !v.is_empty()
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.:".contains(&b)))
    .then_some(v)
}
fn callable(k: &str) -> bool {
    matches!(
        k,
        "function_definition"
            | "method_definition"
            | "method_declaration"
            | "function_declaration"
            | "method"
            | "constructor_declaration"
            | "function_item"
            | "local_function_statement"
            | "arrow_function"
            | "lambda"
    )
}
fn declarations(k: &str) -> bool {
    matches!(
        k,
        "class_definition" | "class_declaration" | "class" | "interface_declaration"
    )
}
fn callable_nodes(root: Node<'_>) -> Vec<Node<'_>> {
    let mut stack = vec![root];
    let mut out = vec![];
    while let Some(n) = stack.pop() {
        if callable(n.kind()) {
            out.push(n);
            continue;
        }
        stack.extend(kids(n));
    }
    out
}
fn direct(n: Node<'_>) -> Vec<Node<'_>> {
    let mut q = vec![n];
    let mut out = vec![];
    while let Some(x) = q.pop() {
        if x != n && (callable(x.kind()) || declarations(x.kind())) {
            continue;
        }
        out.push(x);
        q.extend(kids(x));
    }
    out.sort_by_key(|x| (x.start_byte(), x.end_byte()));
    out
}
type Match<'s> = (&'static str, Option<&'s str>, bool);
fn vals(n: Node<'_>) -> Option<Vec<Node<'_>>> {
    Some(kids(field(n, "arguments")?).collect())
}
fn getattr<'s>(n: Node, s: &'s str) -> Option<Option<&'s str>> {
    if n.kind() != "call" || text(field(n, "function")?, s) != "getattr" {
        return None;
    }
    let args = vals(n)?;
    let [_, key] = args.as_slice() else {
        return None;
    };
    Some(literal(*key, s).or_else(|| {
        if key.kind() != "binary_operator" || text(field(*key, "operator")?, s) != "+" {
            return None;
        }
        literal(field(*key, "left")?, s)
    }))
}
fn site<'s>(lang: &str, n: Node, s: &'s str) -> Option<Match<'s>> {
    match (lang, n.kind()) {
        ("typescript" | "javascript" | "tsx" | "jsx", "call_expression") => {
            let fun = field(n, "function")?;
            if fun.kind() == "subscript_expression" {
                Some(("computed-call", literal(field(fun, "index")?, s), false))
            } else if fun.kind() == "member_expression"
                && matches!(
                    text(field(fun, "property")?, s),
                    "emit" | "dispatch" | "fire" | "publish" | "trigger"
                )
            {
                let args = vals(n)?;
                let first = args.first()?;
                matches!(first.kind(), "identifier" | "member_expression").then_some((
                    "var-key-dispatch",
                    None,
                    false,
                ))
            } else {
                None
            }
        }
        ("python", "call") => getattr(field(n, "function")?, s).map(|k| ("getattr-call", k, false)),
        ("python", "assignment") => {
            let rhs = field(n, "right")?;
            let k = getattr(rhs, s)?;
            let target = field(n, "left")?;
            if target.kind() != "identifier" {
                return None;
            }
            let id = text(target, s);
            // The very next statement must directly call the same identifier. No
            // skipped assignments, tuple/walrus rebinding or nested expression
            // walks. Every assignment inspects at most one non-trivia sibling.
            let stmt = n.parent()?;
            if stmt.kind() != "expression_statement" {
                return None;
            }
            let mut next = stmt.next_named_sibling()?;
            for _ in 0..8 {
                if !next.is_extra() {
                    break;
                }
                next = next.next_named_sibling()?;
            }
            if !matches!(next.kind(), "return_statement" | "expression_statement") {
                return None;
            }
            let invoke = kids(next).next()?;
            let fun = field(invoke, "function")?;
            (invoke.kind() == "call" && fun.kind() == "identifier" && text(fun, s) == id)
                .then_some(("getattr-assign", k, false))
        }
        ("ruby", "call") => {
            field(n, "receiver")?;
            let method = text(field(n, "method")?, s);
            if !matches!(method, "public_send" | "send") {
                return None;
            }
            Some(("ruby-send", literal(*vals(n)?.first()?, s), false))
        }
        ("csharp", "invocation_expression") => {
            let f = field(n, "function")?;
            if f.kind() != "member_access_expression"
                || !matches!(
                    text(field(f, "name")?, s),
                    "Send" | "Publish" | "SendAsync" | "PublishAsync"
                )
            {
                return None;
            }
            let a = *vals(n)?.first()?;
            let obj = kids(a).next()?;
            if obj.kind() != "object_creation_expression" {
                return None;
            }
            let ty = text(field(obj, "type")?, s);
            ident(ty).then_some(("typed-bus", Some(ty), true))
        }
        ("java", "method_invocation") => {
            let method = text(field(n, "name")?, s);
            if !matches!(method, "getMethod" | "getDeclaredMethod") {
                return None;
            }
            let parent = n.parent()?;
            if parent.kind() != "method_invocation"
                || field(parent, "object") != Some(n)
                || text(field(parent, "name")?, s) != "invoke"
            {
                return None;
            }
            Some(("reflection", literal(*vals(n)?.first()?, s), false))
        }
        _ => None,
    }
}
/// Inspect one complete callable (including method fragments); refuse malformed or oversized bodies.
pub fn scan(lang: &str, body: &str, start: u32) -> Vec<Hint> {
    scan_owned(lang, body, start, None)
}
fn scan_owned(lang: &str, body: &str, start: u32, expected: Option<&str>) -> Vec<Hint> {
    if start == 0
        || body.len() > MAX_INPUT
        || !matches!(
            lang,
            "typescript" | "tsx" | "javascript" | "jsx" | "python" | "ruby" | "csharp" | "java"
        )
    {
        return vec![];
    }
    let Some(grammar) = cg_kernel::grammar_for(lang) else {
        return vec![];
    };
    let mut parser = Parser::new();
    if parser.set_language(&grammar).is_err() {
        return vec![];
    }
    let wrap = format!("class C {{\n{body}\n}}");
    for (s, offset) in [(body, 0), (wrap.as_str(), 10)] {
        if offset != 0
            && !matches!(
                lang,
                "typescript" | "tsx" | "javascript" | "jsx" | "java" | "csharp"
            )
        {
            continue;
        }
        let Some(t) = parser.parse(s, None) else {
            continue;
        };
        if t.root_node().has_error() {
            continue;
        }
        let ns = callable_nodes(t.root_node());
        let [owner] = ns.as_slice() else { continue };
        if expected.is_some_and(|k| field(*owner, "name").is_none_or(|name| text(name, s) != k)) {
            continue;
        }
        let nodes = direct(*owner);
        if nodes.len() > 10000 {
            return vec![];
        }
        let mut out: Vec<Hint> = Vec::new();
        for n in nodes.iter().copied() {
            let Some((form, key, ty)) = site(lang, n, s) else {
                continue;
            };
            let a = n.start_byte();
            let z = n.end_byte();
            if a < offset || z > offset + body.len() {
                continue;
            }
            let pos = n.start_position();
            let Some(row) = start
                .checked_add(pos.row as u32)
                .and_then(|v| v.checked_sub(u32::from(offset != 0)))
            else {
                continue;
            };
            let key_basis = key.map(|_| {
                let getter = match form {
                    "getattr-assign" => field(n, "right"),
                    "getattr-call" => field(n, "function"),
                    _ => None,
                };
                if ty {
                    "type spelling"
                } else if getter
                    .and_then(vals)
                    .is_some_and(|a| a.get(1).is_some_and(|n| n.kind() == "binary_operator"))
                {
                    "literal prefix"
                } else {
                    "literal spelling"
                }
            });
            if let Some(h) = out
                .iter_mut()
                .find(|h| h.form == form && h.key.as_deref() == key && h.key_basis == key_basis)
            {
                h.more_sites += 1;
                continue;
            }
            if out.len() >= 3 {
                continue;
            }
            let snippet = s[a..z]
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .chars()
                .take(128)
                .collect();
            out.push(Hint {
                form,
                line: row,
                column: s[a - pos.column..a].encode_utf16().count() as u32,
                snippet,
                key: key.map(str::to_owned),
                key_is_type: ty,
                key_basis,
                more_sites: 0,
            });
        }
        return out;
    }
    vec![]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lexical_bindings_and_subtrees_are_not_runtime_dispatch() {
        let body = |s: &str| format!("def run(obj, v):\n    h = getattr(obj, 'go_' + v)\n    {s}");
        let got = scan("python", &body("return h()"), 8);
        assert_eq!(
            (got.len(), got[0].line, got[0].key_basis),
            (1, 9, Some("literal prefix"))
        );
        for change in [
            "h, b = v, 2",
            "h += v",
            "(h := v)",
            "del h",
            "return h",
            "if v: h()",
        ] {
            assert!(
                scan("python", &body(&format!("{change}\n    h()")), 8).is_empty(),
                "{change}"
            );
        }
        let direct = scan(
            "typescript",
            "function go(i) { function hidden() { t['bad'](); } t[i](); }",
            1,
        );
        assert_eq!(direct.len(), 1);
        assert!(direct[0].key.is_none());
        assert!(scan("typescript", "function a(){t[k]()} function b(){}", 1).is_empty());
        assert!(scan("javascript", "function go(){ t[k]( }", 1).is_empty());
        assert!(scan("java", "x".repeat(MAX_INPUT + 1).as_str(), 1).is_empty());
    }
    #[test]
    fn labels_dedupe_per_key_and_caps_without_raw_target_claims() {
        let b = "function go(i) { t['a'](); t['a'](); t['b'](); t[i](); t['d'](); }";
        let xs = scan("typescript", b, 3);
        assert_eq!(xs.len(), 3);
        assert_eq!(xs[0].more_sites, 1);
        assert_eq!(xs[0].key_basis, Some("literal spelling"));
        assert!(xs[2].key.is_none());
        assert!(scan("typescript", b, 0).is_empty());
        assert!(scan("go", b, 3).is_empty());
    }
}
