//! Publication policy for a small subset of source-visible loader spellings.
//! The compatibility walker remains available via the raw entry point.
use std::collections::BTreeSet;
use tree_sitter::Node;

const R_LOADERS: [&str; 5] = [
    "library",
    "require",
    "requireNamespace",
    "loadNamespace",
    "source",
];
fn text<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}

#[derive(Default)]
pub(super) struct Scope {
    blocked: BTreeSet<String>,
    dynamic: bool,
}
impl Scope {
    /// Conservative file-wide veto: an occurrence not used as a known direct
    /// call may bind/alias that spelling. No evaluation or search of the runtime.
    pub fn from_tree(root: Node<'_>, src: &str, lua: bool) -> Self {
        let mut p = Self::default();
        let mut work = vec![root];
        while let Some(n) = work.pop() {
            if n.kind() == "identifier" {
                let s = text(n, src);
                let key = s
                    .strip_prefix('`')
                    .and_then(|v| v.strip_suffix('`'))
                    .unwrap_or(s);
                let escaped = key.contains('\\');
                let hazard = if lua {
                    matches!(
                        key,
                        "_G" | "_ENV"
                            | "rawset"
                            | "setfenv"
                            | "load"
                            | "loadfile"
                            | "dofile"
                            | "debug"
                    )
                } else {
                    matches!(
                        key,
                        "assign"
                            | "delayedAssign"
                            | "eval"
                            | "evalq"
                            | "attach"
                            | "makeActiveBinding"
                            | "globalenv"
                            | "parent.env"
                            | "environment"
                    ) || escaped
                };
                if hazard {
                    p.dynamic = true
                }
                if (lua && key == "require") || (!lua && R_LOADERS.contains(&key)) {
                    let bare = n.parent().is_some_and(|x| {
                        (lua && x.kind() == "function_call"
                            && x.child_by_field_name("name") == Some(n))
                            || (!lua
                                && ((x.kind() == "call"
                                    && x.child_by_field_name("function") == Some(n))
                                    || x.kind() == "namespace_operator"))
                    });
                    if !bare {
                        p.blocked.insert(key.to_owned());
                    }
                }
            }
            work.extend(children(n));
        }
        p
    }
    pub fn lua<'s>(&self, call: Node<'_>, src: &'s str) -> Option<&'s str> {
        if self.dynamic || self.blocked.contains("require") {
            return None;
        }
        let name = call.child_by_field_name("name")?;
        if name.kind() != "identifier" || text(name, src) != "require" {
            return None;
        }
        let mut args = children(call.child_by_field_name("arguments")?);
        let s = literal(args.next()?, src, true)?;
        (args.next().is_none() && (valid_module(s) || (s.contains('/') && safe_source(s))))
            .then_some(s)
    }
    pub fn r<'s>(&self, call: Node<'_>, src: &'s str) -> Option<&'s str> {
        let f = call.child_by_field_name("function")?;
        let name = match f.kind() {
            "identifier" => {
                let n = text(f, src);
                if self.dynamic || self.blocked.contains(n) {
                    return None;
                }
                n
            }
            "namespace_operator" => {
                let lhs = f.child_by_field_name("lhs")?;
                let rhs = f.child_by_field_name("rhs")?;
                if text(lhs, src) != "base"
                    || rhs.kind() != "identifier"
                    || !f.children(&mut f.walk()).any(|x| x.kind() == "::")
                {
                    return None;
                }
                text(rhs, src)
            }
            _ => return None,
        };
        if !R_LOADERS.contains(&name) {
            return None;
        }
        let package = matches!(name, "library" | "require");
        let primary = if name == "source" { "file" } else { "package" };
        let args = call.child_by_field_name("arguments")?;
        let mut value = None;
        let mut evaluated = None;
        let mut quiet_seen = false;
        let mut want_arg = true;
        for a in children(args) {
            if a.kind() == "comma" {
                if want_arg {
                    return None;
                }
                want_arg = true;
                continue;
            }
            if !want_arg || a.kind() != "argument" {
                return None;
            }
            want_arg = false;
            let key = a.child_by_field_name("name").map(|x| text(x, src));
            let val = a.child_by_field_name("value")?;
            match key {
                None if value.is_none() && evaluated.is_none() && !quiet_seen => value = Some(val),
                Some(k) if k == primary && value.is_none() => value = Some(val),
                Some("character.only") if package && evaluated.is_none() => {
                    evaluated = Some(match val.kind() {
                        "true" => true,
                        "false" => false,
                        _ => return None,
                    })
                }
                Some("quietly")
                    if matches!(name, "library" | "require" | "requireNamespace")
                        && !quiet_seen
                        && matches!(val.kind(), "true" | "false") =>
                {
                    quiet_seen = true
                }
                _ => return None,
            }
        }
        if want_arg {
            return None;
        }
        let v = value?;
        if v.kind() == "identifier" && package && evaluated != Some(true) {
            let p = text(v, src);
            return valid_pkg(p).then_some(p);
        }
        let s = literal(v, src, false)?;
        if name == "source" {
            if !safe_source(s) {
                return None;
            }
        } else if !valid_pkg(s) {
            return None;
        }
        Some(s)
    }
}
/// Restrict this subset to a plain, non-interpolated/unescaped token. Neither
/// Lua interpolated strings nor regex stripping is a constant evaluator.
fn literal<'s>(v: Node<'_>, src: &'s str, lua: bool) -> Option<&'s str> {
    if v.kind() != "string" {
        return None;
    }
    let mut parts = children(v);
    let p = parts.next()?;
    if parts.next().is_some() || p.kind() != "string_content" {
        return None;
    }
    let raw = text(v, src);
    let s = text(p, src);
    let allowed = (raw.strip_prefix('"').and_then(|x| x.strip_suffix('"')) == Some(s))
        || (raw.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) == Some(s))
        || (lua && raw.strip_prefix("[[").and_then(|x| x.strip_suffix("]]")) == Some(s));
    (allowed && !s.contains('\\') && s.len() <= 512).then_some(s)
}
fn valid_module(s: &str) -> bool {
    !s.is_empty()
        && s.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
}
fn valid_pkg(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && !s.ends_with('.')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.')
}
fn safe_source(s: &str) -> bool {
    let s = s.strip_prefix("./").unwrap_or(s);
    !s.is_empty()
        && s.split('/').all(|c| {
            !c.is_empty()
                && !matches!(c, "." | "..")
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    fn observations(source: &str, lua: bool) -> Vec<String> {
        let lang = if lua {
            tree_sitter_luau::LANGUAGE
        } else {
            tree_sitter_r::LANGUAGE
        };
        let mut parser = Parser::new();
        parser.set_language(&lang.into()).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let root = tree.root_node();
        assert!(!root.has_error(), "{}", root.to_sexp());
        let scope = Scope::from_tree(root, source, lua);
        let mut result = Vec::new();
        let mut work = vec![root];
        while let Some(node) = work.pop() {
            if lua && node.kind() == "function_call" {
                result.extend(scope.lua(node, source).map(str::to_owned));
            } else if !lua && node.kind() == "call" {
                result.extend(scope.r(node, source).map(str::to_owned));
            }
            work.extend(children(node));
        }
        result.sort();
        result
    }
    #[test]
    fn lua_literal_and_source_binding_are_independent_requirements() {
        let cases = [
            ("require('codec')", vec!["codec"]),
            ("require(\"foo\" .. \".bar\")", vec![]),
            ("require(script:WaitForChild('Codec'))", vec![]),
            ("require(\"pkg..codec\")", vec![]),
            ("require('./lib/codec')", vec!["./lib/codec"]),
            ("local require = other; require('decoy')", vec![]),
            ("require('x'); rawset(_G, 'x', true)", vec![]),
            ("mod.require('decoy')", vec![]),
            ("require('a','b')", vec![]),
        ];
        for (src, want) in cases {
            assert_eq!(observations(src, true), want, "{src}")
        }
    }
    #[test]
    fn r_loader_arguments_and_explicit_namespaces_are_not_interchangeable() {
        let cases = [
            ("library(stats)", vec!["stats"]),
            (
                "require(package=stats,character.only=FALSE,quietly=TRUE)",
                vec!["stats"],
            ),
            ("library(package=stats,character.only=TRUE)", vec![]),
            ("library(\"stats\",character.only=TRUE)", vec!["stats"]),
            ("library(help=stats)", vec![]),
            ("loadNamespace('pkg', quietly=TRUE)", vec![]),
            ("requireNamespace('pkg', quietly=TRUE)", vec!["pkg"]),
            ("loadNamespace('pkg')", vec!["pkg"]),
            ("requireNamespace(pkg)", vec![]),
            ("source(input)", vec![]),
            ("source(file='./scratch.R')", vec!["./scratch.R"]),
            ("source('../outside.R')", vec![]),
            ("foreign::require('fake')", vec![]),
            ("base:::library('internal')", vec![]),
            (
                "library <- other; library(fake); base::library(real)",
                vec!["real"],
            ),
            ("library(pkg, character.only=flag)", vec![]),
            ("library(x, package=y)", vec![]),
            ("source('f.R',quietly=TRUE)", vec![]),
            ("eval(expr); library(x); base::library(y)", vec!["y"]),
        ];
        for (src, want) in cases {
            assert_eq!(observations(src, false), want, "{src}")
        }
    }
}
