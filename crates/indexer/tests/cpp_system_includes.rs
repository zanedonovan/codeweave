//! Held source-only C-family directory order. These ordinary C/C++ fixtures
//! can be compiled with the declared command; the indexer never executes it.
#![cfg(unix)]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{cpp_includes::configuration, index};
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, os::unix::fs::symlink, path::Path};

const ANGLE: &str = "#include <api.h>\nint angle_value(void){return API_VALUE;}\n";
const QUOTED: &str = "#include \"api.h\"\nint quoted_value(void){return API_VALUE;}\n";
const C_ANGLE: &str = "#include <api.h>\nint c_value(void){return API_VALUE;}\n";
const HEADER_NORMAL: &str = "#pragma once\n#define API_VALUE 11\n";
const HEADER_SYSTEM: &str = "#pragma once\n#define API_VALUE 22\n";
const HEADER_OTHER: &str = "#pragma once\n#define API_VALUE 33\n";
const HEADER_QUOTE: &str = "#pragma once\n#define API_VALUE 44\n";
const HEADER_EXTERNAL: &str = "#pragma once\n#define API_VALUE 55\n";
const A: &str = "src/angle.cpp";
const Q: &str = "src/quoted.cpp";
const C: &str = "src/angle.c";

fn put(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn fixture(root: &Path) {
    for (path, body) in [
        (A, ANGLE),
        (Q, QUOTED),
        (C, C_ANGLE),
        ("normal/api.h", HEADER_NORMAL),
        ("system/api.h", HEADER_SYSTEM),
        ("other/api.h", HEADER_OTHER),
        ("quote/api.h", HEADER_QUOTE),
    ] {
        put(root, path, body);
    }
}

fn command(root: &Path, file: &str, flags: &[&str]) -> Value {
    let mut args = vec![if file.ends_with(".c") { "cc" } else { "g++" }];
    args.extend(flags);
    args.extend(["-c", file]);
    json!({"directory":root,"file":file,"arguments":args})
}

fn config(root: &Path, rows: &[Value]) {
    put(root, "compile_commands.json", &json!(rows).to_string());
}

fn publish(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}

fn stable(st: &mut Store, root: &Path, expected: &Snapshot) {
    let report = index(st, root, "r", &Default::default()).unwrap();
    assert!(!report.published && report.extracted == 0);
    assert_eq!(st.snapshot("r").unwrap().unwrap(), *expected);
    assert_eq!(publish(&mut Store::memory().unwrap(), root), *expected);
}

fn raw(st: &Store) -> Vec<GraphFile> {
    let mut rows: Vec<_> = st
        .raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .filter(|f| [A, Q, C].contains(&f.path.as_str()))
        .collect();
    rows.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(rows.len(), 3);
    for f in &rows {
        assert!(f.references.iter().any(|r| r.reference_kind == "imports"
            && r.reference_name == "api.h"
            && (r.line, r.column) == (1, 0)));
    }
    rows
}

fn links(snapshot: &Snapshot) -> BTreeSet<(String, String)> {
    let mut rows = BTreeSet::new();
    for f in &snapshot.files {
        for e in &f.edges {
            if e.kind != "imports" || e.source != format!("file:{}", f.path) {
                continue;
            }
            let target = e.target.strip_prefix("file:").unwrap();
            assert_eq!(e.metadata["basis"], "c-family-tu-header");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!((e.line, e.column), (Some(1), Some(0)));
            assert_eq!(e.provenance, "heuristic");
            rows.insert((f.path.clone(), target.into()));
        }
    }
    rows
}

fn wanted(rows: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    rows.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn explicit_system_order_warm_fresh_and_raw_invariance() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fixture(&root);
    let initial_rows = [
        command(&root, A, &["-I", "normal", "-isystem", "system"]),
        command(
            &root,
            Q,
            &["-isystem", "system", "-iquote", "quote", "-I", "normal"],
        ),
        command(&root, C, &["-isystemsystem"]),
    ];
    config(&root, &initial_rows);
    assert_eq!(
        configuration(&root).unwrap().declared_roots(),
        BTreeSet::from(["normal", "quote", "system"])
    );
    let mut st = Store::memory().unwrap();
    let initial = publish(&mut st, &root);
    let expected = wanted(&[(A, "normal/api.h"), (Q, "quote/api.h"), (C, "system/api.h")]);
    assert_eq!(links(&initial), expected);
    let raw_before = raw(&st);
    stable(&mut st, &root, &initial);

    let flipped = [
        // System arguments still come after normal -I search.
        command(&root, A, &["-isystem", "system", "-I", "normal"]),
        // Quote paths must not be used by angle includes.
        command(
            &root,
            Q,
            &["-I", "normal", "-iquote", "quote", "-isystem", "system"],
        ),
        command(
            &root,
            C,
            &[
                "-iquote", "quote", "-isystem", "other", "-isystem", "system",
            ],
        ),
    ];
    config(&root, &flipped);
    let warm = publish(&mut st, &root);
    assert_eq!(
        links(&warm),
        wanted(&[(A, "normal/api.h"), (Q, "quote/api.h"), (C, "other/api.h")])
    );
    assert_eq!(raw(&st), raw_before);
    stable(&mut st, &root, &warm);

    // Keep the ordinary -I directory but remove its only candidate. The
    // previously explicit system root is now the next bounded authority.
    fs::remove_file(root.join("normal/api.h")).unwrap();
    let fallback = publish(&mut st, &root);
    assert_eq!(
        links(&fallback),
        wanted(&[(A, "system/api.h"), (Q, "quote/api.h"), (C, "other/api.h")])
    );
    assert_eq!(raw(&st), raw_before);
    stable(&mut st, &root, &fallback);

    put(&root, "normal/api.h", HEADER_NORMAL);
    config(&root, &initial_rows);
    let restored = publish(&mut st, &root);
    assert_eq!(restored, initial);
    assert_eq!(raw(&st), raw_before);
    stable(&mut st, &root, &restored);
}

#[test]
fn explicit_system_opaque_order_and_duplicate_identity_refusals() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let foreign_dir = tempfile::tempdir().unwrap();
    let foreign = foreign_dir.path().canonicalize().unwrap();
    put(&foreign, "api.h", HEADER_EXTERNAL);
    let outside = foreign.to_str().unwrap();
    fixture(&root);
    symlink("normal", root.join("alias")).unwrap();
    let normal = root.join("normal");
    let absolute_normal = normal.to_str().unwrap();
    let mut st = Store::memory().unwrap();
    let cases: &[(&[&str], Option<&str>)] = &[
        (&["-isystem", outside, "-isystem", "system"], None),
        (
            &["-isystem", "system", "-isystem", outside],
            Some("system/api.h"),
        ),
        // Preserve the established external-only ordinary search.
        (&["-I", "normal", "-isystem", outside], Some("normal/api.h")),
        // An opaque mixed system directory could alias the normal path.
        (
            &["-I", "normal", "-isystem", outside, "-isystem", "system"],
            None,
        ),
        (
            &["-I", "normal", "-I", "other", "-isystem", "./normal"],
            None,
        ),
        (
            &["-I", "normal", "-I", "other", "-isystem", absolute_normal],
            None,
        ),
        (&["-I", "normal", "-I", "other", "-isystem", "alias"], None),
        (&["-I", "alias", "-isystem", "system"], None),
        (&["-iquote", "system", "-isystem", "system"], None),
        (&["-isystem", "missing", "-isystem", "system"], None),
        (&["-isystem", "system", "-isystem", "./system"], None),
        (&["-isystem", "../other", "-isystem", "system"], None),
        (
            &["-isystem", "other", "-isystem", "system"],
            Some("other/api.h"),
        ),
        (
            &["-isystem", "system", "-isystem", "other"],
            Some("system/api.h"),
        ),
    ];
    for (flags, target) in cases {
        config(&root, &[command(&root, A, flags)]);
        let snapshot = publish(&mut st, &root);
        let expected = target.map_or_else(BTreeSet::new, |p| wanted(&[(A, p)]));
        assert_eq!(links(&snapshot), expected, "{flags:?}");
        assert_eq!(publish(&mut Store::memory().unwrap(), &root), snapshot);
    }

    // Distinct local system paths exceed the new class limit, independently
    // of duplicate detection. Each is an actual held ordinary directory.
    let dirs: Vec<_> = (0..65).map(|i| format!("dir{i}")).collect();
    for d in &dirs {
        fs::create_dir(root.join(d)).unwrap();
    }
    put(&root, "dir64/api.h", HEADER_SYSTEM);
    let args: Vec<_> = dirs.iter().flat_map(|d| ["-isystem", d.as_str()]).collect();
    config(&root, &[command(&root, A, &args)]);
    assert!(links(&publish(&mut st, &root)).is_empty());
}

