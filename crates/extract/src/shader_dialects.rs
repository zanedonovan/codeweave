//! Bounded lexical projections for source dialects, never a GPU compiler.
use super::{ident, mask, tokenize, Edit, Token};
use cg_core::GraphFile;

fn token<'a>(ts: &[Token<'a>], n: usize) -> Option<&'a str> {
    ts.get(n).map(|t| t.s)
}
fn protected(t: Token<'_>) -> bool {
    t.directive || t.s.starts_with("//") || t.s.starts_with("/*")
}
fn attribute_atom(s: &str) -> bool {
    ident(s)
        || s.bytes().all(|c| c.is_ascii_digit())
        || (s.len() >= 2 && s.starts_with('"') && s.ends_with('"') && !s.contains(['\n', '\r']))
}
/// Attribute grammar: ident [ ( flat argument tokens ) ] separated by commas.
/// Do not absorb expressions, unbalanced groups or nearby subsequent attributes.
pub(super) fn attribute(ts: &[Token<'_>], i: usize) -> Option<usize> {
    let end = ts.len().min(i + 64);
    let slice = &ts[..end];
    let mut n = i + 1;
    loop {
        if !ident(token(slice, n)?) || protected(slice[n]) {
            return None;
        }
        n += 1;
        if token(slice, n) == Some("(") {
            n += 1;
            loop {
                let t = *slice.get(n)?;
                if protected(t) || !attribute_atom(t.s) {
                    return None;
                }
                n += 1;
                match token(slice, n)? {
                    ")" => {
                        n += 1;
                        break;
                    }
                    "," => n += 1,
                    _ => return None,
                }
            }
        }
        let t = *slice.get(n)?;
        if protected(t) {
            return None;
        }
        match t.s {
            "]]" => return Some(n),
            "," => n += 1,
            _ => return None,
        }
    }
}

/// A bare identifier or a simple named template-id. Do not treat a stray
/// greater-than operator as a callable name. More complex template-ids abstain.
fn callee(ts: &[Token<'_>], pos: usize) -> bool {
    let Some(end) = pos.checked_sub(1) else {
        return false;
    };
    if ident(ts[end].s) {
        return !matches!(
            ts[end].s,
            "if" | "switch" | "return" | "for" | "while" | "sizeof" | "case"
        );
    }
    if ts[end].s != ">" {
        return false;
    }
    let mut at = end;
    let mut need_arg = true;
    while end - at < 24 {
        let Some(prior) = at.checked_sub(1) else {
            break;
        };
        at = prior;
        let t = ts[at];
        if protected(t) {
            return false;
        }
        if need_arg {
            if !(ident(t.s) || !t.s.is_empty() && t.s.bytes().all(|c| c.is_ascii_digit())) {
                return false;
            }
        } else if t.s == "<" {
            return at > 0 && ident(ts[at - 1].s) && ts[at - 1].hi == t.lo;
        } else if t.s != "," {
            return false;
        }
        need_arg = !need_arg;
    }
    false
}
pub(super) struct CudaLaunchParser(Option<cg_kernel::ts::Parser>);
impl CudaLaunchParser {
    pub(super) fn new() -> Self {
        Self(None)
    }
    // Parse the actual configuration as a C++ argument list. Balanced
    // punctuation alone would mask invalid expressions (e.g. "1+,2").
    fn arguments(&mut self, body: &str) -> bool {
        if self.0.is_none() {
            let Some(lang) = cg_kernel::grammar_for("cpp") else {
                return false;
            };
            let mut parser = cg_kernel::ts::Parser::new();
            if parser.set_language(&lang).is_err() {
                return false;
            }
            self.0 = Some(parser);
        }
        let text = format!("void f() {{ __cfg({body}); }}");
        self.0
            .as_mut()
            .and_then(|p| p.parse(text.as_bytes(), None))
            .is_some_and(|t| !t.root_node().has_error())
    }
}
/// Require a named/template callee, 2–4 nonempty top-level configuration
/// arguments and following call. Unsupported angle-bracket nesting abstains.
pub(super) fn launch(
    source: &str,
    ts: &[Token<'_>],
    i: usize,
    validator: &mut CudaLaunchParser,
) -> Option<usize> {
    if !callee(ts, i) {
        return None;
    }
    let mut brackets = Vec::new();
    let mut commas = 0;
    let mut operand = false;
    for (j, &t) in ts.iter().enumerate().skip(i + 1) {
        if t.hi - ts[i].lo > 400 || protected(t) {
            return None;
        }
        match t.s {
            ";" | "<<<" => return None,
            ">>>" => {
                return (brackets.is_empty()
                    && operand
                    && (1..=3).contains(&commas)
                    && token(ts, j + 1) == Some("(")
                    && validator.arguments(&source[ts[i].hi..t.lo]))
                .then_some(j)
            }
            "(" | "[" | "{" => {
                brackets.push(t.s);
                operand = true;
            }
            ")" | "]" | "}" => {
                if !matches!(
                    (brackets.pop(), t.s),
                    (Some("("), ")") | (Some("["), "]") | (Some("{"), "}")
                ) {
                    return None;
                }
            }
            "," if brackets.is_empty() => {
                if !operand || commas == 3 {
                    return None;
                };
                commas += 1;
                operand = false;
            }
            _ => operand = true,
        }
    }
    None
}

pub(crate) struct Entry<'a> {
    name: &'a str,
    stage: &'a str,
    declared_result: &'a str,
    line: u32,
    start: u32,
    result_col: u32,
}
/// Find simple, top-level MSL entry definitions on parser input after the
/// independent attribute pass. Only admissible when the full projection parses.
pub(crate) fn metal_entries(source: &str) -> Option<(String, Vec<Entry<'_>>)> {
    let ts = tokenize(source);
    if ts.iter().enumerate().any(|(i, t)| {
        t.directive && t.s == "#" && !matches!(token(&ts, i + 1), Some("include" | "pragma"))
    }) {
        return None;
    }
    let mut entries = Vec::new();
    let mut edits = Vec::<Edit>::new();
    let mut braces = 0usize;
    for (i, t) in ts.iter().enumerate() {
        if protected(*t) {
            continue;
        }
        match t.s {
            "{" => {
                braces += 1;
                continue;
            }
            "}" => {
                braces = braces.saturating_sub(1);
                continue;
            }
            _ => {}
        }
        if braces != 0 || !matches!(t.s, "vertex" | "fragment" | "kernel") || !t.first {
            continue;
        }
        let Some([result, name, open]) = ts.get(i + 1..i + 4) else {
            continue;
        };
        if t.line != result.line
            || result.line != name.line
            || !ident(result.s)
            || !ident(name.s)
            || open.s != "("
        {
            continue;
        }
        let mut depth = 1usize;
        let mut after = None;
        let mut addr = Vec::new();
        for j in i + 4..ts.len().min(i + 260) {
            let t = ts[j];
            if protected(t) || matches!(t.s, ";" | "{" | "}") {
                break;
            }
            match t.s {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        after = Some(j + 1);
                        break;
                    }
                }
                "constant" | "device" | "threadgroup" | "thread"
                    if depth == 1
                        && matches!(ts[j - 1].s, "(" | ",")
                        && token(&ts, j + 1).is_some_and(ident)
                        && matches!(token(&ts, j + 2), Some("&" | "*"))
                        && token(&ts, j + 3).is_some_and(ident)
                        && matches!(token(&ts, j + 4), Some("," | ")")) =>
                {
                    addr.push((t.lo, t.hi))
                }
                _ => {}
            }
        }
        if after.and_then(|j| token(&ts, j)) != Some("{") {
            continue;
        }
        let line_start = source[..t.lo].rfind('\n').map_or(0, |p| p + 1);
        let col = |pos| source[line_start..pos].encode_utf16().count() as u32;
        entries.push(Entry {
            name: name.s,
            stage: t.s,
            declared_result: result.s,
            line: t.line as u32 + 1,
            start: col(t.lo),
            result_col: col(result.lo),
        });
        for span in addr {
            mask(&mut edits, span)
        }
        mask(&mut edits, (t.lo, t.hi));
    }
    if entries.is_empty() {
        return None;
    }
    Some((super::apply(source, edits).into_owned(), entries))
}
pub(crate) fn qualify(f: &mut GraphFile, entries: &[Entry<'_>]) {
    // Match only the exact post-projection anchor and node name, not a global lookup.
    let mut by_anchor = std::collections::BTreeMap::new();
    for e in entries {
        by_anchor
            .entry((e.line, e.result_col, e.name))
            .and_modify(|v| *v = None)
            .or_insert(Some(e));
    }
    let mut unique = std::collections::BTreeMap::new();
    for (i, n) in f
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == "function")
    {
        if let Some(Some(e)) = by_anchor.get(&(n.start_line, n.start_column, n.name.as_str())) {
            unique
                .entry((e.line, e.start))
                .and_modify(|v| *v = None)
                .or_insert(Some((i, *e)));
        }
    }
    for (i, e) in unique.into_values().flatten() {
        let n = &mut f.nodes[i];
        n.start_column = e.start;
        n.metadata["metalStage"] = e.stage.into();
        n.metadata["returnType"] = e.declared_result.into();
    }
}
