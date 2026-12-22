use cg_extract::{detect_language, extract};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn sorted(values: Vec<Value>) -> Vec<String> {
    let mut out: Vec<_> = values.into_iter().map(|v| v.to_string()).collect();
    out.sort();
    out
}

#[test]
fn compare_pinned_upstream_wasm_facts() {
    compare_oracle("upstream-oracle", "fixtures", 41, 20);
}

#[test]
fn compare_pinned_iac_wasm_facts() {
    compare_oracle("iac-oracle", "iac-fixtures", 10, 2);
}

#[test]
fn compare_pinned_specialized_source_modes() {
    compare_oracle("standalone-oracle", "standalone-fixtures", 56, 7);
}

#[test]
fn compare_pinned_visitor_boundary_cases() {
    compare_oracle("visitor-edge-oracle", "visitor-edge-fixtures", 8, 7);
}

fn compare_oracle(oracle: &str, fixtures: &str, expected_files: usize, expected_langs: usize) {
    // Committed oracle was produced by real upstream JS/WASM extractFromSource.
    // Normalize only runtime timestamp, missing metadata/default provenance and
    // implicit reference path/language (known from the parent file).
    let expected = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(oracle);
    let mut files = std::fs::read_dir(expected)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    files.sort_by_key(|e| e.file_name());
    let corpus: Vec<Value> = files
        .into_iter()
        .map(|e| serde_json::from_slice(&std::fs::read(e.path()).unwrap()).unwrap())
        .collect();
    assert_eq!(corpus.len(), expected_files);
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(fixtures);
    let mut mismatches = Vec::new();
    let mut langs = BTreeSet::new();
    for case in corpus {
        let name = case["name"].as_str().unwrap();
        let data = std::fs::read_to_string(dir.join(name)).unwrap();
        let path = format!("fixtures/{name}");
        let lang = detect_language(&path, &data).unwrap();
        langs.insert(lang);
        assert_eq!(case["lang"], lang);
        let got = match cg_extract::extract_raw(&path, &data, lang) {
            Ok(v) => v,
            Err(e) => {
                mismatches.push(format!("{name}: {e}"));
                continue;
            }
        };
        let nodes = sorted(
            got.nodes
                .iter()
                .map(|n| {
                    json!([
                        n.id,
                        n.kind,
                        n.name,
                        n.qualified_name,
                        n.file_path,
                        n.language,
                        n.start_line,
                        n.end_line,
                        n.start_column,
                        n.end_column,
                        n.signature,
                        n.docstring,
                        n.metadata
                    ])
                })
                .collect(),
        );
        let edges = sorted(
            got.edges
                .iter()
                .map(|e| {
                    json!([
                        e.source,
                        e.target,
                        e.kind,
                        e.line,
                        e.column,
                        e.provenance,
                        e.metadata
                    ])
                })
                .collect(),
        );
        let refs = sorted(
            got.references
                .iter()
                .map(|r| {
                    json!([
                        r.from_node_id,
                        r.reference_name,
                        r.reference_kind,
                        r.line,
                        r.column,
                        r.candidates
                    ])
                })
                .collect(),
        );
        for (k, v) in [("nodes", nodes), ("edges", edges), ("refs", refs)] {
            let exp = sorted(case[k].as_array().unwrap().clone());
            if exp != v {
                mismatches.push(format!(
                    "{name} {k} {} expected, {} actual; first missing: {:?}; first extra: {:?}",
                    exp.len(),
                    v.len(),
                    exp.iter().find(|x| !v.contains(x)),
                    v.iter().find(|x| !exp.contains(x))
                ));
            }
        }
        if oracle == "recovery-oracle" {
            assert_eq!(got.diagnostics.len(), 1, "{name}");
            let diagnostic: Value = serde_json::from_str(&got.diagnostics[0]).unwrap();
            assert_eq!(diagnostic["code"], "parse_recovery", "{name}");
            assert_eq!(diagnostic["partial"], true, "{name}");
        } else {
            assert!(got.diagnostics.is_empty(), "{name}");
        }
    }
    assert_eq!(
        langs.len(),
        expected_langs,
        "at least one real input for each native language"
    );
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}
#[test]
fn bad_syntax_is_a_diagnostic_not_a_fabricated_graph() {
    assert!(extract("broken.rs", "fn broken( { }}", "rust")
        .unwrap_err()
        .to_string()
        .contains("parse tree"));
    let empty = extract("empty.py", "", "python").unwrap();
    assert!(empty.references.is_empty());
    assert!(empty.nodes.iter().all(|n| n.kind == "file"));
}
#[test]
fn unsupported_languages_and_nested_file_are_bounded() {
    assert!(detect_language("image.png", "").is_none());
    assert_eq!(detect_language("a.h", "@interface X"), Some("objc"));
    assert_eq!(detect_language("a.H", "class C { };"), Some("cpp"));
    assert!(extract("a", "", "unlisted").is_err());
    let nested = format!(
        "def f():\n    return {}0{}\n",
        "(".repeat(110),
        ")".repeat(110)
    );
    assert!(extract("deep.py", &nested, "python")
        .unwrap_err()
        .to_string()
        .contains("budget"));
}

