use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use tempfile::tempdir;
const FLUTTER: &str = include_str!("fixtures/dispatch_evidence/main.dart");
const JAVA: &str = include_str!("fixtures/dispatch_evidence/Splitter.java");
type Pair = (String, u32, String, u32);
fn edges(s: &Snapshot, tag: &str) -> Vec<Pair> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    let mut list = vec![];
    for e in s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == tag)
    {
        let (a, b) = (nodes[&e.source], nodes[&e.target]);
        assert_eq!(e.provenance, "heuristic");
        assert_eq!(e.kind, "calls");
        assert_eq!(a.file_path, b.file_path);
        assert!(e.line.is_some() && e.column.is_some());
        assert_eq!(
            e.metadata["dispatch"],
            if tag == "flutter-build" {
                "possible-framework-rebuild"
            } else {
                "possible-virtual"
            }
        );
        list.push((a.name.clone(), a.start_line, b.name.clone(), b.start_line));
    }
    list.sort();
    list
}
fn idx(p: &Path, file: &str, src: &str, st: &mut Store) -> Snapshot {
    fs::write(p.join(file), src).unwrap();
    index(st, p, "test", &Default::default()).unwrap();
    st.snapshot("test").unwrap().unwrap()
}
fn dart(s: &str) -> Vec<Pair> {
    let tmp = tempdir().unwrap();
    edges(
        &idx(tmp.path(), "main.dart", s, &mut Store::memory().unwrap()),
        "flutter-build",
    )
}
fn java(s: &str) -> Vec<Pair> {
    let tmp = tempdir().unwrap();
    edges(
        &idx(
            tmp.path(),
            "Splitter.java",
            s,
            &mut Store::memory().unwrap(),
        ),
        "interface-impl",
    )
}
#[test]
fn flutter_actual_sdk_class_uses_set_state_to_schedule_own_build_and_rebinds_on_change() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut st = Store::memory().unwrap();
    let first = idx(p, "main.dart", FLUTTER, &mut st);
    assert_eq!(
        edges(&first, "flutter-build"),
        [("_increment".into(), 8, "build".into(), 14)]
    );
    let same = idx(p, "main.dart", FLUTTER, &mut st);
    assert_eq!(first.revision, same.revision);
    let changed = idx(
        p,
        "main.dart",
        &FLUTTER.replace("setState(()", "unrelated(()"),
        &mut st,
    );
    assert_ne!(first.revision, changed.revision);
    assert!(edges(&changed, "flutter-build").is_empty());
    assert_eq!(
        edges(&idx(p, "main.dart", FLUTTER, &mut st), "flutter-build").len(),
        1
    );
    let pref = FLUTTER
        .replace("material.dart\";", "material.dart\" as ui;")
        .replace("extends State<", "extends ui.State<")
        .replace("extends StatefulWidget", "extends ui.StatefulWidget")
        .replace(
            "Widget build(BuildContext",
            "ui.Widget build(ui.BuildContext",
        )
        .replace("setState(()", "this.setState(()");
    assert_eq!(dart(&pref), [("_increment".into(), 8, "build".into(), 14)]);
}
#[test]
fn flutter_wrong_type_shadowed_origin_unbound_or_async_callback_and_other_receiver_abstain() {
    for (name, src) in [
        (
            "foreign package",
            FLUTTER.replace("package:flutter/material.dart", "package:fake/widgets.dart"),
        ),
        (
            "conditional import",
            FLUTTER.replace(
                "material.dart\";",
                "material.dart\" if (dart.library.io) 'decoy.dart';",
            ),
        ),
        (
            "deferred prefix",
            FLUTTER
                .replace("material.dart\";", "material.dart\" deferred as ui;")
                .replace("extends State<", "extends ui.State<")
                .replace("extends StatefulWidget", "extends ui.StatefulWidget")
                .replace(
                    "Widget build(BuildContext",
                    "ui.Widget build(ui.BuildContext",
                ),
        ),
        (
            "nullable build result",
            FLUTTER.replace("Widget build(", "Widget? build("),
        ),
        (
            "generic build overload",
            FLUTTER.replace("Widget build(", "Widget build<X>("),
        ),
        (
            "plain local class",
            FLUTTER.replace("extends State<CounterPage>", ""),
        ),
        (
            "hidden State",
            FLUTTER.replace("material.dart\";", "material.dart\" hide State;"),
        ),
        (
            "fake State class",
            format!("{FLUTTER}\nclass State<T> {{}}"),
        ),
        (
            "wrong widget base",
            FLUTTER.replace("extends StatefulWidget", "extends Other"),
        ),
        (
            "wrong build arg",
            FLUTTER.replace("build(BuildContext", "build(Unrelated"),
        ),
        (
            "mixin",
            FLUTTER.replace(
                "extends State<CounterPage> {",
                "extends State<CounterPage> with Rebind {",
            ),
        ),
        (
            "unknown receiver",
            FLUTTER.replace("setState(()", "other.setState(()"),
        ),
        (
            "local binding",
            FLUTTER.replace("    setState", "    final setState = other;\n    setState"),
        ),
        (
            "param binding",
            FLUTTER.replace("_increment()", "_increment(void Function() setState)"),
        ),
        (
            "class override",
            FLUTTER.replace(
                "  int _count",
                "  void setState(dynamic callback) {}\n  int _count",
            ),
        ),
        (
            "nested closure",
            FLUTTER
                .replace("    setState(()", "    final run=(){setState(()")
                .replace("    });", "    });};"),
        ),
        (
            "string/comment only",
            FLUTTER.replace(
                "    setState(() {\n      _count++;\n    });",
                "    print('setState(() {})'); // setState(() {})",
            ),
        ),
        (
            "async callback",
            FLUTTER.replace("setState(() {", "setState(() async {"),
        ),
        (
            "ambiguous import",
            format!("import 'local.dart';\n{FLUTTER}"),
        ),
    ] {
        assert!(dart(&src).is_empty(), "unexpected edge: {name}");
    }
}
#[test]
fn java_actual_anonymous_overrides_are_typed_possible_dispatch_not_a_global_name_join() {
    let tmp = tempdir().unwrap();
    let p = tmp.path();
    let mut st = Store::memory().unwrap();
    let first = idx(p, "Splitter.java", JAVA, &mut st);
    assert_eq!(
        edges(&first, "interface-impl"),
        [("separatorStart".into(), 4, "separatorStart".into(), 10)]
    );
    let src=JAVA.replace("  abstract int separatorStart(int start);","  abstract int separatorStart(int start);\n  abstract int separatorStart(long start);").replace("int separatorStart(int start) { return start + 1; }","int separatorStart(int start) { return start + 1; }\n      @java.lang.Override int separatorStart(long start) { return (int)start; }");
    let list = java(&src);
    assert_eq!(list.len(), 2);
    assert_eq!((list[0].1, list[0].3, list[1].1, list[1].3), (4, 11, 5, 13));
    let as_iface = JAVA
        .replace("abstract class BaseIter", "interface BaseIter")
        .replace(
            "      int separatorStart",
            "      public int separatorStart",
        );
    assert_eq!(java(&as_iface).len(), 1);
    let deleted = idx(
        p,
        "Splitter.java",
        &JAVA.replace("new BaseIter() {", "new Other() {"),
        &mut st,
    );
    assert!(edges(&deleted, "interface-impl").is_empty());
    assert_ne!(first.revision, deleted.revision);
}
#[test]
fn java_wrong_overload_result_access_annotation_and_unproven_type_never_define_a_virtual_target() {
    for (name, src) in [
        ("same-line anonymous owners collapse", "abstract class A { abstract int f(); }
class Test { Object[] go(){return new Object[]{ new A(){@Override int f(){return 1;}}, new A(){@Override int f(){return 2;}} };} }".into()),

        (
            "different argument",
            JAVA.replace(
                "int separatorStart(int start) {",
                "int separatorStart(long start) {",
            ),
        ),
        (
            "different result",
            JAVA.replace(
                "int separatorStart(int start) {",
                "long separatorStart(int start) {",
            ),
        ),
        (
            "wrong accessibility",
            JAVA.replace(
                "abstract int separatorStart",
                "public abstract int separatorStart",
            ),
        ),
        (
            "static impl",
            JAVA.replace(
                "      int separatorStart",
                "      static int separatorStart",
            ),
        ),
        (
            "foreign base",
            JAVA.replace("new BaseIter()", "new other.BaseIter()"),
        ),
        (
            "plain allocation with no anonymous override",
            JAVA.replace("int separatorStart(int start) {", "int other(int start) {"),
        ),
        (
            "shadowed base",
            format!("{JAVA}\nclass Outer {{ abstract class BaseIter {{}} }}"),
        ),
        (
            "foreign annotation",
            JAVA.replace(
                "package com.example;",
                "package com.example;\nimport other.Override;",
            ),
        ),
        ("nested foreign annotation",JAVA.replace("public class Splitter {","public class Splitter { @interface Override {}")),
        ("checked throws added",JAVA.replace("int separatorStart(int start) {","int separatorStart(int start) throws java.io.IOException {")),
        (
            "shadowed annotation",
            format!("{JAVA}\n@interface Override {{}}"),
        ),
        (
            "abstract non-evidence",
            JAVA.replace(
                "abstract int separatorStart(int start);",
                "int separatorStart(int start){return start;}",
            ),
        ),
        (
            "same names in comment",
            JAVA.replace("@Override", "/*@Override*/"),
        ),
    ] {
        assert!(java(&src).is_empty(), "unexpected edge: {name}");
    }
}
#[test]
fn compiler_covered_files_do_not_gain_source_inferred_dispatch_even_when_types_match() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        position_encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        documents: Vec<Doc>,
    }
    for (name, source, tag) in [
        ("main.dart", FLUTTER, "flutter-build"),
        ("Splitter.java", JAVA, "interface-impl"),
    ] {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("repo");
        fs::create_dir(&root).unwrap();
        let mut db = Store::memory().unwrap();
        assert_eq!(edges(&idx(&root, name, source, &mut db), tag).len(), 1);
        let path = tmp.path().join("test.scip");
        fs::write(
            &path,
            Idx {
                documents: vec![Doc {
                    path: name.into(),
                    text: source.into(),
                    position_encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut db,
            &root,
            "test",
            &IndexOptions {
                scip: vec![path],
                ..Default::default()
            },
        )
        .unwrap();
        let s = db.snapshot("test").unwrap().unwrap();
        assert!(edges(&s, tag).is_empty());
        assert!(s
            .files
            .iter()
            .find(|f| f.path == name)
            .unwrap()
            .nodes
            .iter()
            .any(|n| n.metadata.get("scipDocumentHash").is_some()));
    }
}
