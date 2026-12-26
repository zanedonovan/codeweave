//! Exact declared source navigation, not a CF runtime mapping resolver.
#![cfg(target_os = "linux")]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::path::Path;
const APP: &str = include_str!("fixtures/cfml_application_mapping/Application.cfc");
const RECEIVER: &str = include_str!("fixtures/cfml_application_mapping/handlers/Receiver.cfc");
const TARGET: &str = "libsrc/system/web/Controller.cfc";
const FILES: &[(&str, &str)] = &[
    (
        "Application.cfc",
        include_str!("fixtures/cfml_application_mapping/Application.cfc"),
    ),
    (
        "libsrc/system/web/Controller.cfc",
        include_str!("fixtures/cfml_application_mapping/libsrc/system/web/Controller.cfc"),
    ),
    (
        "handlers/Main.cfc",
        include_str!("fixtures/cfml_application_mapping/handlers/Main.cfc"),
    ),
    (
        "handlers/Receiver.cfc",
        include_str!("fixtures/cfml_application_mapping/handlers/Receiver.cfc"),
    ),
    (
        "legacy/Old.cfc",
        include_str!("fixtures/cfml_application_mapping/legacy/Old.cfc"),
    ),
    (
        "other/Controller.cfc",
        include_str!("fixtures/cfml_application_mapping/other/Controller.cfc"),
    ),
    (
        "plain/Local.cfc",
        include_str!("fixtures/cfml_application_mapping/plain/Local.cfc"),
    ),
    (
        "plain/Caller.cfc",
        include_str!("fixtures/cfml_application_mapping/plain/Caller.cfc"),
    ),
    (
        "plain/Derived.cfc",
        include_str!("fixtures/cfml_application_mapping/plain/Derived.cfc"),
    ),
];
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}
fn prepare(root: &Path) {
    for (p, s) in FILES {
        put(root, p, s);
    }
}
fn run(root: &Path, st: &mut Store) -> (Snapshot, bool, usize) {
    let report = index(st, root, "r", &IndexOptions::default()).unwrap();
    (
        st.snapshot("r").unwrap().unwrap(),
        report.published,
        report.extracted,
    )
}
fn raw(st: &Store) -> Vec<GraphFile> {
    let mut fs: Vec<_> = st
        .raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .collect();
    fs.sort_by(|a, b| a.path.cmp(&b.path));
    fs
}
fn mapped(s: &Snapshot) -> Vec<(String, String, u32, u32)> {
    let mut out = Vec::new();
    for f in &s.files {
        for e in f.edges.iter().filter(|e| {
            matches!(
                e.metadata["basis"].as_str(),
                Some("cfml-mapped-component-path" | "cfml-mapped-declared-receiver")
            )
        }) {
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.metadata["mappingPath"], "Application.cfc");
            let owner = f.nodes.iter().find(|n| n.id == e.source).unwrap();
            let dst = s
                .files
                .iter()
                .find_map(|f| f.nodes.iter().find(|n| n.id == e.target))
                .unwrap();
            assert_eq!(dst.file_path, TARGET);
            if e.kind == "calls" {
                assert_eq!(owner.name, "go");
                assert_eq!(dst.kind, "method");
                assert_eq!(dst.name, "handle");
            } else {
                assert_eq!(owner.kind, "class");
                assert_eq!(dst.kind, "class");
            }
            out.push((
                f.path.clone(),
                e.kind.clone(),
                e.line.unwrap(),
                e.column.unwrap(),
            ));
        }
    }
    out.sort();
    out
}
fn expected() -> Vec<(String, String, u32, u32)> {
    vec![
        ("handlers/Main.cfc".into(), "extends".into(), 1, 19),
        ("handlers/Receiver.cfc".into(), "calls".into(), 3, 11),
        ("legacy/Old.cfc".into(), "extends".into(), 1, 22),
    ]
}
fn ordinary(s: &Snapshot) {
    let target = s
        .files
        .iter()
        .find(|f| f.path == "plain/Local.cfc")
        .unwrap();
    let mut got = Vec::new();
    for f in s
        .files
        .iter()
        .filter(|f| matches!(f.path.as_str(), "plain/Caller.cfc" | "plain/Derived.cfc"))
    {
        for e in &f.edges {
            if target.nodes.iter().any(|n| n.id == e.target) {
                got.push((e.kind.as_str(), e.line.unwrap(), e.column.unwrap()));
            }
        }
    }
    got.sort();
    assert_eq!(
        got,
        vec![("calls", 3, 11), ("calls", 6, 11), ("extends", 1, 19)]
    );
}
fn verify(root: &Path, st: &mut Store, want: &[(String, String, u32, u32)]) -> Snapshot {
    let (warm, _, _) = run(root, st);
    assert_eq!(warm, run(root, &mut Store::memory().unwrap()).0);
    assert_eq!(mapped(&warm), want);
    ordinary(&warm);
    warm
}
#[test]
fn explicit_mapping_preserves_raw_and_ordinary_links() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let first = verify(root, &mut st, &expected());
    for r in raw(&st) {
        let direct = cg_extract::extract(
            &r.path,
            &std::fs::read_to_string(root.join(&r.path)).unwrap(),
            "cfml",
        )
        .unwrap();
        assert_eq!(r.references, direct.references);
        assert_eq!(r.nodes, direct.nodes);
        assert_eq!(r.edges, direct.edges);
    }
    put(
        root,
        "Application.cfc",
        &APP.replace("/coldbox", "/ColdBox"),
    );
    verify(root, &mut st, &expected());
    put(root, "Application.cfc", APP);
    assert_eq!(verify(root, &mut st, &expected()), first);
    let (noop, published, extracted) = run(root, &mut st);
    assert_eq!(noop, first);
    assert!(!published);
    assert_eq!(extracted, 0);
}
#[test]
fn mapping_literal_and_receiver_authority_abstain() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let first = verify(root, &mut st, &expected());
    for edit in [
        APP.replace("/coldbox","/other"),
        APP.replace("\"/coldbox\"","alias"),
        APP.replace("\"libsrc\"","directory"),
        APP.replace("libsrc","../libsrc"),
        APP.replace("libsrc","/libsrc"),
        APP.replace("getCurrentTemplatePath()","getCurrentTemplatePath(foo)"),
        APP.replace("getDirectoryFromPath","otherFunction"),
        APP.replace(" & "," + "),
        APP.replace("\n}\n","\n  public function f() {}\n}\n"),
        APP.replace("this.mappings","this[\"mappings\"]"),
        "component { if (enabled) { this.mappings = { \"/coldbox\": getDirectoryFromPath(getCurrentTemplatePath()) & \"libsrc\" }; } }".into(),
        APP.replace("\"libsrc\" }","\"libsrc\", \"/ColdBox\": getDirectoryFromPath(getCurrentTemplatePath()) & \"libsrc\" }"),
    ] {
        put(root,"Application.cfc",&edit);verify(root,&mut st,&[]);
    }
    std::fs::remove_file(root.join("Application.cfc")).unwrap();
    verify(root, &mut st, &[]);
    put(root, "Application.cfc", APP);
    for edit in [
        RECEIVER.replace(
            "return receiver.handle();",
            "receiver=other; return receiver.handle();",
        ),
        RECEIVER.replace(
            "return receiver.handle();",
            "if (flag) { return receiver.handle(); }",
        ),
        RECEIVER.replace(
            "required coldbox.system.web.Controller receiver",
            "required any receiver",
        ),
        RECEIVER.replace("receiver.handle()", "receiver.handle(1)"),
    ] {
        put(root, "handlers/Receiver.cfc", &edit);
        let mut want = expected();
        want.remove(1);
        verify(root, &mut st, &want);
    }
    put(root, "handlers/Receiver.cfc", RECEIVER);
    put(
        root,
        TARGET,
        "component { private function handle() { return 1; } }",
    );
    let mut want = expected();
    want.remove(1);
    verify(root, &mut st, &want);
    put(
        root,
        TARGET,
        "component { package function handle() { return 1; } }",
    );
    verify(root, &mut st, &want);
    put(
        root,
        TARGET,
        FILES.iter().find(|(p, _)| *p == TARGET).unwrap().1,
    );
    assert_eq!(verify(root, &mut st, &expected()), first);
}

