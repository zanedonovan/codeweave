//! Honest one-based pagination for file reads; per-symbol snippets retain their own bounds.
use serde_json::{json, Value};

pub(crate) fn render(text: &str, offset: usize, limit: usize, bytes: usize) -> Value {
    let start = offset.max(1);
    // split('\n') includes the final empty line, as does the pinned Read-like file API.
    let total = text.as_bytes().iter().filter(|&&b| b == b'\n').count() + 1;
    let past = start > total;
    let mut out = String::new();
    let mut end = None;
    let mut clipped = false;
    if !past {
        for (i, line) in text.split('\n').enumerate().skip(start - 1).take(limit) {
            let label = format!("{}\t", i + 1);
            let remaining = bytes - out.len();
            if remaining <= label.len() {
                clipped = true;
                break;
            }
            let mut cut = line.len().min(remaining - label.len() - 1);
            while !line.is_char_boundary(cut) {
                cut -= 1
            }
            out.push_str(&label);
            out.push_str(&line[..cut]);
            out.push('\n');
            end = Some(i + 1);
            if cut != line.len() {
                clipped = true;
                break;
            }
        }
    }
    json!({"available":true,"text":out,"startLine":start,"endLine":end,"totalLines":total,
        "pastEnd":past,"complete":start==1 && end==Some(total) && !clipped,
        "byteTruncated":clipped})
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_partial_utf8_or_silent_complete_on_tiny_budgets() {
        for n in 0..=7 {
            let v = super::render("雪a", 1, 1, n);
            let text = v["text"].as_str().unwrap();
            assert!(text.len() <= n);
            assert_eq!(v["complete"], n == 7);
            assert_eq!(v["byteTruncated"], n < 7);
            if n <= 2 {
                assert!(v["endLine"].is_null())
            }
            if n == 6 {
                assert_eq!(text, "1\t雪\n")
            }
        }
    }
}
