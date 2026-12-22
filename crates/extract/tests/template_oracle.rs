use cg_extract::{detect_language, extract};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
fn sorted(rows: Vec<Value>) -> Vec<String> {
    let mut r: Vec<_> = rows.iter().map(Value::to_string).collect();
    r.sort();
    r
}
#[test]
fn compare_pinned_upstream_on_each_template_feature() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/template-fixtures");
    let oracle: Value =
        serde_json::from_str(include_str!("../../../verification/template/upstream.json")).unwrap();
    let mut failures = vec![];
    for (name, o) in oracle.as_object().unwrap() {
        let src = std::fs::read_to_string(root.join(name)).unwrap();
        let lang = detect_language(name, &src).unwrap();
        assert_eq!(o["language"], lang);
        let f = extract(name, &src, lang).unwrap();
        let ids: BTreeMap<_, _> = f
            .nodes
            .iter()
            .map(|n| {
                (
                    n.id.as_str(),
                    if n.kind == "file" {
                        "file"
                    } else {
                        n.name.as_str()
                    },
                )
            })
            .collect();
        assert_eq!(ids.len(), f.nodes.len(), "duplicate node ID {name}");
        let mut nodes = vec![];
        for n in &f.nodes {
            if n.kind != "file" {
                nodes.push(json!([
                    n.kind,
                    n.name,
                    n.qualified_name,
                    n.start_line,
                    n.end_line
                ]))
            }
            let lines = src.split('\n').collect::<Vec<_>>();
            assert!(
                n.start_line > 0 && n.end_line >= n.start_line && n.end_line <= lines.len() as u32,
                "{name}: {n:?}"
            );
            for (l, c) in [(n.start_line, n.start_column), (n.end_line, n.end_column)] {
                assert!(
                    c as usize <= lines[l as usize - 1].encode_utf16().count(),
                    "{name}:{l}:{c}"
                );
            }
        }
        let refs = f
            .references
            .iter()
            .map(|r| {
                json!([
                    ids[&r.from_node_id.as_str()],
                    r.reference_name,
                    r.reference_kind,
                    r.line
                ])
            })
            .collect::<Vec<_>>();
        let contain = f
            .edges
            .iter()
            .filter(|e| e.kind == "contains")
            .map(|e| (ids[&e.source.as_str()], ids[&e.target.as_str()]))
            .collect::<BTreeSet<_>>();
        for (key, actual) in [("nodes", nodes), ("references", refs)] {
            let exp = sorted(o[key].as_array().unwrap().clone());
            let got = sorted(actual);
            if got != exp {
                failures.push(format!("{name} {key}: wanted {exp:?}, got {got:?}"))
            }
        }
        // A composite source can repeat the same upstream component->file link.
        // Compare semantic containment as a SET (raw multiplicity does not add a relation).
        let expected_contain: BTreeSet<_> = o["contains"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
            .collect();
        if contain != expected_contain {
            failures.push(format!(
                "{name}: contains expected={expected_contain:?} got={contain:?}"
            ))
        }
        assert!(
            !serde_json::to_string(&f).unwrap().contains("private-value"),
            "unexpected source value exposure {name}"
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
