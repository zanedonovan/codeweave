use super::{put, run};
use cg_core::{Snapshot, Store};
use prost::Message;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

const CONTRACT: &str = "public interface Port {\n String read();\n void stop();\n}\n";
const IMPL:&str="public final class Driver implements Port {\n @Override public String read(){return \"one\";}\n public void stop(){}\n}\n";
fn candidates(s: &Snapshot) -> BTreeSet<(String, String)> {
    let ids: BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.as_str(), format!("{}:{}", f.path, n.name)))
        })
        .collect();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["evidence"] == "declared-direct-implements")
        .map(|e| {
            assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
            assert_eq!(e.metadata["runtimeVerified"], false);
            (
                ids[e.source.as_str()].clone(),
                ids[e.target.as_str()].clone(),
            )
        })
        .collect()
}
#[test]
fn named_interface_rebinds_only_to_complete_direct_unambiguous_declarations() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut st = Store::memory().unwrap();
    put(d, "Port.java", CONTRACT);
    put(d, "Driver.java", IMPL);
    put(
        d,
        "outside/Foreign.java",
        &IMPL.replace("Driver", "Foreign"),
    );
    let expected = BTreeSet::from([
        ("Port.java:read".into(), "Driver.java:read".into()),
        ("Port.java:stop".into(), "Driver.java:stop".into()),
    ]);
    assert_eq!(candidates(&run(&mut st, d)), expected);
    for source in [
        IMPL.replace(" implements Port", ""),
        IMPL.replace("public void stop(){}", ""),
        IMPL.replace("public String read()", "public Object read()"),
        IMPL.replace("public void stop()", "private void stop()"),
        IMPL.replace("public void stop()", "public static void stop()"),
        IMPL.replace(
            "public void stop(){}",
            "public void stop(){} public void stop(int unused){}",
        ),
        IMPL.replace("implements Port", "implements missing.Port"),
        IMPL.replace("String read()", "String read()[]"),
        IMPL.replace("Driver implements", "Driver<Port> implements"),
    ] {
        put(d, "Driver.java", &source);
        assert!(candidates(&run(&mut st, d)).is_empty(), "{source}");
    }
    put(d, "Driver.java", IMPL);
    put(d, "Other.java", "interface Port { String read(); }");
    assert!(candidates(&run(&mut st, d)).is_empty());
    fs::remove_file(d.join("Other.java")).unwrap();
    assert_eq!(candidates(&run(&mut st, d)), expected);
    fs::remove_file(d.join("Driver.java")).unwrap();
    assert!(candidates(&run(&mut st, d)).is_empty());
}
#[test]
fn package_and_build_source_set_scope_precede_same_short_names() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let mut st = Store::memory().unwrap();
    put(d, "pom.xml", "<project/>");
    let ip = "src/main/java/api/Port.java";
    let p = "src/main/java/db/Driver.java";
    let actual = IMPL.replace("String read()", "java.lang.String read()");
    put(
        d,
        ip,
        &format!(
            "package api;\n{}",
            CONTRACT.replace("String read()", "java.lang.String read()")
        ),
    );
    put(d, p, &format!("package db;\nimport api.Port;\n{actual}"));
    put(
        d,
        "src/test/java/shadow/Decoy.java",
        &format!(
            "package shadow;\nimport api.Port;\n{}",
            actual.replace("Driver", "Decoy")
        ),
    );
    put(d, "nested/build.gradle", "");
    put(
        d,
        "nested/Other.java",
        &format!(
            "package db;\nimport api.Port;\n{}",
            actual.replace("Driver", "Other")
        ),
    );
    let expected = BTreeSet::from([
        (format!("{ip}:read"), format!("{p}:read")),
        (format!("{ip}:stop"), format!("{p}:stop")),
    ]);
    assert_eq!(candidates(&run(&mut st, d)), expected);
    put(d, p, &format!("package db;\nimport api.*;\n{actual}"));
    assert!(candidates(&run(&mut st, d)).is_empty());
}
#[test]
fn neither_end_of_a_scip_document_is_a_heuristic_virtual_candidate() {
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
    struct Index {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    for (path, text) in [("Port.java", CONTRACT), ("Driver.java", IMPL)] {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("repo");
        fs::create_dir(&root).unwrap();
        put(&root, "Port.java", CONTRACT);
        put(&root, "Driver.java", IMPL);
        let mut st = Store::memory().unwrap();
        assert_eq!(candidates(&run(&mut st, &root)).len(), 2);
        let artifact = tmp.path().join("synthetic.scip");
        fs::write(
            &artifact,
            Index {
                docs: vec![Doc {
                    path: path.into(),
                    text: text.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        cg_indexer::index(
            &mut st,
            &root,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            candidates(&st.snapshot("fixture").unwrap().unwrap()).is_empty(),
            "{path}"
        );
    }
}
