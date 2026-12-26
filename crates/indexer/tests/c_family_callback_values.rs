//! Source reference evidence for explicitly shared-header primitive function values.
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{IndexOptions, index};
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
            "typedef void (*Callback)(int);\ntypedef Callback Alias;\nAlias callbacks[2]",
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

const TABLE_H: &str = include_str!("fixtures/c_family_declared_callbacks/c_table/callbacks.h");
const TABLE_IMPL: &str = include_str!("fixtures/c_family_declared_callbacks/c_table/impl.c");
const TABLE_USE: &str = include_str!("fixtures/c_family_declared_callbacks/c_table/use.c");
const TABLE_SITES: &[(&str, u32, u32)] = &[("handle_get", 4, 13), ("handle_set", 5, 23)];

fn seed_table(root: &Path) {
    for (p, body) in [
        ("callbacks.h", TABLE_H),
        ("impl.c", TABLE_IMPL),
        ("use.c", TABLE_USE),
    ] {
        put(root, p, body);
    }
}

#[test]
fn c_struct_table_values_preserve_exact_raw_identity_and_revision() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed_table(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base, "use.c", "impl.c", TABLE_SITES);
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
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    let file = disabled.files.iter().find(|f| f.path == "use.c").unwrap();
    let raw_file = &raw.iter().find(|(_, f)| f.path == "use.c").unwrap().1;
    assert_eq!(
        file.references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>(),
        raw_file
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>()
    );
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), base);

    for (path, body) in [
        ("callbacks.h", TABLE_H),
        ("impl.c", TABLE_IMPL),
        ("use.c", TABLE_USE),
    ] {
        put(root, path, &body.replace("handle_set", "handle_new"));
    }
    let changed = snap(&mut st, root);
    assert_exact(
        &st,
        &changed,
        "use.c",
        "impl.c",
        &[("handle_get", 4, 13), ("handle_new", 5, 23)],
    );
    assert_eq!(snap(&mut Store::memory().unwrap(), root), changed);
    seed_table(root);
    assert_eq!(snap(&mut st, root), base);
}

