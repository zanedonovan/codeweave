//! Non-executing markup tokenizer. Quoted '>' and comment/CDATA contents are not tags.
use std::ops::Range;
#[derive(Clone, Debug)]
pub(super) struct Tag<'s> {
    pub name: &'s str,
    pub attrs: &'s str,
    pub span: Range<usize>,
    pub closing: bool,
    pub empty: bool,
}
impl<'s> Tag<'s> {
    /// Iterate actual attribute boundaries: a token inside another attribute's
    /// quoted value is not a new attribute. Keys and values borrow original UTF-8.
    pub fn attributes(&self) -> impl Iterator<Item = (&'s str, &'s str)> {
        let text = self
            .attrs
            .trim_end()
            .strip_suffix('/')
            .unwrap_or(self.attrs);
        let s = text.as_bytes();
        let mut i = 0;
        std::iter::from_fn(move || loop {
            while i < s.len() && (s[i].is_ascii_whitespace() || s[i] == b'/') {
                i += 1
            }
            if i >= s.len() {
                return None;
            }
            let start = i;
            while i < s.len() && !s[i].is_ascii_whitespace() && !b"/='\"".contains(&s[i]) {
                i += 1
            }
            if i == start {
                i += 1;
                continue;
            }
            let key = &text[start..i];
            while i < s.len() && s[i].is_ascii_whitespace() {
                i += 1
            }
            if s.get(i) != Some(&b'=') {
                return Some((key, ""));
            }
            i += 1;
            while i < s.len() && s[i].is_ascii_whitespace() {
                i += 1
            }
            let quote = s.get(i).copied().filter(|b| matches!(b, b'\'' | b'"'));
            i += usize::from(quote.is_some());
            let start = i;
            while i < s.len() && quote.map_or(!s[i].is_ascii_whitespace(), |q| s[i] != q) {
                i += 1
            }
            let value = &text[start..i];
            i += usize::from(quote.is_some() && i < s.len());
            return Some((key, value));
        })
    }
    pub fn attr(&self, wanted: &str) -> Option<&'s str> {
        self.attributes()
            .find(|(k, _)| k.eq_ignore_ascii_case(wanted))
            .map(|(_, v)| v)
    }
}
#[derive(Default)]
pub(super) struct Markup<'s> {
    pub tags: Vec<Tag<'s>>,
    pub opaque: Vec<Range<usize>>,
}
pub(super) fn scan(src: &str, skip: usize) -> Markup<'_> {
    let bytes = src.as_bytes();
    let mut out = Markup::default();
    let mut i = skip;
    while let Some(delta) = src[i..].find('<') {
        i += delta;
        let start = i;
        let special = [("<!---", "--->"), ("<!--", "-->"), ("<![CDATA[", "]]>")]
            .into_iter()
            .find(|(open, _)| src[i..].starts_with(open));
        if let Some((open, end)) = special {
            i = src[i + open.len()..]
                .find(end)
                .map_or(src.len(), |j| i + open.len() + j + end.len());
            out.opaque.push(start..i);
            continue;
        }
        i += 1;
        let closing = bytes.get(i) == Some(&b'/');
        i += usize::from(closing);
        let name_at = i;
        if !bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
            continue;
        }
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || b"-:._$".contains(&bytes[i]))
        {
            i += 1
        }
        let name = &src[name_at..i];
        let attrs_at = i;
        let mut quote = 0;
        while i < bytes.len() {
            let c = bytes[i];
            if quote != 0 {
                if c == quote {
                    quote = 0
                }
            } else if matches!(c, b'\'' | b'"') {
                quote = c
            } else if c == b'{' {
                // Template attributes can embed JS strings and comparisons; an
                // escaped quote or '>' inside them cannot close the outer tag.
                let Some(end) = close_brace(bytes, i) else {
                    return out;
                };
                i = end;
            } else if c == b'>' || c == b'<' {
                break;
            }
            i += 1
        }
        if bytes.get(i) != Some(&b'>') {
            continue;
        }
        let attrs = &src[attrs_at..i];
        i += 1;
        let empty = attrs.trim_end().ends_with('/');
        out.tags.push(Tag {
            name,
            attrs,
            span: start..i,
            closing,
            empty,
        });
        if !closing
            && !empty
            && (name.eq_ignore_ascii_case("script") || name.eq_ignore_ascii_case("style"))
        {
            // HTML raw-text end tags are case-insensitive, and must terminate the tag name.
            let mark = i;
            let tail = src.as_bytes();
            let needle = name.as_bytes();
            let mut found = false;
            while let Some(pos) = src[i..].find("</") {
                i += pos;
                if tail
                    .get(i + 2..i + 2 + needle.len())
                    .is_some_and(|s| s.eq_ignore_ascii_case(needle))
                    && tail
                        .get(i + 2 + needle.len())
                        .is_some_and(|c| c.is_ascii_whitespace() || *c == b'>')
                {
                    found = true;
                    break;
                }
                i += 2;
            }
            if !found {
                i = src.len();
            }
            out.opaque.push(mark..i);
        }
    }
    out
}

// Skip strings and comments before interpreting brace balance or apparent callees.
pub(super) fn quoted_or_comment(b: &[u8], i: usize) -> Option<usize> {
    let q = b[i];
    if matches!(q, b'\'' | b'"' | b'`') {
        let mut j = i + 1;
        while j < b.len() {
            if b[j] == b'\\' {
                j = (j + 2).min(b.len());
                continue;
            }
            j += 1;
            if b[j - 1] == q {
                break;
            }
        }
        return Some(j);
    }
    if b[i..].starts_with(b"/*") {
        return Some(
            b[i + 2..]
                .windows(2)
                .position(|p| p == b"*/")
                .map_or(b.len(), |j| i + 4 + j),
        );
    }
    if b[i..].starts_with(b"//") {
        return Some(
            b[i..]
                .iter()
                .position(|&x| x == b'\n')
                .map_or(b.len(), |j| i + j),
        );
    }
    None
}
pub(super) fn close_brace(b: &[u8], open: usize) -> Option<usize> {
    let mut n = 1;
    let mut j = open + 1;
    while j < b.len() {
        if let Some(next) = quoted_or_comment(b, j) {
            j = next;
            continue;
        }
        match b[j] {
            b'{' => n += 1,
            b'}' => {
                n -= 1;
                if n == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
        j += 1;
    }
    None
}
