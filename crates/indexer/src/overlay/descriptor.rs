//! SCIP descriptor grammar. A display name only locates a declaration at its
//! compiler range; joins always use the complete, unchanged symbol.
use std::borrow::Cow;
fn simple(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_+-$".contains(&b)
}
fn name<'s>(s: &mut &'s str) -> Option<Cow<'s, str>> {
    if let Some(t) = s.strip_prefix('`') {
        let mut i = 0;
        while let Some(k) = t[i..].find('`') {
            i += k;
            if t.as_bytes().get(i + 1) == Some(&b'`') {
                i += 2;
                continue;
            }
            let raw = &t[..i];
            if raw.is_empty() {
                return None;
            }
            *s = &t[i + 1..];
            return Some(if raw.contains("``") {
                Cow::Owned(raw.replace("``", "`"))
            } else {
                Cow::Borrowed(raw)
            });
        }
        None
    } else {
        let n = s.bytes().take_while(|b| simple(*b)).count();
        if n == 0 {
            return None;
        }
        let (v, rest) = s.split_at(n);
        *s = rest;
        Some(Cow::Borrowed(v))
    }
}
fn path(mut s: &str) -> Option<&str> {
    if s.starts_with("local ") || s.len() > 32768 {
        return None;
    }
    for _ in 0..4 {
        let mut i = 0;
        loop {
            let k = i + s[i..].find(' ')?;
            if s.as_bytes().get(k + 1) == Some(&b' ') {
                i = k + 2;
                continue;
            }
            if k == 0 {
                return None;
            }
            s = &s[k + 1..];
            break;
        }
    }
    Some(s)
}
pub(super) fn parsed(mut s: &str) -> Option<(Cow<'_, str>, &'static str)> {
    if s.len() > 32768 || s.starts_with("local ") {
        return None;
    }
    while !s.is_empty() {
        if s.starts_with(['[', '(']) {
            let closer = if s.starts_with('[') { ']' } else { ')' };
            s = &s[1..];
            name(&mut s)?;
            s = s.strip_prefix(closer)?;
            continue;
        }
        let id = name(&mut s)?;
        let b = *s.as_bytes().first()?;
        if !b.is_ascii() {
            return None;
        }
        s = &s[1..];
        let terminal = match b {
            b'.' => Some("term"),
            b'#' => Some("type"),
            b'/' | b':' | b'!' => None,
            b'(' => {
                let n = s.bytes().take_while(|c| simple(*c)).count();
                s = s[n..].strip_prefix(").")?;
                Some("method")
            }
            _ => return None,
        };
        if s.is_empty() {
            return terminal.map(|shape| (id, shape));
        }
    }
    None
}
pub(super) fn full(s: &str) -> Option<(Cow<'_, str>, &'static str)> {
    parsed(path(s)?)
}
pub(super) fn bare(s: &str) -> Option<Cow<'_, str>> {
    full(s).map(|p| p.0)
}
#[test]
fn terminal_descriptor_boundaries() {
    for (tail, expected) in [
        ("impl#[Store]put().", Some("put")),
        ("impl#[`S]``T`]read().", Some("read")),
        ("X#`name``with]quote`(+1).", Some("name`with]quote")),
        ("X#[Missingput().", None),
        ("X#[S]]put().", None),
        ("X#[T]", None),
        ("X#(value)", None),
        ("X#put(bad]).", None),
        ("X#`unterminated().", None),
    ] {
        assert_eq!(
            bare(&format!("scip-test a b c {tail}")).as_deref(),
            expected
        )
    }
}