#[test]
fn c_struct_table_values_refuse_unproved_layout_and_initializer() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed_table(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_eq!(count(&base, "use.c"), 2);
    for bad in [
        TABLE_USE.replace("void (*proc)(int)", "int (*proc)(int)"),
        TABLE_USE.replace("void (*proc)(int)", "void (*proc)(long)"),
        TABLE_USE.replace(
            "const char *name; void (*proc)(int);",
            "void (*proc)(int); const char *name;",
        ),
        TABLE_USE.replace("const char *name;", "const char *name; int flags;"),
        TABLE_USE.replace("const char *name", "char *name"),
        TABLE_USE.replace("table[2]", "table[3]"),
        TABLE_USE.replace("table[2]", "table[1+1]"),
        TABLE_USE
            .replace("table[2]", "handle_get[2]")
            .replace("table[0]", "handle_get[0]"),
        TABLE_USE.replace("static struct command", "struct command"),
        TABLE_USE.replace("static struct command", "static struct another"),
        TABLE_USE.replace("&handle_set", "&handle_get"),
        TABLE_USE.replace("&handle_set", "(void (*)(int)) handle_set"),
        TABLE_USE.replace("&handle_set", "0"),
        TABLE_USE.replace(
            "{ \"get\", handle_get }",
            "{ .name = \"get\", .proc = handle_get }",
        ),
        TABLE_USE.replace("\"get\"", "\"g\" \"et\""),
        TABLE_USE
            .replace(
                "static struct command table[2] = {",
                "#if 1\nstatic struct command table[2] = {",
            )
            .replace("};\nint main", "};\n#endif\nint main"),
    ] {
        assert_ne!(bad, TABLE_USE);
        put(root, "use.c", &bad);
        let absent = snap(&mut st, root);
        assert_eq!(count(&absent, "use.c"), 0, "{bad}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), absent);
        put(root, "use.c", TABLE_USE);
        assert_eq!(snap(&mut st, root), base);
    }
    let cpp = t.path().join("cpp-only");
    put(&cpp, "callbacks.hpp", TABLE_H);
    put(
        &cpp,
        "impl.cpp",
        &TABLE_IMPL.replace("callbacks.h", "callbacks.hpp"),
    );
    put(
        &cpp,
        "use.cpp",
        &TABLE_USE.replace("callbacks.h", "callbacks.hpp"),
    );
    let mut cpp_store = Store::memory().unwrap();
    let outside = snap(&mut cpp_store, &cpp);
    assert_exact(&cpp_store, &outside, "use.cpp", "impl.cpp", TABLE_SITES);
}

#[test]
fn c_struct_table_values_refuse_unproved_shared_header_ambiguity_and_scip() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed_table(&root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, &root);
    assert_eq!(count(&base, "use.c"), 2);
    put(
        &root,
        "use.c",
        &TABLE_USE.replace("#include \"callbacks.h\"\n", ""),
    );
    assert_eq!(count(&snap(&mut st, &root), "use.c"), 0);
    seed_table(&root);
    put(&root, "other.h", TABLE_H);
    put(&root, "use.c", &TABLE_USE.replace("callbacks.h", "other.h"));
    assert_eq!(count(&snap(&mut st, &root), "use.c"), 0);
    fs::remove_file(root.join("other.h")).unwrap();
    seed_table(&root);
    assert_eq!(snap(&mut st, &root), base);
    for path in ["callbacks.h", "impl.c"] {
        put(&root, ".gitignore", &format!("{path}\n"));
        assert_eq!(count(&snap(&mut st, &root), "use.c"), 0);
        fs::remove_file(root.join(".gitignore")).unwrap();
        assert_eq!(snap(&mut st, &root), base);
    }
    put(
        &root,
        "duplicate.c",
        "void handle_get(int v) { (void)v; }\n",
    );
    let ambiguous = snap(&mut st, &root);
    assert_eq!(count(&ambiguous, "use.c"), 1);
    let target = ambiguous
        .files
        .iter()
        .find(|f| f.path == "impl.c")
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.name == "handle_set" && n.kind == "function")
        .unwrap();
    let remaining = values(&ambiguous);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].target, target.id);
    let published = ambiguous.files.iter().find(|f| f.path == "use.c").unwrap();
    assert!(
        published
            .references
            .iter()
            .any(|r| r.reference_kind == "function_ref" && r.reference_name == "handle_get")
    );
    fs::remove_file(root.join("duplicate.c")).unwrap();
    assert_eq!(snap(&mut st, &root), base);
    put(
        &root,
        "compile_commands.json",
        &json!([{"directory":root,"file":"use.c","arguments":["cc","-c","use.c"]}]).to_string(),
    );
    assert_eq!(count(&snap(&mut st, &root), "use.c"), 0);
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
    for (path, body) in [
        ("callbacks.h", TABLE_H),
        ("impl.c", TABLE_IMPL),
        ("use.c", TABLE_USE),
    ] {
        let mut st = Store::memory().unwrap();
        assert_eq!(count(&snap(&mut st, &root), "use.c"), 2);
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
        assert_eq!(
            count(&st.snapshot("r").unwrap().unwrap(), "use.c"),
            0,
            "{path}"
        );
    }
}

fn seed_cpp_table(root: &Path) {
    put(root, "callbacks.hpp", TABLE_H);
    put(
        root,
        "impl.cpp",
        &TABLE_IMPL.replace("callbacks.h", "callbacks.hpp"),
    );
    put(
        root,
        "use.cpp",
        &TABLE_USE.replace("callbacks.h", "callbacks.hpp"),
    );
}

#[test]
fn cpp_explicit_aggregate_table_values_preserve_raw_identity_and_revision() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed_cpp_table(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base, "use.cpp", "impl.cpp", TABLE_SITES);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), base);
    assert!(
        !index(&mut st, root, "r", &Default::default())
            .unwrap()
            .published
    );
    let raw = st.raw_cache("r").unwrap();
    put(root, "spannercg.json", r#"{"valueReferences":false}"#);
    let disabled = snap(&mut st, root);
    assert_eq!(count(&disabled, "use.cpp"), 0);
    assert_eq!(st.raw_cache("r").unwrap(), raw);
    let source = &raw.iter().find(|(_, f)| f.path == "use.cpp").unwrap().1;
    let published = disabled.files.iter().find(|f| f.path == "use.cpp").unwrap();
    assert_eq!(
        published
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>(),
        source
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>()
    );
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut st, root), base);
    for (p, body) in [
        ("callbacks.hpp", TABLE_H.to_owned()),
        (
            "impl.cpp",
            TABLE_IMPL.replace("callbacks.h", "callbacks.hpp"),
        ),
        ("use.cpp", TABLE_USE.replace("callbacks.h", "callbacks.hpp")),
    ] {
        put(root, p, &body.replace("handle_set", "handle_new"));
    }
    let renamed = snap(&mut st, root);
    assert_exact(
        &st,
        &renamed,
        "use.cpp",
        "impl.cpp",
        &[("handle_get", 4, 13), ("handle_new", 5, 23)],
    );
    assert_eq!(snap(&mut Store::memory().unwrap(), root), renamed);
    seed_cpp_table(root);
    assert_eq!(snap(&mut st, root), base);
}

