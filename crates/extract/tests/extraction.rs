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

#[test]
fn same_process_lua_and_luau_keep_separate_grammar_and_import_state() {
    // The pinned Vitest at extraction.test.ts:8190 invokes a source API eight
    // times inside one JS process. Exercise that property inside Rust too, not
    // just through an adapter that starts an executable for every source call.
    for i in 0..8 {
        let name = format!("module.{i}");
        let source = format!("local m = require(\"{name}\")\nreturn m\n");
        let raw = cg_extract::extract_raw(&format!("f{i}.lua"), &source, "lua").unwrap();
        assert!(raw
            .references
            .iter()
            .any(|r| r.reference_kind == "imports" && r.reference_name == name));
        let luau = extract(
            "typed.luau",
            "local x: any = require(script:WaitForChild('Child'))",
            "luau",
        )
        .unwrap();
        assert!(!luau
            .references
            .iter()
            .any(|r| r.reference_kind == "imports"));
        let lua = extract("again.lua", &source, "lua").unwrap();
        assert!(lua
            .references
            .iter()
            .any(|r| r.reference_kind == "imports" && r.reference_name == name));
    }
}

#[test]
fn canonical_script_imports_keep_source_coordinates_and_raw_is_unchanged() {
    let source = "print('🧭'); require('pkg.codec')\r\nrequire('piece'..'tail')\r\n";
    let raw = cg_extract::extract_raw("x.lua", source, "lua").unwrap();
    assert!(raw
        .references
        .iter()
        .any(|r| r.reference_kind == "imports" && r.reference_name == "piece"));
    let file = extract("x.lua", source, "lua").unwrap();
    let imports: Vec<_> = file
        .references
        .iter()
        .filter(|r| r.reference_kind == "imports")
        .collect();
    assert_eq!(imports.len(), 1);
    assert_eq!(
        (
            imports[0].reference_name.as_str(),
            imports[0].line,
            imports[0].column
        ),
        (
            "pkg.codec",
            1,
            "print('🧭'); ".encode_utf16().count() as u32
        )
    );
    let r = "loadNamespace('bad',quietly=TRUE)\nrequireNamespace('real',quietly=TRUE)\n";
    let symbols = |f: cg_core::GraphFile| {
        f.nodes
            .into_iter()
            .filter(|n| n.kind == "import")
            .map(|n| n.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        symbols(cg_extract::extract_raw("u.R", r, "r").unwrap()),
        ["bad", "real"]
    );
    assert_eq!(symbols(extract("u.R", r, "r").unwrap()), ["real"]);
}


#[test]
fn java_record_publication_owns_only_explicit_declarations_and_calls() {
    // javac --release 21, library-only fixture. Record components implicitly
    // have fields/accessors, but the graph must not fabricate those members.
    let source = r#"package model;
/** Source record. */
public record Payload(String name, int count) {
    public Payload {
        validate(name);
    }
    private static void validate(String value) {}
    public String label() { return format(name); }
    private String format(String value) { return value; }
    public static final int LIMIT = 9;
    public record Child(int value) {
        public int doubled() { return value * 2; }
    }
}
"#;
    let legacy = cg_extract::extract_raw("Payload.java", source, "java").unwrap();
    assert!(!legacy.nodes.iter().any(|n| n.name == "Payload" || n.name == "Child"));
    assert!(legacy.nodes.iter().any(|n| n.qualified_name == "model::label" && n.kind == "function"));
    let graph = extract("Payload.java", source, "java").unwrap();
    assert!(graph.diagnostics.is_empty());
    let at = |q: &str| graph.nodes.iter().find(|n| n.qualified_name == q).unwrap();
    let expected = [
        ("model::Payload", "class", 3, 0),
        ("model::Payload::Payload", "method", 4, 4),
        ("model::Payload::validate", "method", 7, 4),
        ("model::Payload::label", "method", 8, 4),
        ("model::Payload::format", "method", 9, 4),
        ("model::Payload::LIMIT", "constant", 10, 28),
        ("model::Payload::Child", "class", 11, 4),
        ("model::Payload::Child::doubled", "method", 12, 8),
    ];
    for (q, kind, line, col) in expected {
        let n = at(q);
        assert_eq!((n.kind.as_str(), n.start_line, n.start_column), (kind, line, col));
        let (parent, _) = q.rsplit_once("::").unwrap();
        assert!(graph.edges.iter().any(|e| e.kind == "contains" && e.source == at(parent).id && e.target == n.id));
    }
    assert_eq!(at("model::Payload").docstring.as_deref(), Some("Source record."));
    assert!(at("model::Payload::Payload").signature.is_none());
    assert!(!graph.nodes.iter().any(|n| matches!(n.name.as_str(), "name" | "count" | "value" | "equals" | "hashCode" | "toString") || n.qualified_name == "model::Payload::Child::Child"));
    assert!(!graph.nodes.iter().any(|n| n.kind == "function"));
    let calls: Vec<_> = graph.references.iter().filter(|r| r.reference_kind == "calls").map(|r| (r.from_node_id.as_str(), r.reference_name.as_str(), r.line, r.column)).collect();
    assert_eq!(calls, [(at("model::Payload::Payload").id.as_str(), "validate", 5, 8), (at("model::Payload::label").id.as_str(), "format", 8, 35)]);
}

#[test]
fn java_record_publication_local_and_canonical_constructor_scope() {
    let source = r#"package model;
class Outer {
    void run() {
        record Local(int value) {
            public Local(int value) { this.value = value; }
            public int value() { return value; }
            public int read() { return value(); }
        }
    }
    int ordinary() { return 1; }
}
"#;
    let graph = extract("Outer.java", source, "java").unwrap();
    assert!(graph.diagnostics.is_empty());
    let at = |q: &str| graph.nodes.iter().find(|n| n.qualified_name == q).unwrap();
    let local = at("model::Outer::run::Local");
    let ctor = at("model::Outer::run::Local::Local");
    let accessor = at("model::Outer::run::Local::value");
    let read = at("model::Outer::run::Local::read");
    assert_eq!((local.kind.as_str(), local.start_line, local.start_column), ("class", 4, 8));
    assert_eq!((ctor.kind.as_str(), ctor.signature.as_deref()), ("method", Some("(int value)")));
    assert_eq!(accessor.kind, "method");
    assert_eq!(graph.nodes.iter().filter(|n| n.name == "value").count(), 1);
    assert!(graph.references.iter().any(|r| r.from_node_id == read.id && r.reference_kind == "calls" && r.reference_name == "value" && r.line == 7 && r.column == 39));
    let ordinary = at("model::Outer::ordinary");
    assert_eq!((ordinary.kind.as_str(), ordinary.start_line), ("method", 10));
    let control = "package model;
class Ordinary { int value() { return 1; } }
";
    assert_eq!(extract("Ordinary.java", control, "java").unwrap(), cg_extract::extract_raw("Ordinary.java", control, "java").unwrap());
}


#[test]
fn java_record_publication_same_line_owners_and_contextual_identifier() {
    // Java record is a restricted identifier, not an unconditional keyword.
    let source = r#"package model;
class Left { record Item(int n) { int left() { return n; } } } class Right { record Item(int n) { int right() { return n; } } }
class Identifiers {
    int record() { int record = 1; return record; }
    int call() { return record(); }
}
"#;
    let raw = cg_extract::extract_raw("Scopes.java", source, "java").unwrap();
    let graph = extract("Scopes.java", source, "java").unwrap();
    assert!(graph.diagnostics.is_empty());
    let at = |q: &str| graph.nodes.iter().find(|n| n.qualified_name == q).unwrap();
    let (left, right) = (at("model::Left::Item"), at("model::Right::Item"));
    assert_eq!((left.kind.as_str(), right.kind.as_str()), ("class", "class"));
    assert_eq!((left.start_line, right.start_line), (2, 2));
    assert_ne!(left.start_column, right.start_column);
    assert_ne!(left.id, right.id);
    assert_eq!(left.metadata["upstreamId"], right.metadata["upstreamId"]);
    assert!(left.metadata["upstreamId"].is_string());
    for (owner, item, member) in [("model::Left", left, "model::Left::Item::left"), ("model::Right", right, "model::Right::Item::right")] {
        let parent = at(owner);
        assert!(graph.edges.iter().any(|e| e.kind == "contains" && e.source == parent.id && e.target == item.id));
        assert!(graph.edges.iter().any(|e| e.kind == "contains" && e.source == item.id && e.target == at(member).id));
        assert_eq!(graph.edges.iter().filter(|e| e.kind == "contains" && e.target == item.id).count(), 1);
    }
    assert!(!graph.nodes.iter().any(|n| n.name == "record" && n.kind == "class"));
    let method = at("model::Identifiers::record");
    assert_eq!(method.kind, "method");
    assert_eq!(method, raw.nodes.iter().find(|n| n.qualified_name == method.qualified_name).unwrap());
    assert!(graph.references.iter().any(|r| r.from_node_id == at("model::Identifiers::call").id && r.reference_kind == "calls" && r.reference_name == "record"));
}

#[test]
fn java_record_publication_in_anonymous_method_body() {
    let source = r#"package model;
class Anonymous {
    void run() {
        Runnable task = new Runnable() {
            public void run() {
                record Local(int n) {
                    public int read() { return n; }
                }
            }
        };
    }
}
"#;
    let graph = extract("Anonymous.java", source, "java").unwrap();
    assert!(graph.diagnostics.is_empty());
    let at = |q: &str| graph.nodes.iter().find(|n| n.qualified_name == q).unwrap();
    let parent = at("model::Anonymous::run::<Runnable$anon@4>::run");
    let local = at("model::Anonymous::run::<Runnable$anon@4>::run::Local");
    let method = at("model::Anonymous::run::<Runnable$anon@4>::run::Local::read");
    assert_eq!((local.kind.as_str(), local.start_line, local.start_column), ("class", 6, 16));
    assert_eq!((method.kind.as_str(), method.start_line, method.start_column), ("method", 7, 20));
    assert!(graph.edges.iter().any(|e| e.kind == "contains" && e.source == parent.id && e.target == local.id));
    assert!(graph.edges.iter().any(|e| e.kind == "contains" && e.source == local.id && e.target == method.id));
    assert!(!graph.nodes.iter().any(|n| n.name == "n"));
}
