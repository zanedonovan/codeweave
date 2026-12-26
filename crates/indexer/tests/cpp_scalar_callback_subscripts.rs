//! Same-translation-unit callback arrays use source-backed scalar selector proof.
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{IndexOptions, index};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

const C: &str = include_str!("fixtures/cpp_scalar_callback_subscripts/table.c");
const CPP: &str = include_str!("fixtures/cpp_scalar_callback_subscripts/table.cpp");

type Relation = (String, String, u32, u32, String);
fn relations(snapshot: &Snapshot, path: &str) -> Vec<Relation> {
    let ids = snapshot
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n))
        .collect::<BTreeMap<_, _>>();
    let mut rows = Vec::new();
    for file in &snapshot.files {
        for e in &file.edges {
            if e.metadata["synthesizedBy"] != "fn-pointer-dispatch" {
                continue;
            }
            let source = ids[e.source.as_str()];
            let target = ids[e.target.as_str()];
            assert_eq!(file.path, path);
            assert_eq!(source.file_path, path);
            assert_eq!(target.file_path, path);
            assert_eq!(source.kind, "function");
            assert_eq!(target.kind, "function");
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            let (line, col) = (e.line.unwrap(), e.column.unwrap());
            let via = e.metadata["via"].as_str().unwrap();
            assert_eq!(
                e.metadata,
                json!({"synthesizedBy":"fn-pointer-dispatch","via":via,"registeredAt":format!("{path}:{line}"),"dispatchAt":format!("{path}:{line}")})
            );
            rows.push((
                source.name.clone(),
                target.name.clone(),
                line,
                col,
                via.to_owned(),
            ));
        }
    }
    rows.sort_unstable();
    rows
}
fn expected(offset: u32, call_right: bool, call_present: bool, comment: bool) -> Vec<Relation> {
    let mut result = vec![
        (
            "by_literal".into(),
            "left".into(),
            11 + offset,
            40,
            "direct[]".into(),
        ),
        (
            "by_index".into(),
            "left".into(),
            12 + offset,
            36,
            "direct[]".into(),
        ),
        (
            "by_index".into(),
            "right".into(),
            12 + offset,
            36,
            "direct[]".into(),
        ),
    ];
    if call_present {
        result.push((
            "by_call".into(),
            "left".into(),
            13 + offset,
            37,
            "call_index[]".into(),
        ));
        if call_right {
            result.push((
                "by_call".into(),
                "right".into(),
                13 + offset,
                37,
                "call_index[]".into(),
            ));
        }
    }
    if comment {
        result.push((
            "by_comment".into(),
            "right".into(),
            19 + offset,
            31,
            "direct[]".into(),
        ));
    }
    result.sort_unstable();
    result
}
fn raw_for(store: &Store, path: &str) -> GraphFile {
    store
        .raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .find(|f| f.path == path)
        .unwrap()
}
fn run(
    store: &mut Store,
    root: &Path,
    path: &str,
    lang: &str,
    source: &str,
) -> (Snapshot, GraphFile, bool, u64) {
    std::fs::write(root.join(path), source).unwrap();
    let report = index(
        store,
        root,
        "r",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    let snapshot = store.snapshot("r").unwrap().unwrap();
    let raw = raw_for(store, path);
    let public = cg_extract::extract(path, source, lang).unwrap();
    assert!(public.diagnostics.is_empty());
    assert_eq!(raw.references, public.references);
    assert_eq!(raw.nodes, public.nodes);
    assert_eq!(raw.edges, public.edges);
    assert!(
        !raw.nodes
            .iter()
            .any(|n| n.name.starts_with("Fake") || n.name.starts_with("fake"))
    );
    assert!(
        !raw.references
            .iter()
            .any(|r| r.reference_name.contains("fake"))
    );
    assert_eq!(
        snapshot
            .files
            .iter()
            .find(|f| f.path == path)
            .unwrap()
            .source
            .as_deref(),
        Some(source)
    );
    (snapshot, raw, report.published, report.extracted as u64)
}
fn raw_calls(g: &GraphFile) -> Vec<(String, String, u32, u32)> {
    let ids = g
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.name.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut result = g
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls")
        .map(|r| {
            (
                ids[r.from_node_id.as_str()].to_owned(),
                r.reference_name.clone(),
                r.line,
                r.column,
            )
        })
        .collect::<Vec<_>>();
    result.sort_unstable();
    result
}
fn original_calls(offset: u32) -> Vec<(String, String, u32, u32)> {
    let mut result = [
        ("by_literal", "direct[0]", 11, 40),
        ("by_index", "direct[i]", 12, 36),
        ("by_call", "call_index[choose(n)]", 13, 37),
        ("by_call", "choose", 13, 48),
        ("by_octal", "direct[01]", 14, 29),
        ("by_hex", "direct[0x1]", 15, 27),
        ("by_binary", "direct[0+1]", 16, 30),
    ]
    .into_iter()
    .map(|(a, b, l, c)| (a.to_owned(), b.to_owned(), l + offset, c))
    .collect::<Vec<_>>();
    result.sort_unstable();
    result
}
#[test]
fn same_tu_cpp_scalar_subscripts_preserve_c_and_original_raw_sites() {
    // Exact compiler-valid old source bytes. The bounded C address-cast
    // is admitted, while the C++ shape remains unclaimed.
    for (lang, path, source, offset) in [
        ("c", "table.c", C.to_owned(), 0),
        ("cpp", "table.cpp", CPP.replace('\n', "\r\n"), 1),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut st = Store::memory().unwrap();
        let (snapshot, raw, _, _) = run(&mut st, root.path(), path, lang, &source);
        assert_eq!(raw_calls(&raw), original_calls(offset));
        assert_eq!(
            relations(&snapshot, path),
            expected(offset, lang == "c", true, false),
            "{lang}"
        );
        let line = source.lines().nth((13 + offset - 1) as usize).unwrap();
        let start = line.find("call_index").unwrap();
        assert_eq!(line[..start].encode_utf16().count(), 37);
        assert_ne!(start, 37);
        let (again, again_raw, published, extracted) =
            run(&mut st, root.path(), path, lang, &source);
        assert_eq!(again, snapshot);
        assert_eq!(again_raw, raw);
        assert!(!published);
        assert_eq!(extracted, 0);
    }
}
#[test]
fn cpp_scalar_subscript_single_expression_bounds_and_invalidation() {
    let root = tempfile::tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    let path = "table.cpp";
    let lang = "cpp";
    // A real unambiguous address expression supports both registered handlers.
    // C++17 comma forms compile but are deliberately outside the scalar profile.
    let source=format!("{}int by_comma(int n) {{ return direct[0, 1](n); }}\nint by_parenthesized(int n) {{ return direct[(0, 1)](n); }}\nint by_comment(int n) {{ return direct[/* exact */1](n); }}\n",CPP.replace("(Ptr)&right","&right")).replace('\n',"\r\n");
    let (baseline, raw, _, _) = run(&mut st, root.path(), path, lang, &source);
    assert_eq!(relations(&baseline, path), expected(1, true, true, true));
    // Parser-only negative: a braced initializer is not a scalar index
    // of this built-in array. This authored invalid form is not compiled.
    let parser_only =
        format!("{source}int by_initializer(int n) {{ return direct[{{1}}](n); }}\r\n");
    let (parser_snapshot, _, _, _) = run(&mut st, root.path(), path, lang, &parser_only);
    assert_eq!(
        relations(&parser_snapshot, path),
        expected(1, true, true, true)
    );
    let (restore, restored_raw, _, _) = run(&mut st, root.path(), path, lang, &source);
    assert_eq!(restore, baseline);
    assert_eq!(restored_raw, raw);
    for edit in [
        "static Ptr *alias = call_index;\r\n",
        "void change(void) { call_index[0] = left; }\r\n",
    ] {
        let changed = format!("{source}{edit}");
        let (warm, changed_raw, _, _) = run(&mut st, root.path(), path, lang, &changed);
        assert_eq!(relations(&warm, path), expected(1, true, false, true));
        assert_eq!(raw_calls(&changed_raw), raw_calls(&raw));
        let (fresh, fresh_raw, _, _) = run(
            &mut Store::memory().unwrap(),
            root.path(),
            path,
            lang,
            &changed,
        );
        assert_eq!(warm, fresh);
        assert_eq!(changed_raw, fresh_raw);
        let (restore, restored_raw, _, _) = run(&mut st, root.path(), path, lang, &source);
        assert_eq!(restore, baseline);
        assert_eq!(restored_raw, raw);
    }
    let (fresh, fresh_raw, _, _) = run(
        &mut Store::memory().unwrap(),
        root.path(),
        path,
        lang,
        &source,
    );
    assert_eq!(fresh, baseline);
    assert_eq!(fresh_raw, raw);
    let (noop, noop_raw, published, extracted) = run(&mut st, root.path(), path, lang, &source);
    assert_eq!(noop, baseline);
    assert_eq!(noop_raw, raw);
    assert!(!published);
    assert_eq!(extracted, 0);
}

#[test]
fn c_cast_address_requires_exact_prior_alias_and_compatible_static_provider() {
    let root = tempfile::tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let path = "table.c";
    let tail = "int by_cast_zero(int n) { return call_index[0](n); }\n";
    let source = format!("{C}{tail}");
    let expected_rows = |src: &str, cast: bool| {
        let offset = (src
            .lines()
            .position(|l| l.contains("int by_literal"))
            .unwrap() as u32
            + 1)
            - 11;
        let mut rows = expected(offset, cast, true, false);
        if cast {
            let line = src
                .lines()
                .position(|l| l.contains("int by_cast_zero"))
                .unwrap();
            let text = src.lines().nth(line).unwrap();
            rows.push((
                "by_cast_zero".into(),
                "right".into(),
                line as u32 + 1,
                text[..text.find("call_index").unwrap()]
                    .encode_utf16()
                    .count() as u32,
                "call_index[]".into(),
            ));
        }
        rows.sort_unstable();
        rows
    };
    let (baseline, raw, _, _) = run(&mut store, root.path(), path, "c", &source);
    assert_eq!(relations(&baseline, path), expected_rows(&source, true));
    let unambiguous = source.replace("(Ptr)&right", "&right");
    let (direct, _, _, _) = run(&mut store, root.path(), path, "c", &unambiguous);
    assert_eq!(relations(&direct, path), expected_rows(&unambiguous, true));
    // Compiler-valid controls: an alternate typedef spelling, incompatible
    // primitive signature, no prior definition, preprocessor authority, and
    // call-like parenthesized form are intentionally not reinterpreted.
    let other = format!(
        "typedef int (*Other)(int);\n{}",
        source.replace("(Ptr)&right", "(Other)&right")
    );
    let chain = source
        .replace("static int left", "typedef Ptr Other;\nstatic int left")
        .replace("(Ptr)&right", "(Other)&right");
    let wrong = format!(
        "static long wrong(int n) {{ return n; }}\n{}",
        source.replace("(Ptr)&right", "(Ptr)&wrong")
    );
    let later = source.replace(
        "static int right(int n) { return -n; }",
        "static int right(int n);",
    ) + "static int right(int n) { return -n; }\n";
    let preproc = format!("#define UNUSED 1\n{source}");
    let call_like = source.replace("(Ptr)&right", "(Ptr)(&right)");
    for changed in [other, chain, wrong, later, preproc, call_like] {
        let (warm, changed_raw, _, _) = run(&mut store, root.path(), path, "c", &changed);
        assert_eq!(
            relations(&warm, path),
            expected_rows(&changed, false),
            "{changed}"
        );
        let (fresh, fresh_raw, _, _) = run(
            &mut Store::memory().unwrap(),
            root.path(),
            path,
            "c",
            &changed,
        );
        assert_eq!(warm, fresh);
        assert_eq!(changed_raw, fresh_raw);
        let (restored, restored_raw, _, _) = run(&mut store, root.path(), path, "c", &source);
        assert_eq!(restored, baseline);
        assert_eq!(restored_raw, raw);
    }
    let bitwise =
        format!("{source}enum {{ Mask = 3, Bit = 1 }};\nstatic int number = (Mask)&Bit;\n");
    let (same, _, _, _) = run(&mut store, root.path(), path, "c", &bitwise);
    assert_eq!(relations(&same, path), expected_rows(&bitwise, true));
    let (fresh, fresh_raw, _, _) = run(
        &mut Store::memory().unwrap(),
        root.path(),
        path,
        "c",
        &source,
    );
    assert_eq!(fresh, baseline);
    assert_eq!(fresh_raw, raw);
    let (restore, restore_raw, _, _) = run(&mut store, root.path(), path, "c", &source);
    assert_eq!(restore, baseline);
    assert_eq!(restore_raw, raw);
    let (noop, noop_raw, published, extracted) = run(&mut store, root.path(), path, "c", &source);
    assert_eq!(noop, baseline);
    assert_eq!(noop_raw, raw);
    assert!(!published);
    assert_eq!(extracted, 0);
}
