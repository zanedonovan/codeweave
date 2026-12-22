use super::*;
#[test]
fn matches_pinned_preparser_on_real_syntax_inputs() {
    let gold: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../preparse-oracle.json")).unwrap();
    assert_eq!(gold.len(), 17);
    let mut fail = vec![];
    for c in gold {
        let get = |k: &str| c[k].as_str().unwrap();
        let actual = prepare(get("path"), get("source"), get("lang"));
        // The original regex masks macro-looking words *inside* comments
        // and string literals. Lexical preservation is a documented difference.
        if get("name") == "preserve-strings" {
            assert_ne!(
                get("source"),
                get("expected"),
                "original contrast case silently changed"
            );
            assert_eq!(actual, get("source"));
            continue;
        }
        if actual != get("expected") {
            fail.push(format!(
                "{}:\nactual:   {:?}\nexpected: {:?}",
                get("name"),
                actual,
                get("expected")
            ))
        }
    }
    assert!(fail.is_empty(), "{}", fail.join("\n"));
}
#[test]
fn skips_duplicate_zero_width_and_overlapping_edits_in_utf16_units() {
    let source = "A😀BC\r\n";
    let edits = vec![
        Edit {
            span: (0, 1),
            text: Some("Z".into()),
        },
        Edit {
            span: (1, 5),
            text: None,
        },
        Edit {
            span: (5, 6),
            text: None,
        },
        Edit {
            span: (1, 1),
            text: None,
        },
        Edit {
            span: (1, 5),
            text: Some("not chosen".into()),
        },
    ];
    assert_eq!(apply(source, edits), "Z   C\r\n");
}
