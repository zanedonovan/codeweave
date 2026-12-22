//! All statically recoverable direct source examples in the pinned original's
//! test suite for the original 20 kernel modes. Expected data comes from the
//! independent JS/WASM implementation, with the original file path unchanged.
use cg_core::GraphFile;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn facts(g: &GraphFile) -> [Vec<Value>; 3] {
    [
        g.nodes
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
        g.edges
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
        g.references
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
    ]
}

/// Count identical records, including repeated endpoints/references. Subtract
/// multisets rather than using set membership, which hides duplicate emissions.
fn difference(reference: &[Value], port: &[Value]) -> Vec<Value> {
    let mut counts = BTreeMap::<String, isize>::new();
    for r in reference {
        *counts.entry(r.to_string()).or_default() -= 1;
    }
    for r in port {
        *counts.entry(r.to_string()).or_default() += 1;
    }
    counts
        .into_iter()
        .filter(|(_, count)| *count != 0)
        .map(|(record, count)| json!([count, serde_json::from_str::<Value>(&record).unwrap()]))
        .collect()
}

#[test]
fn actual_reference_vitest_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vitest-corpus");
    let mut shards = std::fs::read_dir(&root)
        .unwrap()
        .map(|p| p.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect::<Vec<_>>();
    shards.sort();
    let mut ids = BTreeSet::new();
    let mut outcomes = BTreeMap::<String, Value>::new();
    let mut langs = BTreeSet::new();
    for file in shards {
        for line in std::fs::read_to_string(file).unwrap().lines() {
            let case: Value = serde_json::from_str(line).unwrap();
            let id = case["id"].as_str().unwrap();
            let lang = case["lang"].as_str().unwrap();
            assert!(ids.insert(id.to_owned()));
            assert_eq!(case["errors"], json!([]), "reference parse errors: {id}");
            langs.insert(lang.to_owned());
            match cg_extract::extract_raw(
                case["path"].as_str().unwrap(),
                case["source"].as_str().unwrap(),
                lang,
            ) {
                Err(e) => {
                    outcomes.insert(id.to_owned(), json!({"parse_error":e.to_string()}));
                }
                Ok(g) => {
                    let mut delta = BTreeMap::new();
                    for (key, got) in ["nodes", "edges", "refs"].into_iter().zip(facts(&g)) {
                        let d = difference(case[key].as_array().unwrap(), &got);
                        if !d.is_empty() {
                            delta.insert(key, d);
                        }
                    }
                    if !delta.is_empty() {
                        outcomes.insert(id.to_owned(), json!(delta));
                    }
                }
            }
        }
    }
    assert_eq!((ids.len(), langs.len()), (260, 19));
    // Known differences are not passes: we record the complete signed multiset
    // deltas, not blanket case exemptions. Any change (including a fix) is reviewed.
    let known: BTreeMap<String, Value> =
        serde_json::from_str(include_str!("vitest-known-differences.json")).unwrap();
    if outcomes != known {
        for (k, v) in &outcomes {
            if known.get(k) != Some(v) {
                println!("OBSERVED {}", json!([k, v]));
            }
        }
        panic!("source oracle: {} current discrepancies, {} recorded; regenerate only from reviewed evidence",outcomes.len(),known.len())
    }
    println!(
        "{} exact, {} documented discrepancies",
        ids.len() - outcomes.len(),
        outcomes.len()
    );
}

#[test]
fn actual_reference_c_function_pointer_sweep() {
    use cg_kernel::cfnptr::{scan_file, StructExtent};
    let cases: Value = serde_json::from_str(include_str!("vitest-cfnptr-sweep.json")).unwrap();
    let cases = cases["fixtures"].as_array().unwrap();
    assert_eq!(cases.len(), 31);
    for c in cases {
        let spans = c["structs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| StructExtent {
                id: n[0].as_str().unwrap().into(),
                start_line: n[1].as_u64().unwrap() as u32,
                end_line: n[2].as_u64().unwrap() as u32,
            })
            .collect::<Vec<_>>();
        let r = scan_file(c["source"].as_str().unwrap(), &spans);
        let got = json!({"fnPtrTypedefs":r.fn_ptr_typedefs,"fnTypeTypedefs":r.fn_type_typedefs,"structs":r.structs.iter().map(|n|json!({"id":n.id,"parsed":n.parsed,"fields":n.fields.iter().map(|f|json!([f.name,f.index,f.ptr,f.ty])).collect::<Vec<_>>() })).collect::<Vec<_>>(),
           "inlinePtr":r.inline_ptr,"inlineTypes":r.inline_types,"inlineTags":r.inline_tags,"initTokens":r.init_tokens,"arrayElems":r.array_elems,"aliasNames":r.alias_names,"dPairs":r.d_pairs,"dispatchFields":r.dispatch_fields,"arrayDispatchNames":r.array_dispatch_names,"includes":r.includes});
        assert_eq!(
            got, c["expected"],
            "{}:{} ({})",
            c["origin"], c["line"], c["file"]
        );
    }
}

#[test]
fn authored_source_guards_match_independent_wasm_without_importing_decoys() {
    // Separate from the 260 original literal corpus and the 16 whole bodies.
    let doc: Value = serde_json::from_str(include_str!(
        "../../../verification/native_dispatch_bodies/source-guards.json"
    ))
    .unwrap();
    let cases = doc["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for c in cases {
        let path = c["path"].as_str().unwrap();
        let g = cg_extract::extract_raw(
            path,
            c["source"].as_str().unwrap(),
            c["lang"].as_str().unwrap(),
        )
        .unwrap();
        assert!(g.diagnostics.is_empty(), "{path}");
        for (k, actual) in ["nodes", "edges", "refs"].into_iter().zip(facts(&g)) {
            let delta = difference(c[k].as_array().unwrap(), &actual);
            assert!(delta.is_empty(), "{path}: {k}: {delta:?}");
        }
        let imports = g
            .nodes
            .iter()
            .filter(|n| n.kind == "import")
            .map(|n| n.name.as_str())
            .collect::<Vec<_>>();
        let names = g
            .references
            .iter()
            .map(|r| r.reference_name.as_str())
            .collect::<Vec<_>>();
        match path {
            "bindings.ts" => {
                assert!(imports.contains(&"side"));
                assert!(!imports.contains(&"fake"));
                assert!(!names.contains(&"bogus"));
            }
            "Boundary.java" => {
                assert!(imports.contains(&"util.Outer.Inner"));
                assert!(!names.contains(&"nope.Invalid"));
                assert!(!names.contains(&"Hidden.observe"));
            }
            "Box.hpp" => {
                assert!(g
                    .nodes
                    .iter()
                    .any(|n| n.name == "get" && n.qualified_name.ends_with("Box::get")));
                assert!(!names.iter().any(|n| n.contains("Ghost")));
            }
            _ => panic!("unrecognized authored control"),
        }
    }
}