#[test]
fn same_span_aliases_coalesce_distinct_declarations_survive() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for name in ["TortureDoubleWalk.dart", "torture.R"] {
        let path = format!("fixtures/{name}");
        let data = std::fs::read_to_string(dir.join(name)).unwrap();
        let graph = extract(&path, &data, detect_language(name, &data).unwrap()).unwrap();
        let ids: BTreeSet<_> = graph.nodes.iter().map(|n| &n.id).collect();
        assert_eq!(ids.len(), graph.nodes.len());
        assert!(graph
            .edges
            .iter()
            .all(|e| ids.contains(&e.source) && ids.contains(&e.target)));
        assert!(graph
            .references
            .iter()
            .all(|r| ids.contains(&r.from_node_id)));
        if name.ends_with("dart") {
            let local: Vec<_> = graph.nodes.iter().filter(|n| n.name == "localFn").collect();
            assert_eq!(local.len(), 1);
            assert_eq!(local[0].qualified_name, "hostFn::localFn");
        } else {
            let dup: Vec<_> = graph.nodes.iter().filter(|n| n.name == "dupline").collect();
            assert_eq!(dup.len(), 2);
            assert_ne!(dup[0].id, dup[1].id);
            for n in dup {
                assert!(graph.edges.iter().any(|e| e.target == n.id));
            }
        }
    }
}

#[test]
fn iac_parser_node_fields_states_and_abi_match_pinned_wasm() {
    let tables: Value = serde_json::from_str(include_str!("iac-tables.json")).unwrap();
    verify_tables(&tables);
}

#[test]
fn specialized_native_grammar_tables_match_original_wasm() {
    let tables: Value = serde_json::from_str(include_str!("standalone-tables.json")).unwrap();
    verify_tables(&tables);
}
fn verify_tables(tables: &Value) {
    for key in tables.as_object().unwrap().keys() {
        let lang = key.as_str();
        let g = cg_kernel::grammar_for(lang).unwrap();
        let info = json!({"abi":g.abi_version(),"states":g.parse_state_count(),
        "kinds":(0..g.node_kind_count()).map(|i|g.node_kind_for_id(i as u16)).collect::<Vec<_>>(),
        "fields":(1..=g.field_count()).map(|i|g.field_name_for_id(i as u16)).collect::<Vec<_>>()});
        assert_eq!(tables[lang], info, "{lang} grammar revision mismatch");
    }
}

#[test]
fn partial_typescript_import_type_array_matches_pinned_wasm_and_is_explicit() {
    compare_oracle("recovery-oracle", "recovery-fixtures", 2, 1);
    let g = extract(
        "s.ts",
        include_str!("recovery-fixtures/type-import.ts"),
        "typescript",
    )
    .unwrap();
    assert_eq!(g.diagnostics.len(), 1);
    let d: serde_json::Value = serde_json::from_str(&g.diagnostics[0]).unwrap();
    assert_eq!(d["code"], "parse_recovery");
    assert_eq!(d["partial"], true);
    assert_eq!(d["line"], 4);
    assert!(!g.diagnostics[0].contains("metadata"));
    for src in [
        "const a=x[];",
        "const a=x as Foo[]; const bad=;",
        "const v: = 3;",
    ] {
        assert!(extract("invalid.ts", src, "typescript").is_err(), "{src}");
    }
}