#[test]
fn incomplete_component_roots_and_unproved_call_arity_abstain() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let first = verify(root, &mut st, &expected());
    let tag = FILES
        .iter()
        .find(|(p, _)| *p == "legacy/Old.cfc")
        .unwrap()
        .1;
    let script = FILES
        .iter()
        .find(|(p, _)| *p == "handlers/Main.cfc")
        .unwrap()
        .1;
    let target = FILES.iter().find(|(p, _)| *p == TARGET).unwrap().1;
    let mut script_and_receiver = expected();
    script_and_receiver.remove(2);
    for invalid in [
        "<cfcomponent extends=\"coldbox.system.web.Controller\">".into(),
        tag.replace("</cfcomponent>", ""),
        format!("{tag}{tag}"),
        tag.replace(
            "</cfcomponent>",
            "<cfcomponent></cfcomponent></cfcomponent>",
        ),
        format!("{tag}</cfcomponent>"),
        format!("<cfset z=1>\n{tag}"),
        tag.replace(" extends=", " extends=\"other.Decoy\" extends="),
        tag.replace(" extends=", " displayname=\"Legacy\" extends="),
        tag.replace(" extends=", " implements="),
    ] {
        put(root, "legacy/Old.cfc", &invalid);
        verify(root, &mut st, &script_and_receiver);
    }
    put(root, "legacy/Old.cfc", tag);
    let mut tag_and_receiver = expected();
    tag_and_receiver.remove(0);
    for invalid in [
        format!("{script}{script}"),
        format!("x=1;\n{script}"),
        script.replace(" extends=", " extends=\"other.Decoy\" extends="),
        script.replace(" extends=", " displayname=\"Main\" extends="),
        script.replace(" extends=", " implements="),
    ] {
        put(root, "handlers/Main.cfc", &invalid);
        verify(root, &mut st, &tag_and_receiver);
    }
    put(root, "handlers/Main.cfc", script);
    let mut extends_only = expected();
    extends_only.remove(1);
    // Exact class remains a navigation target, but zero-argument callable
    // authority is not established by a required parameter or by tag syntax.
    for body in [
        "component { public function handle(required string value) { return 1; } }",
        "<cfcomponent>\n<cffunction name=\"handle\" access=\"public\"><cfreturn 1></cffunction>\n</cfcomponent>\n",
    ] {
        put(root,TARGET,body);
        verify(root,&mut st,&extends_only);
    }
    for body in [
        "<cfcomponent>",
        "<cfcomponent><cffunction name=\"handle\"><cfreturn 1></cffunction>",
        "component { function other() { function handle() { return 1; } } }",
        "component {} component { public function handle() { return 1; } }",
    ] {
        put(root, TARGET, body);
        verify(root, &mut st, &[]);
    }
    put(root, TARGET, target);
    assert_eq!(verify(root, &mut st, &expected()), first);
}

