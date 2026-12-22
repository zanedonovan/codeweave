// MIT, adapted from SpannerCG's COBOL pre-parser.
use regex::Regex;
use std::{borrow::Cow, sync::OnceLock};
pub(crate) fn prepare(s: &str) -> Cow<'_, str> {
    static MARKER: OnceLock<Regex> = OnceLock::new();
    static INCLUDE: OnceLock<Regex> = OnceLock::new();
    static DONE: OnceLock<Regex> = OnceLock::new();
    let free=s.lines().find_map(|l|MARKER.get_or_init(||Regex::new(r"(?i)^([ \t]*)(?:IDENTIFICATION\s+DIVISION|ID\s+DIVISION|PROGRAM-ID\b|\d{2}[ \t]+[A-Za-z])").unwrap()).captures(l).and_then(|c|c.get(1)).map(|m|m.len()<7)).unwrap_or(false);
    let inc=INCLUDE.get_or_init(||Regex::new(r"(?i)^([ \t]*(?:[0-9]{6})?[ \t]+EXEC\s+SQL\s+INCLUDE\s+[A-Za-z0-9$#@-]+\s+END-EXEC)([ \t]|$)").unwrap());
    let done = DONE.get_or_init(|| Regex::new(r"(?i)END-EXEC\s*\.").unwrap());
    if !free
        && !s
            .as_bytes()
            .windows(8)
            .any(|p| p.eq_ignore_ascii_case(b"END-EXEC"))
    {
        return Cow::Borrowed(s);
    }
    let mut out = String::new();
    for (i, l) in s.split('\n').enumerate() {
        if i > 0 {
            out.push('\n')
        }
        let prefix = if !free {
            ""
        } else if i == 0 {
            "CGWIDE "
        } else if l.is_empty() {
            ""
        } else {
            "       "
        };
        let line = if prefix.is_empty() {
            Cow::Borrowed(l)
        } else {
            Cow::Owned(format!("{prefix}{l}"))
        };
        if !done.is_match(&line) {
            if let Some(c) = inc.captures(&line) {
                out.push_str(&line[..c.get(1).unwrap().end()]);
                out.push('.');
                out.push_str(&line[c.get(0).unwrap().end()..]);
                continue;
            }
        }
        out.push_str(&line)
    }
    Cow::Owned(out)
}
