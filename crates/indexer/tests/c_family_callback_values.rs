//! Source reference evidence for explicitly shared-header primitive function values.
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const CH: &str = include_str!("fixtures/c_family_declared_callbacks/c/callbacks.h");
const CI: &str = include_str!("fixtures/c_family_declared_callbacks/c/impl.c");
const CU: &str = include_str!("fixtures/c_family_declared_callbacks/c/use.c");
const CPPH: &str = include_str!("fixtures/c_family_declared_callbacks/cpp/callbacks.hpp");
const CPPI: &str = include_str!("fixtures/c_family_declared_callbacks/cpp/impl.cpp");
const CPPU: &str = include_str!("fixtures/c_family_declared_callbacks/cpp/use.cpp");
const BASIS: &str = "c-family-shared-header-callback-value";
fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn seed(root: &Path) {
    for (p, s) in [
        ("c/callbacks.h", CH),
        ("c/impl.c", CI),
        ("c/use.c", CU),
        ("cpp/callbacks.hpp", CPPH),
        ("cpp/impl.cpp", CPPI),
        ("cpp/use.cpp", CPPU),
    ] {
        put(root, p, s);
    }
}
fn snap(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn values(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .collect()
}
fn count(s: &Snapshot, file: &str) -> usize {
    let owner = format!("file:{file}");
    values(s).iter().filter(|e| e.source == owner).count()
}
fn assert_exact(st: &Store, s: &Snapshot, from: &str, to: &str, expected: &[(&str, u32, u32)]) {
    let raw = st.raw_cache("r").unwrap();
    let raw = &raw.iter().find(|(_, f)| f.path == from).unwrap().1;
    let published = s.files.iter().find(|f| f.path == from).unwrap();
    let provider = s.files.iter().find(|f| f.path == to).unwrap();
    let owner = format!("file:{from}");
    let refs = raw
        .references
        .iter()
        .filter(|r| r.reference_kind == "function_ref")
        .collect::<Vec<_>>();
    assert_eq!(refs.len(), expected.len());
    for &(name, line, col) in expected {
        let rs = refs
            .iter()
            .copied()
            .filter(|r| r.reference_name == name)
            .collect::<Vec<_>>();
        let [r] = rs.as_slice() else {
            panic!("missing unique raw {name}")
        };
        assert_eq!((&r.from_node_id, r.line, r.column), (&owner, line, col));
        assert!(r.candidates.is_empty());
        assert!(r.scip_symbol.is_none());
        let target = provider
            .nodes
            .iter()
            .find(|n| n.kind == "function" && n.name == name)
            .unwrap();
        let es = values(s)
            .into_iter()
            .filter(|e| e.source == owner && e.target == target.id)
            .collect::<Vec<_>>();
        let [edge] = es.as_slice() else {
            panic!("missing unique value {from} -> {to}:{name}")
        };
        assert_eq!(
            (
                edge.kind.as_str(),
                edge.line,
                edge.column,
                edge.provenance.as_str()
            ),
            ("references", Some(line), Some(col), "heuristic")
        );
        let key = format!("{:x}", Sha256::digest(serde_json::to_vec(*r).unwrap()));
        assert_eq!(
            edge.metadata,
            json!({"basis":BASIS,"fnRef":true,"refKey":key,"runtimeVerified":false})
        );
        assert!(
            !published.references.contains(*r),
            "only the published resolved raw record drains"
        );
        assert!(
            !s.files
                .iter()
                .flat_map(|f| &f.edges)
                .any(|e| e.kind == "calls" && e.target == target.id),
            "a value observation is not a call"
        );
    }
    assert_eq!(count(s, from), expected.len());
}
const ORIGINAL: &[(&str, u32, u32)] = &[("handle_alpha", 4, 4), ("handle_beta", 5, 14)];
#[test]
fn shared_header_callback_values_are_exact_dialect_bound_raw_values() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_eq!(values(&base).len(), 4);
    assert_exact(&st, &base, "c/use.c", "c/impl.c", ORIGINAL);
    assert_exact(&st, &base, "cpp/use.cpp", "cpp/impl.cpp", ORIGINAL);
    assert!(base.files.iter().all(|f| f.source.is_none()));
    assert_eq!(snap(&mut Store::memory().unwrap(), root), base);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
    let raw = st.raw_cache("r").unwrap();
    put(root, "spannercg.json", r#"{"valueReferences":false}"#);
    let disabled = snap(&mut st, root);
    assert!(values(&disabled).is_empty());
    for path in ["c/use.c", "cpp/use.cpp"] {
        let raw_refs = &raw
            .iter()
            .find(|(_, f)| f.path == path)
            .unwrap()
            .1
            .references;
        let f = disabled.files.iter().find(|f| f.path == path).unwrap();
        assert_eq!(
            f.references
                .iter()
                .filter(|r| r.reference_kind == "function_ref")
                .collect::<Vec<_>>(),
            raw_refs
                .iter()
                .filter(|r| r.reference_kind == "function_ref")
                .collect::<Vec<_>>()
        );
    }
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), base);
    for (p, body) in [("c/callbacks.h", CH), ("c/impl.c", CI), ("c/use.c", CU)] {
        put(root, p, &body.replace("handle_beta", "handle_other"));
    }
    let changed = snap(&mut st, root);
    assert_exact(
        &st,
        &changed,
        "c/use.c",
        "c/impl.c",
        &[("handle_alpha", 4, 4), ("handle_other", 5, 14)],
    );
    assert_exact(&st, &changed, "cpp/use.cpp", "cpp/impl.cpp", ORIGINAL);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), changed);
    seed(root);
    assert_eq!(snap(&mut st, root), base);
}
#[test]
fn shared_header_callback_values_refuse_wrong_typed_slot_or_initializer() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_eq!(values(&base).len(), 4);
    for bad in [
        CU.replace("void (*callbacks[2])(int)", "int (*callbacks[2])(int)"),
        CU.replace("[2]", "[3]"),
        CU.replace("(int) =", "(long) ="),
        CU.replace("&handle_beta", "&handle_alpha"),
        CU.replace("&handle_beta", "(void (*)(int)) handle_beta"),
        CU.replace(
            "void (*callbacks[2])(int)",
            "typedef void (*Callback)(int);\nCallback callbacks[2]",
        ),
        CU.replace("void (*callbacks[2])", "static void (*callbacks[2])"),
        CU.replace(
            "void (*callbacks[2])(int) = {",
            "#if 1\nvoid (*callbacks[2])(int) = {",
        )
        .replace("};\n", "};\n#endif\n"),
        CU.replace("&handle_beta", "0"),
    ] {
        assert_ne!(bad, CU);
        put(root, "c/use.c", &bad);
        let absent = snap(&mut st, root);
        assert_eq!(count(&absent, "c/use.c"), 0, "{bad}");
        assert_eq!(
            count(&absent, "cpp/use.cpp"),
            2,
            "unrelated dialect unchanged"
        );
        assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
        put(root, "c/use.c", CU);
        assert_eq!(snap(&mut st, root), base);
    }
}
#[test]
fn shared_header_callback_values_refuse_unproved_header_duplicate_and_scip() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed(&root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, &root);
    assert_eq!(values(&base).len(), 4);
    // Same compatible prototypes in a different literal header are not the
    // exact shared-header evidence, even though a C link can succeed.
    put(&root, "c/unrelated.h", CH);
    put(&root, "c/impl.c", &CI.replace("callbacks.h", "unrelated.h"));
    assert_eq!(count(&snap(&mut st, &root), "c/use.c"), 0);
    fs::remove_file(root.join("c/unrelated.h")).unwrap();
    seed(&root);
    assert_eq!(snap(&mut st, &root), base);
    for path in ["c/callbacks.h", "c/impl.c"] {
        put(&root, ".gitignore", &format!("{path}\n"));
        let absent = snap(&mut st, &root);
        assert_eq!(count(&absent, "c/use.c"), 0, "{path}");
        assert_eq!(count(&absent, "cpp/use.cpp"), 2);
        fs::remove_file(root.join(".gitignore")).unwrap();
        assert_eq!(snap(&mut st, &root), base);
    }
    put(
        &root,
        "c/duplicate.c",
        "static void handle_alpha(int v){(void)v;}\nvoid use_other(void){handle_alpha(0);}\n",
    );
    let dup = snap(&mut st, &root);
    assert_eq!(count(&dup, "c/use.c"), 1);
    assert_exact(&st, &dup, "cpp/use.cpp", "cpp/impl.cpp", ORIGINAL);
    fs::remove_file(root.join("c/duplicate.c")).unwrap();
    assert_eq!(snap(&mut st, &root), base);
    // Known explicit TU configuration never inherits this default-scope proof.
    let cfg = json!([{"directory":root,"file":"c/use.c","arguments":["cc","-c","c/use.c"]}]);
    put(&root, "compile_commands.json", &cfg.to_string());
    assert_eq!(count(&snap(&mut st, &root), "c/use.c"), 0);
    fs::remove_file(root.join("compile_commands.json")).unwrap();
    assert_eq!(snap(&mut st, &root), base);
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
    struct Scip {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let artifact = t.path().join("synthetic.scip");
    for (path, body) in [("c/callbacks.h", CH), ("c/impl.c", CI), ("c/use.c", CU)] {
        let mut st = Store::memory().unwrap();
        assert_eq!(values(&snap(&mut st, &root)).len(), 4);
        fs::write(
            &artifact,
            Scip {
                docs: vec![Doc {
                    path: path.into(),
                    text: body.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                scip: vec![artifact.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        let absent = st.snapshot("r").unwrap().unwrap();
        assert_eq!(count(&absent, "c/use.c"), 0, "{path}");
        assert_eq!(count(&absent, "cpp/use.cpp"), 2);
    }
}
