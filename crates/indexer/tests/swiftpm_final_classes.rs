//! The old pure-struct SwiftPM wrapper profile is covered in react_routes.rs.
#![cfg(target_os = "linux")]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions, IndexReport};
use prost::Message;
use std::collections::BTreeMap;
use std::path::Path;

const PKG: &str = "// swift-tools-version: 5.9\nimport PackageDescription\nlet package = Package(name: \"Demo\", targets: [.target(name: \"M\"), .target(name: \"Other\")])\n";
const WRAP: &str = "@propertyWrapper public struct Argument<T> { public var wrappedValue: T\n public init(wrappedValue: T) { self.wrappedValue = wrappedValue }\n}\n";
const VIA: &str = "@propertyWrapper struct Via { var wrappedValue: Int\n init(through: Pivot.Type) { wrappedValue = 0 }\n}\n";
const COMMAND: &str = "final class Command {\n @Argument var name: String = \"\"\n}\n";
const MODEL: &str = "final class Model {\n @Via(through: Pivot.self) var count: Int\n}\n";
const PIVOT: &str = "final class Pivot {}\n";
fn put(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
fn fixture(root: &Path) {
    for (p, s) in [
        ("Package.swift", PKG),
        ("Sources/M/Argument.swift", WRAP),
        ("Sources/M/Command.swift", COMMAND),
        ("Sources/M/Model.swift", MODEL),
        ("Sources/M/Pivot.swift", PIVOT),
        ("Sources/M/Via.swift", VIA),
        ("Sources/Other/Decoy.swift", WRAP),
    ] {
        put(root, p, s);
    }
    put(root, ".ignore", "/Sources/M/Hidden.swift\n");
}
fn run(store: &mut Store, root: &Path) -> (IndexReport, Snapshot) {
    let report = index(store, root, "r", &IndexOptions::default()).unwrap();
    (report, store.snapshot("r").unwrap().unwrap())
}
type Row = (String, String, String, u32, u32);
fn rows(s: &Snapshot) -> Vec<Row> {
    let ids: BTreeMap<_, _> = s.files.iter().flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n)).collect();
    let mut rows = vec![];
    for f in &s.files {
        for e in &f.edges {
            if e.metadata["synthesizedBy"] != "swiftpm-wrapper-type" {
                continue;
            }
            let a = ids[e.source.as_str()];
            let b = ids[e.target.as_str()];
            assert_eq!(a.file_path, f.path);
            assert_eq!(e.kind, "references");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["target"], "M");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.metadata["classTargetAuthority"], "held-direct-swiftpm-final-class");
            assert!(a.kind == "class" || a.kind == "struct");
            assert_eq!(b.kind, if b.name == "Pivot" { "class" } else { "struct" });
            assert!(b.file_path.starts_with("Sources/M/"));
            assert_eq!(a.qualified_name, a.name);
            assert_eq!(b.qualified_name, b.name);
            rows.push((a.name.clone(), b.file_path.clone(), e.metadata["basis"].as_str().unwrap().into(), e.line.unwrap(), e.column.unwrap()));
        }
    }
    rows.sort();
    rows
}
fn expect_rows() -> Vec<Row> {
    vec![
        ("Command".into(), "Sources/M/Argument.swift".into(), "property-wrapper".into(), 2, 2),
        ("Model".into(), "Sources/M/Pivot.swift".into(), "metatype-argument".into(), 2, 15),
        ("Model".into(), "Sources/M/Via.swift".into(), "property-wrapper".into(), 2, 2),
    ]
}
fn raw_for(store: &Store, path: &str) -> GraphFile {
    store.raw_cache("r").unwrap().into_iter()
        .find(|(_, f)| f.path == path).unwrap().1
}
fn raw_sites(f: &GraphFile, owner: &str) -> Vec<(String, String, u32, u32)> {
    let id = &f.nodes.iter().find(|n| n.name == owner && n.kind == "class").unwrap().id;
    let mut r: Vec<_> = f.references.iter().filter(|x| &x.from_node_id == id).map(|x| {
        assert!(x.candidates.is_empty() && x.scip_symbol.is_none());
        (x.reference_name.clone(), x.reference_kind.clone(), x.line, x.column)
    }).collect();
    r.sort();
    r
}
#[test]
fn final_class_wrappers_use_exact_raw_sites_and_retract_on_ignored_direct_competitor() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root);
    let mut warm = Store::memory().unwrap();
    let (_, baseline) = run(&mut warm, root);
    assert_eq!(rows(&baseline), expect_rows());
    let command = raw_for(&warm, "Sources/M/Command.swift");
    let model = raw_for(&warm, "Sources/M/Model.swift");
    assert_eq!(raw_sites(&command, "Command"), vec![("Argument".into(), "decorates".into(), 2, 1)]);
    assert_eq!(raw_sites(&model, "Model"), vec![
        ("Pivot".into(), "references".into(), 2, 15),
        ("Via".into(), "decorates".into(), 2, 1),
    ]);
    let raw = warm.raw_cache("r").unwrap();
    assert!(raw.iter().all(|(_, f)| f.edges.iter().all(|e| e.metadata["synthesizedBy"] != "swiftpm-wrapper-type")));

    // A name omitted by admission must withdraw all class proofs without reading it.
    // The existing seven source files are unchanged and must be reused.
    put(root, "Sources/M/Hidden.swift", "struct Argument {}\n");
    let (retract, removed) = run(&mut warm, root);
    assert!(rows(&removed).is_empty());
    assert!(retract.published);
    assert_eq!(retract.extracted, 0);
    assert_eq!(retract.reused, 7);
    assert_eq!(warm.raw_cache("r").unwrap(), raw);
    let (_, fresh_removed) = run(&mut Store::memory().unwrap(), root);
    assert_eq!(removed, fresh_removed);
    assert_ne!(removed.revision, baseline.revision);

    std::fs::remove_file(root.join("Sources/M/Hidden.swift")).unwrap();
    let (restore, restored) = run(&mut warm, root);
    assert!(restore.published);
    assert_eq!(restore.extracted, 0);
    assert_eq!(restored, baseline);
    assert_eq!(warm.raw_cache("r").unwrap(), raw);
    let (_, fresh) = run(&mut Store::memory().unwrap(), root);
    assert_eq!(fresh, baseline);
    let (noop, same) = run(&mut warm, root);
    assert!(!noop.published);
    assert_eq!(noop.extracted, 0);
    assert_eq!(same, baseline);
}
#[test]
fn class_profile_requires_root_manifest_plain_final_and_complete_direct_target() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root);
    let mut store = Store::memory().unwrap();
    assert_eq!(rows(&run(&mut store, root).1), expect_rows());

    // Refuse the whole affected class target for unsupported shape or authority.
    for modified in [
        COMMAND.replace("final class", "class"),
        COMMAND.replace("final class Command", "final class Command<T>"),
        COMMAND.replace("final class Command", "final class Command: Base"),
        COMMAND.replace("final class Command {", "final class Command {\n struct Nested {}"),
        format!("import Unverified\n{COMMAND}"),
        COMMAND.replace("final class Command {", "final class Command {\n var helper = 0, Pivot = 1"),
    ] {
        put(root, "Sources/M/Command.swift", &modified);
        assert!(rows(&run(&mut store, root).1).is_empty(), "{modified}");
        put(root, "Sources/M/Command.swift", COMMAND);
        assert_eq!(rows(&run(&mut store, root).1), expect_rows());
    }
    for modified in [
        PKG.replace(".target(name: \"M\")", ".target(name: \"Wrong\")"),
        PKG.replace("name: \"M\"", "name: \"M\", path: \"Elsewhere\""),
    ] {
        put(root, "Package.swift", &modified);
        assert!(rows(&run(&mut store, root).1).is_empty(), "{modified}");
        put(root, "Package.swift", PKG);
        assert_eq!(rows(&run(&mut store, root).1), expect_rows());
    }
    for (path, text) in [
        ("Sources/M/argument.swift", "struct Unrelated {}\n"),
        ("Sources/M/sub/marker.txt", "nested directory not admitted by the direct profile"),
        ("Package@swift-6.0.swift", PKG),
        ("Sources/m/Other.swift", "struct Other {}\n"),
    ] {
        put(root, path, text);
        assert!(rows(&run(&mut store, root).1).is_empty(), "{path}");
        std::fs::remove_file(root.join(path)).unwrap();
        if path == "Sources/M/sub/marker.txt" || path == "Sources/m/Other.swift" {
            std::fs::remove_dir(root.join(path).parent().unwrap()).unwrap();
        }
        assert_eq!(rows(&run(&mut store, root).1), expect_rows());
    }
    std::fs::remove_file(root.join("Package.swift")).unwrap();
    assert!(rows(&run(&mut store, root).1).is_empty());
    put(root, "Package.swift", PKG);
    assert_eq!(rows(&run(&mut store, root).1), expect_rows());

    // A structurally admitted but namesake source competes with the wrapper.
    put(root, "Sources/M/OtherArgument.swift", "struct Argument {}\n");
    assert_eq!(rows(&run(&mut store, root).1), expect_rows()[1..]);
    std::fs::remove_file(root.join("Sources/M/OtherArgument.swift")).unwrap();
    assert_eq!(rows(&run(&mut store, root).1), expect_rows());
}
#[test]
fn class_metatype_consumer_can_be_struct_and_compiler_owned_source_refuses() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root);
    put(root, "Sources/M/Model.swift", &MODEL.replace("final class", "struct"));
    let mut store = Store::memory().unwrap();
    assert_eq!(rows(&run(&mut store, root).1), expect_rows());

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
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let overlay = tempfile::tempdir().unwrap();
    for path in ["Package.swift", "Sources/M/Model.swift", "Sources/M/Pivot.swift"] {
        let artifact = overlay.path().join("overlay.scip");
        std::fs::write(&artifact, Artifact {
            docs: vec![Doc {
                path: path.into(), text: std::fs::read_to_string(root.join(path)).unwrap(), encoding: 1,
            }],
        }.encode_to_vec()).unwrap();
        let mut covered = Store::memory().unwrap();
        index(&mut covered, root, "r", &IndexOptions { scip: vec![artifact], ..Default::default() }).unwrap();
        assert!(rows(&covered.snapshot("r").unwrap().unwrap()).is_empty(), "{path}");
    }
}
#[test]
fn generic_wrapper_provider_cannot_use_shadowed_final_class_metatype() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root);
    // The local generic parameter Pivot shadows the ordinary admitted final
    // class Pivot. Any.Type deliberately accepts either metatype.
    put(root, "Sources/M/Via.swift", &VIA.replace("Pivot.Type", "Any.Type"));
    let mut store = Store::memory().unwrap();
    assert_eq!(rows(&run(&mut store, root).1), expect_rows());
    put(root, "Sources/M/Box.swift",
        "@propertyWrapper struct Box<Pivot> {\n @Via(through: Pivot.self) var wrappedValue: Int\n}\n");
    let (_, snapshot) = run(&mut store, root);
    assert_eq!(rows(&snapshot), expect_rows());
    let raw = raw_for(&store, "Sources/M/Box.swift");
    let owner = raw.nodes.iter().find(|n| n.name == "Box" && n.kind == "struct").unwrap();
    for (name, kind, column) in [("Via", "decorates", 1), ("Pivot", "references", 15)] {
        assert!(raw.references.iter().any(|r| r.from_node_id == owner.id
            && r.reference_name == name && r.reference_kind == kind
            && r.line == 2 && r.column == column && r.candidates.is_empty()
            && r.scip_symbol.is_none()));
    }
    // Argument<T> is still an eligible provider; all three unrelated exact
    // class-profile references, including Command's generic provider, survive.
    std::fs::remove_file(root.join("Sources/M/Box.swift")).unwrap();
    assert_eq!(rows(&run(&mut store, root).1), expect_rows());
}
#[test]
fn class_evidence_rechecks_named_inventory_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fixture(root);
    let mut store = Store::memory().unwrap();
    let (_, before) = run(&mut store, root);
    assert_eq!(rows(&before), expect_rows());
    // Change the already-scanned target after graph construction and immediately
    // before publication. No sleep or timing race is needed.
    let err = cg_indexer::index_with_provenance(
        &mut store, root, None, "r", &IndexOptions::default(),
        || {
            put(root, "Sources/M/Hidden.swift", "struct Argument {}\n");
            Ok(serde_json::json!({"origin":"worktree","immutable":false}))
        },
    ).unwrap_err();
    assert!(err.to_string().contains("SwiftPM class target authority changed before publication"), "{err}");
    assert_eq!(store.snapshot("r").unwrap().unwrap(), before);
    let (_, removed) = run(&mut store, root);
    assert!(rows(&removed).is_empty());
}