#[test]
fn existing_ordinary_component_takes_no_mapped_credit() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let first = verify(root, &mut st, &expected());
    let ordinary_path = "coldbox/system/web/Controller.cfc";
    put(
        root,
        ordinary_path,
        "component { public function handle() { return 9; } }",
    );
    let with_ordinary = verify(root, &mut st, &[]);
    let ordinary_file = with_ordinary
        .files
        .iter()
        .find(|f| f.path == ordinary_path)
        .unwrap();
    let count = with_ordinary
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| {
            matches!(e.kind.as_str(), "calls" | "extends")
                && ordinary_file.nodes.iter().any(|n| n.id == e.target)
        })
        .count();
    assert_eq!(count, 3);
    std::fs::remove_dir_all(root.join("coldbox")).unwrap();
    assert_eq!(verify(root, &mut st, &expected()), first);
}
#[test]
fn metadata_only_competitors_retract_and_restore() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    put(root,".gitignore","handlers/Application.cfm\nlibsrc/system/Application.cfc\ncoldbox/\nhandlers/coldbox/\nlibsrc/system/web/controller.cfc\n");
    let first = verify(root, &mut st, &expected());
    let old_raw = raw(&st);
    for (path, want) in [
        ("handlers/Application.cfm", vec![expected()[2].clone()]),
        ("libsrc/system/Application.cfc", vec![]),
        ("coldbox/system/web/Controller.cfc", vec![]),
        (
            "handlers/coldbox/system/web/Controller.cfc",
            vec![expected()[2].clone()],
        ),
        ("libsrc/system/web/controller.cfc", vec![]),
    ] {
        put(root, path, "component {}");
        let (warm, published, extracted) = run(root, &mut st);
        assert!(published);
        assert_eq!(extracted, 0);
        assert_ne!(warm.revision, first.revision);
        assert_eq!(raw(&st), old_raw);
        assert_eq!(mapped(&warm), want);
        ordinary(&warm);
        assert_eq!(run(root, &mut Store::memory().unwrap()).0, warm);
        std::fs::remove_file(root.join(path)).unwrap();
        // Remove only fixture-created empty competitor dirs so the exact
        // old complete authority is restored, not an unknown omitted path.
        if path.contains("coldbox/") {
            let competitor = if path.starts_with("handlers/") {
                "handlers/coldbox"
            } else {
                "coldbox"
            };
            std::fs::remove_dir_all(root.join(competitor)).unwrap();
        }
        assert_eq!(verify(root, &mut st, &expected()), first);
    }
    put(root, "Application.cfm", "");
    verify(root, &mut st, &[]);
    std::fs::remove_file(root.join("Application.cfm")).unwrap();
    put(root, "application.cfc", APP);
    verify(root, &mut st, &[]);
    std::fs::remove_file(root.join("application.cfc")).unwrap();
    std::os::unix::fs::symlink(
        root.join("Application.cfc"),
        root.join("handlers/Application.cfm"),
    )
    .unwrap();
    verify(root, &mut st, &[expected()[2].clone()]);
    std::fs::remove_file(root.join("handlers/Application.cfm")).unwrap();
    std::fs::hard_link(root.join(TARGET), root.join("copy.cfc")).unwrap();
    verify(root, &mut st, &[]);
    std::fs::remove_file(root.join("copy.cfc")).unwrap();
    assert_eq!(verify(root, &mut st, &expected()), first);
}
#[test]
fn mapping_respects_compiler_overlay_and_bounds() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("project");
    prepare(&root);
    for (p, want) in [
        ("Application.cfc", vec![]),
        (
            "handlers/Receiver.cfc",
            vec![expected()[0].clone(), expected()[2].clone()],
        ),
        (TARGET, vec![]),
    ] {
        let scip = d.path().join("doc.scip");
        std::fs::write(
            &scip,
            Idx {
                docs: vec![Doc {
                    path: p.into(),
                    text: std::fs::read_to_string(root.join(p)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut st = Store::memory().unwrap();
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        let s = st.snapshot("r").unwrap().unwrap();
        assert_eq!(mapped(&s), want);
        ordinary(&s);
    }
    for i in 0..257 {
        put(&root, &format!("extra/Other{i}.cfc"), "component {}");
    }
    verify(&root, &mut Store::memory().unwrap(), &[]);
}