#[test]
fn cpp_explicit_table_rejects_noncanonical_aggregate_and_ambiguous_authority() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed_cpp_table(root);
    let mut st = Store::memory().unwrap();
    let base = snap(&mut st, root);
    assert_exact(&st, &base, "use.cpp", "impl.cpp", TABLE_SITES);
    let body = TABLE_USE.replace("callbacks.h", "callbacks.hpp");
    for bad in [
        body.replace("const char *name;", "const char *name = nullptr;"),
        body.replace("struct command {", "struct command { public:"),
        body.replace("void (*proc)(int);", "void (*proc)(int); void extra() {}"),
        body.replace("void (*proc)(int);", "void (*proc)(int); int flags;")
            .replace("handle_get }", "handle_get, 0 }")
            .replace("&handle_set }", "&handle_set, 1 }"),
        body.replace(
            "struct command {",
            "struct base {}; struct command : base {",
        ),
        body.replace(
            "static struct command table",
            "static volatile command table",
        ),
        body.replace("table[2]", "table[3]"),
        body.replace("&handle_set", "&handle_get"),
        body.replace("&handle_set", "nullptr"),
        body.replace("struct command {", "struct alignas(16) command {"),
        body.replace("struct command {", "#pragma pack(push,1)\nstruct command {")
            .replace("};\nstatic", "};\n#pragma pack(pop)\nstatic"),
    ] {
        put(root, "use.cpp", &bad);
        let blocked = snap(&mut st, root);
        assert_eq!(count(&blocked, "use.cpp"), 0, "{bad}");
        assert_eq!(snap(&mut Store::memory().unwrap(), root), blocked);
        put(root, "use.cpp", &body);
        assert_eq!(snap(&mut st, root), base);
    }
    put(root, "alternate.hpp", TABLE_H);
    put(
        root,
        "use.cpp",
        &body.replace("callbacks.hpp", "alternate.hpp"),
    );
    assert_eq!(count(&snap(&mut st, root), "use.cpp"), 0);
    fs::remove_file(root.join("alternate.hpp")).unwrap();
    put(root, "use.cpp", &body);
    assert_eq!(snap(&mut st, root), base);
    put(
        root,
        "decoy.cpp",
        "static void handle_get(int v) { (void)v; }\nstatic void handle_set(int v) { (void)v; }\n",
    );
    assert_eq!(count(&snap(&mut st, root), "use.cpp"), 0);
    fs::remove_file(root.join("decoy.cpp")).unwrap();
    assert_eq!(snap(&mut st, root), base);
    // An overload is not resolved by contextual function-pointer typing.
    put(
        root,
        "callbacks.hpp",
        &format!("{TABLE_H}void handle_get(double);\n"),
    );
    assert_eq!(count(&snap(&mut st, root), "use.cpp"), 0);
    seed_cpp_table(root);
    assert_eq!(snap(&mut st, root), base);
    for p in ["callbacks.hpp", "impl.cpp"] {
        put(root, ".gitignore", &format!("{p}\n"));
        assert_eq!(count(&snap(&mut st, root), "use.cpp"), 0);
        fs::remove_file(root.join(".gitignore")).unwrap();
        assert_eq!(snap(&mut st, root), base);
    }
}

