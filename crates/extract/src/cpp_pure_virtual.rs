//! Open narrowly recognized C++ pure-virtual declarations to make the original
//! function-definition visitor see an interface method. This never runs C++
//! or a preprocessor. Match only C++ tokens, not text in literals/directives.
use super::{ident, Edit, Token};

fn preceding_name(tokens: &[Token<'_>], open: usize) -> bool {
    open.checked_sub(1)
        .and_then(|i| tokens.get(i))
        .is_some_and(|t| {
            ident(t.s)
                || matches!(
                    t.s,
                    ">" | "=" | "+" | "-" | "*" | "/" | "%" | "!" | "~" | "^" | "|" | "&" | "<"
                )
        })
}

pub(super) fn edits(tokens: &[Token<'_>], close_to_open: &[Option<usize>], out: &mut Vec<Edit>) {
    for (eq, tok) in tokens.iter().enumerate() {
        if tok.s != "="
            || tok.directive
            || tokens.get(eq + 1).map(|t| t.s) != Some("0")
            || tokens.get(eq + 2).map(|t| t.s) != Some(";")
        {
            continue;
        }
        // Reference scan budgets, in bytes (conservative for non-ASCII text).
        let Some(close) = (0..eq)
            .rev()
            .take_while(|&j| tok.lo - tokens[j].hi <= 160)
            .find(|&j| tokens[j].s == ")")
        else {
            continue;
        };
        let gap = &tokens[close + 1..eq];
        let mut i = 0;
        while i < gap.len() {
            if matches!(
                gap[i].s,
                "const" | "volatile" | "noexcept" | "override" | "final" | "&"
            ) {
                i += 1;
                continue;
            }
            if gap[i].s == "[[" {
                let Some(end) = gap[i + 1..].iter().position(|t| t.s == "]]") else {
                    break;
                };
                i += end + 2;
                continue;
            }
            break;
        }
        if i != gap.len() {
            continue;
        }
        let Some(open) = close_to_open[close] else {
            continue;
        };
        if tokens[close].lo - tokens[open].lo > 2000 || !preceding_name(tokens, open) {
            continue;
        }
        let prefix = tokens[..open].iter().rev().take_while(|t| {
            tokens[open].lo - t.hi <= 400 && !matches!(t.s, ";" | "{" | "}") && !t.directive
        });
        if !prefix
            .chain(gap.iter())
            .any(|t| matches!(t.s, "virtual" | "override"))
        {
            continue;
        }
        for (t, replacement) in [(tok, "{"), (&tokens[eq + 1], "}"), (&tokens[eq + 2], " ")] {
            out.push(Edit {
                span: (t.lo, t.hi),
                text: Some(replacement.into()),
            });
        }
    }
}
