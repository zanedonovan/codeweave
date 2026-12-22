//! Raw literal bodies can contain ordinary quotes and macro-looking lines.
//! Keep them a single token so not even syntactically valid C++ text inside
//! them can trigger a declaration rewrite.
pub(super) fn end(src: &str, prefix: &str, quote_at: usize) -> Option<usize> {
    if !matches!(prefix, "R" | "u8R" | "uR" | "UR" | "LR") {
        return None;
    }
    let rest = src.get(quote_at..)?.strip_prefix('"')?;
    // ISO C++ d-char-sequence: at most 16 basic characters, no space,
    // partial delimiter, backslash, closing paren or control character.
    let mut length = 0;
    for b in rest.bytes() {
        if b == b'(' {
            break;
        }
        if length == 16 || !(0x21..=0x7e).contains(&b) || matches!(b, b')' | b'\\') {
            return None;
        }
        length += 1;
    }
    if rest.as_bytes().get(length) != Some(&b'(') {
        return None;
    }
    let delimiter = &rest[..length];
    let closing = format!("){delimiter}\"");
    let start = quote_at + 2 + length;
    Some(
        src[start..]
            .find(&closing)
            .map_or(src.len(), |i| start + i + closing.len()),
    )
}