#[test]
fn cpp_aggregate_niladic_prototype_is_not_unspecified_c_function_type() {
    let t = tempfile::tempdir().unwrap();
    let cpp = t.path().join("cpp");
    let c = t.path().join("c");
    fs::create_dir_all(&cpp).unwrap();
    fs::create_dir_all(&c).unwrap();
    let h = TABLE_H.replace("int value", "");
    let imp = TABLE_IMPL
        .replace("int value", "")
        .replace("(void)value;", "");
    let use_ = TABLE_USE.replace("(*proc)(int)", "(*proc)()");
    put(&cpp, "callbacks.hpp", &h);
    put(
        &cpp,
        "impl.cpp",
        &imp.replace("callbacks.h", "callbacks.hpp"),
    );
    put(
        &cpp,
        "use.cpp",
        &use_.replace("callbacks.h", "callbacks.hpp"),
    );
    let mut st = Store::memory().unwrap();
    let positive = snap(&mut st, &cpp);
    assert_exact(&st, &positive, "use.cpp", "impl.cpp", TABLE_SITES);
    put(&c, "callbacks.h", &h);
    put(&c, "impl.c", &imp);
    put(&c, "use.c", &use_);
    assert_eq!(count(&snap(&mut Store::memory().unwrap(), &c), "use.c"), 0);
}

