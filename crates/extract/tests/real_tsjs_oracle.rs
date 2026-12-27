//! Independent WASM oracle for the real TypeScript sources named by the pinned
//! original's kernel parity test. Source is parsed as data, never executed.
use cg_core::GraphFile;
use flate2::read::MultiGzDecoder;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fmt::Write as _, io::Read, path::Path};

const DIR: &str = "tests/real-tsjs-oracle";
const MANIFEST: &str = include_str!("real-tsjs-oracle/manifest.json");
const MANIFEST_SHA: &str = "4dc0a3504bf250e5adeb7dc271b785dfed4f17767d4e817a3a126779a397b52f";
const PATHS: [&str; 6] = [
    "src/extraction/kernel/loader.ts",
    "src/extraction/kernel/decode.ts",
    "src/extraction/kernel/index.ts",
    "src/extraction/parse-pool.ts",
    "src/extraction/function-ref.ts",
    "src/mcp/tools.ts",
];

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn manifest() -> Value {
    assert_eq!(sha256(MANIFEST.as_bytes()), MANIFEST_SHA);
    let manifest: Value = serde_json::from_str(MANIFEST).expect("valid oracle manifest");
    assert_eq!(
        manifest["upstream"],
        "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
    );
    assert_eq!(
        sha256(include_bytes!("real-tsjs-oracle/LICENSE")),
        manifest["source_pins"]["LICENSE"].as_str().unwrap()
    );
    assert_eq!(
        sha256(include_bytes!(
            "real-tsjs-oracle/origin/__tests__/kernel-tsjs-parity.test.ts"
        )),
        manifest["source_pins"]["__tests__/kernel-tsjs-parity.test.ts"]
            .as_str()
            .unwrap()
    );
    let paths = manifest["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| case["path"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(paths, PATHS);
    manifest
}

// Same row fields as vitest_source_oracle.rs and the independent recorder.
// Publication-time duplicate normalization is deliberately not used.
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

// Match the recorder's compact JSON, recursively sorting object keys by UTF-8
// bytes regardless of serde_json feature unification. Array order is data.
// The independent reference admits only safe integer JSON numbers; serialize
// mathematically integral safe numbers as JavaScript JSON.stringify does.
fn canonical_json(value: &Value, out: &mut String) -> Result<(), String> {
    match value {
        Value::Array(values) => {
            out.push('[');
            for (i, element) in values.iter().enumerate() {
                if i != 0 {
                    out.push(',');
                }
                canonical_json(element, out)?;
            }
            out.push(']');
        }
        Value::Object(object) => {
            out.push('{');
            let mut keys = object.keys().collect::<Vec<_>>();
            keys.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            for (i, key) in keys.into_iter().enumerate() {
                if i != 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).expect("JSON key"));
                out.push(':');
                canonical_json(&object[key], out)?;
            }
            out.push('}');
        }
        Value::Number(number) => {
            const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
            let safe = number
                .as_f64()
                .filter(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER)
                .ok_or_else(|| format!("unsafe/nonintegral number {number}"))?;
            write!(out, "{}", safe as i64).expect("writing a String cannot fail");
        }
        _ => out.push_str(&value.to_string()),
    }
    Ok(())
}

// Sorting rows is an order-only normalization. Duplicates remain in the
// digest and count; the terminal LF is part of every record's framing.
fn multiset(rows: &[Value]) -> Result<Value, String> {
    let mut serialized = rows
        .iter()
        .map(|row| {
            let mut record = String::new();
            canonical_json(row, &mut record)?;
            Ok(record)
        })
        .collect::<Result<Vec<String>, String>>()?;
    serialized.sort_unstable_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let mut sha = Sha256::new();
    let count = serialized.len();
    for record in serialized {
        sha.update(record.as_bytes());
        sha.update(b"\n");
    }
    Ok(json!({"count": count, "sha256": format!("{:x}", sha.finalize())}))
}

fn exact_source(case: &Value, path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(DIR);
    let mut source = Vec::new();
    let expected_len = case["bytes"].as_u64().unwrap();
    assert!(expected_len <= 1024 * 1024, "unbounded fixture: {path}");
    let gzip = std::fs::File::open(root.join("sources").join(format!("{path}.gz")))
        .expect("committed real-source fixture");
    MultiGzDecoder::new(gzip)
        .take(expected_len + 1)
        .read_to_end(&mut source)
        .expect("valid gzip source fixture");
    assert_eq!(source.len() as u64, expected_len, "source bytes: {path}");
    assert_eq!(
        sha256(&source),
        case["source_sha256"].as_str().unwrap(),
        "source pin: {path}"
    );
    String::from_utf8(source).expect("valid UTF-8 source fixture")
}

fn compare(path: &str) {
    let manifest = manifest();
    let case = manifest["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["path"] == path)
        .expect("exact named original case");
    let source = exact_source(case, path);
    let graph = cg_extract::extract_raw(path, &source, "typescript")
        .unwrap_or_else(|error| panic!("{path}: raw extraction failed: {error}"));
    let mut discrepancies = Vec::new();
    if !graph.diagnostics.is_empty() {
        discrepancies.push(format!("diagnostics: {:?}", graph.diagnostics));
    }
    // Report all three groups on each file; one changed group never hides
    // another. No existing known-difference list or case exemptions apply.
    for (name, records) in ["nodes", "edges", "refs"].into_iter().zip(facts(&graph)) {
        match multiset(&records) {
            Ok(observed) => {
                println!(
                    "{path} {name}: observed {observed}; expected {}",
                    case[name]
                );
                if observed != case[name] {
                    discrepancies.push(format!(
                        "{name}: expected {}, observed {observed}",
                        case[name]
                    ));
                }
            }
            Err(error) => discrepancies.push(format!("{name}: {error}")),
        }
    }
    assert!(
        discrepancies.is_empty(),
        "{path}: {}",
        discrepancies.join("; ")
    );
}

#[test]
fn actual_real_tsjs_kernel_loader() {
    compare(PATHS[0]);
}

#[test]
fn actual_real_tsjs_kernel_decode() {
    compare(PATHS[1]);
}

#[test]
fn actual_real_tsjs_kernel_index() {
    compare(PATHS[2]);
}

#[test]
fn actual_real_tsjs_parse_pool() {
    compare(PATHS[3]);
}

#[test]
fn actual_real_tsjs_function_ref() {
    compare(PATHS[4]);
}

#[test]
fn actual_real_tsjs_mcp_tools() {
    compare(PATHS[5]);
}

#[test]
fn oracle_digest_preserves_duplicates_and_utf8_key_order() {
    let row = json!({"\u{10000}": [2, 1], "\u{e000}": {"z": false, "a": 1}});
    let mut canonical = String::new();
    canonical_json(&row, &mut canonical).unwrap();
    assert_eq!(
        canonical,
        "{\"\u{e000}\":{\"a\":1,\"z\":false},\"\u{10000}\":[2,1]}"
    );
    let once = multiset(std::slice::from_ref(&row)).unwrap();
    let twice = multiset(&[row.clone(), row]).unwrap();
    assert_eq!(once["count"], 1);
    assert_eq!(twice["count"], 2);
    assert_ne!(once["sha256"], twice["sha256"]);
    assert_eq!(
        twice["sha256"],
        sha256(format!("{canonical}\n{canonical}\n").as_bytes())
    );
}