#[test]
fn system_candidate_omission_and_linked_leaf_block_later_authority() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let foreign = tempfile::tempdir().unwrap();
    put(foreign.path(), "api.h", HEADER_EXTERNAL);
    fixture(&root);
    config(
        &root,
        &[command(
            &root,
            A,
            &["-isystem", "system", "-isystem", "other"],
        )],
    );
    let mut st = Store::memory().unwrap();
    let initial = publish(&mut st, &root);
    assert_eq!(links(&initial), wanted(&[(A, "system/api.h")]));
    put(&root, ".gitignore", "system/api.h\n");
    let omitted = publish(&mut st, &root);
    assert!(links(&omitted).is_empty());
    assert_eq!(publish(&mut Store::memory().unwrap(), &root), omitted);
    fs::remove_file(root.join(".gitignore")).unwrap();
    fs::remove_file(root.join("system/api.h")).unwrap();
    symlink(foreign.path().join("api.h"), root.join("system/api.h")).unwrap();
    let linked = publish(&mut st, &root);
    assert!(links(&linked).is_empty());
    assert_eq!(publish(&mut Store::memory().unwrap(), &root), linked);
    fs::remove_file(root.join("system/api.h")).unwrap();
    // A hard-linked regular file also lacks single-link header authority.
    fs::hard_link(root.join("other/api.h"), root.join("system/api.h")).unwrap();
    let hardlinked = publish(&mut st, &root);
    assert!(links(&hardlinked).is_empty());
    assert_eq!(publish(&mut Store::memory().unwrap(), &root), hardlinked);
    fs::remove_file(root.join("system/api.h")).unwrap();
    let absent = publish(&mut st, &root);
    assert_eq!(links(&absent), wanted(&[(A, "other/api.h")]));
    assert_eq!(publish(&mut Store::memory().unwrap(), &root), absent);
    put(&root, "system/api.h", HEADER_SYSTEM);
    let restored = publish(&mut st, &root);
    assert_eq!(restored, initial);
    stable(&mut st, &root, &restored);
}