#[test]
fn cpp_explicit_aggregate_table_abstains_under_compiler_authority() {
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
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed_cpp_table(&root);
    let mut store = Store::memory().unwrap();
    let base = snap(&mut store, &root);
    assert_exact(&store, &base, "use.cpp", "impl.cpp", TABLE_SITES);
    put(
        &root,
        "compile_commands.json",
        &json!([{"directory":root,"file":"use.cpp","arguments":["g++","-c","use.cpp"]}])
            .to_string(),
    );
    assert_eq!(count(&snap(&mut store, &root), "use.cpp"), 0);
    fs::remove_file(root.join("compile_commands.json")).unwrap();
    assert_eq!(snap(&mut store, &root), base);
    for p in ["callbacks.hpp", "impl.cpp", "use.cpp"] {
        let artifact = t.path().join("synthetic.scip");
        fs::write(
            &artifact,
            Scip {
                docs: vec![Doc {
                    path: p.into(),
                    text: fs::read_to_string(root.join(p)).unwrap(),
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
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(count(&st.snapshot("r").unwrap().unwrap(), "use.cpp"), 0);
    }
}

#[test]
fn c_family_read_only_and_cpp_implicit_local_tag_tables_preserve_values() {
    let t = tempfile::tempdir().unwrap();
    let c = t.path().join("c");
    let cpp = t.path().join("cpp");
    seed_table(&c);
    seed_cpp_table(&cpp);
    let mut store = Store::memory().unwrap();
    let cbase = snap(&mut store, &c);
    assert_exact(&store, &cbase, "use.c", "impl.c", TABLE_SITES);
    for declaration in [
        "static const struct command table",
        "static struct command const table",
    ] {
        put(
            &c,
            "use.c",
            &TABLE_USE.replace("static struct command table", declaration),
        );
        let current = snap(&mut store, &c);
        assert_exact(&store, &current, "use.c", "impl.c", TABLE_SITES);
        assert_eq!(current, snap(&mut Store::memory().unwrap(), &c));
    }
    seed_table(&c);
    assert_eq!(snap(&mut store, &c), cbase);
    let mut store = Store::memory().unwrap();
    let cppbase = snap(&mut store, &cpp);
    assert_exact(&store, &cppbase, "use.cpp", "impl.cpp", TABLE_SITES);
    let body = TABLE_USE.replace("callbacks.h", "callbacks.hpp");
    for declaration in [
        "static const struct command table",
        "static struct command const table",
        "static command table",
        "static const command table",
        "static command const table",
    ] {
        put(
            &cpp,
            "use.cpp",
            &body.replace("static struct command table", declaration),
        );
        let current = snap(&mut store, &cpp);
        assert_exact(&store, &current, "use.cpp", "impl.cpp", TABLE_SITES);
        assert_eq!(current, snap(&mut Store::memory().unwrap(), &cpp));
        assert!(
            !index(&mut store, &cpp, "r", &Default::default())
                .unwrap()
                .published
        );
    }
    seed_cpp_table(&cpp);
    assert_eq!(snap(&mut store, &cpp), cppbase);
}
#[test]
fn cpp_implicit_tag_with_header_name_hiding_abstains_without_changing_explicit_tag() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed_cpp_table(root);
    let body = TABLE_USE.replace("callbacks.h", "callbacks.hpp");
    let mut store = Store::memory().unwrap();
    let base = snap(&mut store, root);
    assert_exact(&store, &base, "use.cpp", "impl.cpp", TABLE_SITES);
    // An ordinary function in the exact header can hide the injected class
    // name. Explicit struct spelling remains unambiguous in this profile.
    put(
        root,
        "callbacks.hpp",
        &format!("{TABLE_H}void command();\n"),
    );
    let explicit = snap(&mut store, root);
    assert_exact(&store, &explicit, "use.cpp", "impl.cpp", TABLE_SITES);
    put(
        root,
        "use.cpp",
        &body.replace("static struct command table", "static const command table"),
    );
    let hidden = snap(&mut store, root);
    assert_eq!(count(&hidden, "use.cpp"), 0);
    let raw = store.raw_cache("r").unwrap();
    let raw = &raw.iter().find(|(_, f)| f.path == "use.cpp").unwrap().1;
    let published = hidden.files.iter().find(|f| f.path == "use.cpp").unwrap();
    assert_eq!(
        published
            .references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>(),
        raw.references
            .iter()
            .filter(|r| r.reference_kind == "function_ref")
            .collect::<Vec<_>>()
    );
    assert_eq!(snap(&mut Store::memory().unwrap(), root), hidden);
    put(root, "use.cpp", &body);
    assert_eq!(snap(&mut store, root), explicit);
    seed_cpp_table(root);
    assert_eq!(snap(&mut store, root), base);
}
#[test]
fn table_qualifiers_and_type_aliases_outside_exact_local_profile_abstain() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed_cpp_table(root);
    let body = TABLE_USE.replace("callbacks.h", "callbacks.hpp");
    let mut store = Store::memory().unwrap();
    let base = snap(&mut store, root);
    for source in [
        body.replace(
            "static struct command table",
            "static volatile struct command table",
        ),
        body.replace(
            "static struct command table",
            "static const volatile command table",
        ),
        body.replace(
            "static struct command table",
            "static const const command table",
        ),
        body.replace("static struct command table", "static const other table"),
        body.replace(
            "static struct command table",
            "using alias = command;\nstatic const alias table",
        ),
        body.replace(
            "static struct command table",
            "struct command;\nstatic const command table",
        ),
    ] {
        put(root, "use.cpp", &source);
        assert_eq!(count(&snap(&mut store, root), "use.cpp"), 0, "{source}");
        put(root, "use.cpp", &body);
        assert_eq!(snap(&mut store, root), base);
    }
    let c = t.path().join("c");
    seed_table(&c);
    let mut store = Store::memory().unwrap();
    let cbase = snap(&mut store, &c);
    put(
        &c,
        "use.c",
        &TABLE_USE.replace("static struct command table", "static const command table"),
    );
    assert_eq!(count(&snap(&mut store, &c), "use.c"), 0);
    seed_table(&c);
    assert_eq!(snap(&mut store, &c), cbase);
}

#[test]
fn inferred_direct_array_extents_preserve_raw_authority_and_convergence() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let mut store = Store::memory().unwrap();
    let explicit = snap(&mut store, root);
    for (path, body) in [("c/use.c", CU), ("cpp/use.cpp", CPPU)] {
        put(root, path, &body.replace("[2]", "[]"));
    }
    let inferred = snap(&mut store, root);
    assert_exact(&store, &inferred, "c/use.c", "c/impl.c", ORIGINAL);
    assert_exact(&store, &inferred, "cpp/use.cpp", "cpp/impl.cpp", ORIGINAL);
    assert_eq!(snap(&mut Store::memory().unwrap(), root), inferred);
    assert!(
        !index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    let raw = store.raw_cache("r").unwrap();
    put(root, "spannercg.json", r#"{"valueReferences":false}"#);
    assert!(values(&snap(&mut store, root)).is_empty());
    assert_eq!(store.raw_cache("r").unwrap(), raw);
    fs::remove_file(root.join("spannercg.json")).unwrap();
    assert_eq!(snap(&mut store, root), inferred);
    for bad in [
        CU.replace("[2]", "[1+1]"),
        CU.replace("[2]", "[]").replace("&handle_beta", "0"),
        CU.replace("[2]", "[]")
            .replace("&handle_beta", "&handle_alpha"),
        CU.replace("[2]", "[]")
            .replace("handle_alpha,", "[0] = handle_alpha,"),
        CU.replace("[2]", "[]")
            .replace("&handle_beta", "(void (*)(int)) handle_beta"),
    ] {
        put(root, "c/use.c", &bad);
        let rejected = snap(&mut store, root);
        assert_eq!(count(&rejected, "c/use.c"), 0, "{bad}");
        assert_eq!(count(&rejected, "cpp/use.cpp"), 2);
        assert_eq!(snap(&mut Store::memory().unwrap(), root), rejected);
    }
    seed(root);
    assert_eq!(snap(&mut store, root), explicit);
}

#[test]
fn inferred_registration_table_extents_preserve_qualified_profiles() {
    let t = tempfile::tempdir().unwrap();
    for (dialect, ext, imp, body) in [
        ("c", "c", "impl.c", TABLE_USE.to_owned()),
        (
            "cpp",
            "cpp",
            "impl.cpp",
            TABLE_USE.replace("callbacks.h", "callbacks.hpp"),
        ),
    ] {
        let root = t.path().join(dialect);
        if dialect == "c" {
            seed_table(&root);
        } else {
            seed_cpp_table(&root);
        }
        let mut store = Store::memory().unwrap();
        let explicit = snap(&mut store, &root);
        let path = format!("use.{ext}");
        let mut supported = vec![body.replace("table[2]", "table[]")];
        if dialect == "cpp" {
            supported.push(supported[0].replace("static struct command", "static const command"));
        } else {
            supported
                .push(supported[0].replace("static struct command", "static const struct command"));
        }
        for inferred in &supported {
            put(&root, &path, inferred);
            let graph = snap(&mut store, &root);
            assert_exact(&store, &graph, &path, imp, TABLE_SITES);
            assert_eq!(snap(&mut Store::memory().unwrap(), &root), graph);
            assert!(
                !index(&mut store, &root, "r", &Default::default())
                    .unwrap()
                    .published
            );
        }
        for bad in [
            supported[0].replace("&handle_set", "0"),
            supported[0].replace("&handle_set", "&handle_get"),
            supported[0].replace(
                "{ \"get\", handle_get }",
                "{ .name = \"get\", .proc = handle_get }",
            ),
        ] {
            put(&root, &path, &bad);
            assert_eq!(count(&snap(&mut store, &root), &path), 0, "{bad}");
        }
        put(&root, &path, &body);
        assert_eq!(snap(&mut store, &root), explicit);
    }
}

#[test]
fn inferred_array_extent_is_bounded_even_for_distinct_valid_values() {
    use std::fmt::Write as _;
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let mut header = String::new();
    let mut implementation = String::from("#include \"callbacks.h\"\n");
    for i in 0..33 {
        writeln!(header, "void handle_{i}(int value);").unwrap();
        writeln!(
            implementation,
            "void handle_{i}(int value) {{ (void)value; }}"
        )
        .unwrap();
    }
    put(root, "callbacks.h", &header);
    put(root, "impl.c", &implementation);
    let mut store = Store::memory().unwrap();
    for count_ in [1, 32, 33] {
        let mut source = String::from("#include \"callbacks.h\"\nvoid (*callbacks[])(int) = {\n");
        for i in 0..count_ {
            writeln!(source, "    &handle_{i},").unwrap();
        }
        source.push_str("};\n");
        put(root, "use.c", &source);
        assert_eq!(
            count(&snap(&mut store, root), "use.c"),
            if count_ <= 32 { count_ } else { 0 }
        );
    }
}

fn alias_array(body: &str) -> String {
    body.replace(
        "void (*callbacks[2])(int)",
        "typedef void (*Callback)(int);\nCallback callbacks[2]",
    )
}
fn alias_table(body: &str) -> String {
    body.replace(
        "struct command { const char *name; void (*proc)(int); };",
        "typedef void (*Callback)(int);\nstruct command { const char *name; Callback proc; };",
    )
    .replace(
        "static struct command table[2]",
        "static const struct command table[]",
    )
}
const ALIAS_ARRAY_SITES: &[(&str, u32, u32)] = &[("handle_alpha", 5, 4), ("handle_beta", 6, 14)];
const ALIAS_TABLE_SITES: &[(&str, u32, u32)] = &[("handle_get", 5, 13), ("handle_set", 6, 23)];

#[test]
fn local_callback_typedefs_preserve_exact_values_and_revision() {
    let t = tempfile::tempdir().unwrap();
    for (ext, header, h, provider, direct, alias, sites) in [
        (
            "c",
            "callbacks.h",
            CH,
            CI,
            CU.to_owned(),
            alias_array(CU),
            ALIAS_ARRAY_SITES,
        ),
        (
            "cpp",
            "callbacks.hpp",
            CPPH,
            CPPI,
            CPPU.to_owned(),
            alias_array(CPPU),
            ALIAS_ARRAY_SITES,
        ),
        (
            "c",
            "callbacks.h",
            TABLE_H,
            TABLE_IMPL,
            TABLE_USE.to_owned(),
            alias_table(TABLE_USE),
            ALIAS_TABLE_SITES,
        ),
        (
            "cpp",
            "callbacks.hpp",
            TABLE_H,
            &TABLE_IMPL.replace("callbacks.h", "callbacks.hpp"),
            TABLE_USE.replace("callbacks.h", "callbacks.hpp"),
            alias_table(&TABLE_USE.replace("callbacks.h", "callbacks.hpp")),
            ALIAS_TABLE_SITES,
        ),
    ] {
        let root = tempfile::tempdir_in(t.path()).unwrap();
        let root = root.path();
        let usage = format!("use.{ext}");
        let imp = format!("impl.{ext}");
        put(root, header, h);
        put(root, &imp, provider);
        put(root, &usage, &direct);
        let mut st = Store::memory().unwrap();
        let before = snap(&mut st, root);
        assert_eq!(count(&before, &usage), 2);
        put(root, &usage, &alias);
        let base = snap(&mut st, root);
        assert_exact(&st, &base, &usage, &imp, sites);
        assert_eq!(snap(&mut Store::memory().unwrap(), root), base);
        assert!(
            !index(&mut st, root, "r", &Default::default())
                .unwrap()
                .published
        );
        let raw = st.raw_cache("r").unwrap();
        put(root, "spannercg.json", r#"{"valueReferences":false}"#);
        let disabled = snap(&mut st, root);
        assert_eq!(count(&disabled, &usage), 0);
        assert_eq!(st.raw_cache("r").unwrap(), raw);
        let published = disabled.files.iter().find(|f| f.path == usage).unwrap();
        let original = &raw.iter().find(|(_, f)| f.path == usage).unwrap().1;
        assert_eq!(
            published
                .references
                .iter()
                .filter(|r| r.reference_kind == "function_ref")
                .collect::<Vec<_>>(),
            original
                .references
                .iter()
                .filter(|r| r.reference_kind == "function_ref")
                .collect::<Vec<_>>()
        );
        fs::remove_file(root.join("spannercg.json")).unwrap();
        assert_eq!(snap(&mut st, root), base);
        let (old, line, col) = sites[1];
        for (path, body) in [(header, h), (&imp, provider), (&usage, alias.as_str())] {
            put(root, path, &body.replace(old, "handle_new"));
        }
        let changed = snap(&mut st, root);
        assert_exact(
            &st,
            &changed,
            &usage,
            &imp,
            &[sites[0], ("handle_new", line, col)],
        );
        assert_eq!(snap(&mut Store::memory().unwrap(), root), changed);
        put(root, header, h);
        put(root, &imp, provider);
        put(root, &usage, &alias);
        assert_eq!(snap(&mut st, root), base);
        put(root, &usage, &direct);
        assert_eq!(snap(&mut st, root), before);
    }
}

#[test]
fn local_callback_typedefs_abstain_without_exact_alias_and_header_authority() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    seed(root);
    let alias = alias_array(CU);
    put(root, "c/use.c", &alias);
    let mut store = Store::memory().unwrap();
    let base = snap(&mut store, root);
    assert_exact(&store, &base, "c/use.c", "c/impl.c", ALIAS_ARRAY_SITES);
    for bad in [
        alias.replace(
            "typedef void (*Callback)(int)",
            "typedef int (*Callback)(int)",
        ),
        alias.replace(
            "typedef void (*Callback)(int)",
            "typedef void (*Callback)(long)",
        ),
        alias.replace(
            "typedef void (*Callback)(int)",
            "typedef void (* const Callback)(int)",
        ),
        alias.replace(
            "Callback callbacks",
            "typedef Callback Alias;\nAlias callbacks",
        ),
        alias.replace("Callback callbacks", "int sentinel;\nCallback callbacks"),
        alias.replace("Callback callbacks", "Other callbacks"),
        alias.replace("Callback callbacks", "Callback *callbacks"),
        alias.replace("[2]", "[3]"),
        alias.replace("&handle_beta", "&handle_alpha"),
        alias.replace("&handle_beta", "(Callback) handle_beta"),
        alias
            .replace("Callback callbacks", "#if 1\nCallback callbacks")
            .replace("};\n", "};\n#endif\n"),
    ] {
        put(root, "c/use.c", &bad);
        let absent = snap(&mut store, root);
        assert_eq!(count(&absent, "c/use.c"), 0, "{bad}");
        assert_exact(&store, &absent, "cpp/use.cpp", "cpp/impl.cpp", ORIGINAL);
        put(root, "c/use.c", &alias);
        assert_eq!(snap(&mut store, root), base);
    }
    put(root, "c/other.h", CH);
    put(root, "c/impl.c", &CI.replace("callbacks.h", "other.h"));
    assert_eq!(count(&snap(&mut store, root), "c/use.c"), 0);
    fs::remove_file(root.join("c/other.h")).unwrap();
    put(root, "c/impl.c", CI);
    assert_eq!(snap(&mut store, root), base);
    put(
        root,
        "c/callbacks.h",
        &format!("{CH}void Callback(int value);\n"),
    );
    assert_eq!(count(&snap(&mut store, root), "c/use.c"), 0);
    put(root, "c/callbacks.h", CH);
    assert_eq!(snap(&mut store, root), base);
    put(
        root,
        "c/decoy.c",
        "static void handle_alpha(int v){(void)v;}\nvoid use_other(void){handle_alpha(0);}\n",
    );
    let ambiguous = snap(&mut store, root);
    assert_eq!(count(&ambiguous, "c/use.c"), 1);
    let remaining = values(&ambiguous)
        .into_iter()
        .filter(|e| e.source == "file:c/use.c")
        .collect::<Vec<_>>();
    let provider = ambiguous
        .files
        .iter()
        .find(|f| f.path == "c/impl.c")
        .unwrap();
    assert_eq!(
        remaining[0].target,
        provider
            .nodes
            .iter()
            .find(|n| n.name == "handle_beta")
            .unwrap()
            .id
    );
    fs::remove_file(root.join("c/decoy.c")).unwrap();
    assert_eq!(snap(&mut store, root), base);
    put(
        root,
        "compile_commands.json",
        &json!([{"directory":root,"file":"c/use.c","arguments":["cc","-c","c/use.c"]}]).to_string(),
    );
    assert_eq!(count(&snap(&mut store, root), "c/use.c"), 0);
    fs::remove_file(root.join("compile_commands.json")).unwrap();
    assert_eq!(snap(&mut store, root), base);
}

#[test]
fn local_callback_typedef_table_abstains_on_layout_and_compiler_authority() {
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
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("checkout");
    seed_cpp_table(&root);
    let alias = alias_table(&TABLE_USE.replace("callbacks.h", "callbacks.hpp"));
    put(&root, "use.cpp", &alias);
    let mut store = Store::memory().unwrap();
    let base = snap(&mut store, &root);
    assert_exact(&store, &base, "use.cpp", "impl.cpp", ALIAS_TABLE_SITES);
    for bad in [
        alias.replace("Callback proc", "Other proc"),
        alias.replace("const char *name; Callback proc", "const char *Callback; Callback proc"),
        alias.replace("Callback proc", "Callback *proc"),
        alias.replace("Callback proc", "const Callback proc"),
        alias.replace("Callback proc", "Callback proc, extra"),
        alias.replace("Callback proc", "void (*proc)(int)"),
        alias.replace(
            "struct command {",
            "typedef Callback Alias;\nstruct command {",
        ),
    ] {
        put(&root, "use.cpp", &bad);
        assert_eq!(count(&snap(&mut store, &root), "use.cpp"), 0, "{bad}");
        put(&root, "use.cpp", &alias);
        assert_eq!(snap(&mut store, &root), base);
    }
    for path in ["callbacks.hpp", "impl.cpp", "use.cpp"] {
        let artifact = t.path().join("alias.scip");
        fs::write(
            &artifact,
            Scip {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(root.join(path)).unwrap(),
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
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            count(&st.snapshot("r").unwrap().unwrap(), "use.cpp"),
            0,
            "{path}"
        );
    }
}
