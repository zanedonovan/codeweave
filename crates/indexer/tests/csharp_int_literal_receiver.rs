//! Held C# property receiver evidence for one exact decimal int token.
#![cfg(target_os = "linux")]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};
use tempfile::tempdir;

const BASIS: &str = "csharp-declared-extension-receiver";
const INSTANCE: &str = "csharp-declared-instance-receiver";
const SHAPE: &str = "int32-literal-decimal";
const CLIENT: &str = r#"using Extensions;
namespace Client {
    public sealed class Setup {
        public void Configure(Wiring.Builder builder) {
            builder.Services.Register(1);
            builder.Services.NativeOnly(1);
        }
        public void ConfigureLegacy(Wiring.Builder builder) {
            builder.Services.LegacyRegister();
            builder.Services.LegacyNative();
        }
    }
}
"#;
const DEMO: &str = r#"<Project />
"#;
const EXTENSIONS: &str = r#"namespace Extensions {
    public static class ServicesExtensions {
        public static void Register(this Wiring.Services services, int value) {}
        public static void LegacyRegister(this Wiring.Services services) {}
    }
}
"#;
const MODEL: &str = r#"namespace Wiring {
    public sealed class Services {
        public void NativeOnly(int value) {}
        public void LegacyNative() {}
    }
    public sealed class Builder {
        public Services Services { get; set; }
    }
}
"#;
const NATIVE: &str = r#"namespace Native {
    public class Service {
        public void Ping() {}
    }
    public class Use {
        public void Run() {
            var x = new Service();
            x.Ping();
        }
    }
}
"#;
const CLIENT_NO_IMPORT: &str = r#"namespace Client {
    public sealed class Setup {
        public void Configure(Wiring.Builder builder) {
            builder.Services.NativeOnly(1);
        }
    }
}
"#;
const NEAR: &str = "namespace Client { public static class Nearer { public static void Register(this Wiring.Services services, int value) {} } }\n";
const DECOY: &str = "namespace Decoys { public static class Different { public static void Register(this Wiring.Services services, int value) {} } }\n";
const EXTENSION_NATIVE_ONLY: &str = "public static void NativeOnly(this Wiring.Services services, int value) {}";

type Relation<'a> = (&'a str, &'a str, &'a str, u32, u32, Option<&'a str>);
const WANT: &[Relation<'static>] = &[
    ("Client::Setup::Configure", "Extensions::ServicesExtensions::Register", BASIS, 5, 12, Some(SHAPE)),
    ("Client::Setup::Configure", "Wiring::Services::NativeOnly", INSTANCE, 6, 12, Some(SHAPE)),
    ("Client::Setup::ConfigureLegacy", "Extensions::ServicesExtensions::LegacyRegister", BASIS, 9, 12, None),
    ("Client::Setup::ConfigureLegacy", "Wiring::Services::LegacyNative", INSTANCE, 10, 12, None),
];

fn put(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn seed(root: &Path) {
    for (path, text) in [("src/Demo.csproj", DEMO), ("src/Model.cs", MODEL),
        ("src/Client.cs", CLIENT), ("src/Extensions.cs", EXTENSIONS), ("src/Native.cs", NATIVE)] {
        put(root, path, text);
    }
}
fn snap(db: &mut Store, root: &Path) -> Snapshot {
    index(db, root, "r", &Default::default()).unwrap();
    db.snapshot("r").unwrap().unwrap()
}
fn raw(db: &Store) -> BTreeMap<String, GraphFile> {
    db.raw_cache("r").unwrap().into_iter().map(|(_, file)| (file.path.clone(), file)).collect()
}
fn relations(s: &Snapshot) -> Vec<Relation<'_>> {
    let nodes: BTreeMap<_, _> = s.files.iter().flat_map(|f| f.nodes.iter().map(|n| (n.id.as_str(), (f.path.as_str(), n)))).collect();
    let mut result = Vec::new();
    for edge in s.files.iter().flat_map(|f| &f.edges) {
        let Some(basis @ (BASIS | INSTANCE)) = edge.metadata["basis"].as_str() else { continue };
        assert_eq!(edge.kind, "calls");
        assert_eq!(edge.provenance, "heuristic");
        let arg = edge.metadata["argumentShape"].as_str();
        let mut metadata = json!({"basis":basis,"receiverBinding":"typed-parameter-property",
            "receiverType":"Wiring.Services","runtimeVerified":false,"classpathVerified":false});
        if basis == BASIS {
            metadata["extensionNamespace"] = json!("Extensions");
        }
        if let Some(argument) = arg {
            assert_eq!(argument, SHAPE);
            metadata["argumentShape"] = json!(SHAPE);
        }
        assert_eq!(edge.metadata, metadata);
        let (source_path, from) = nodes[edge.source.as_str()];
        let (target_path, to) = nodes[edge.target.as_str()];
        assert_eq!(source_path, "src/Client.cs");
        assert_eq!(target_path, if basis == BASIS { "src/Extensions.cs" } else { "src/Model.cs" });
        result.push((from.qualified_name.as_str(), to.qualified_name.as_str(), basis,
            edge.line.unwrap(), edge.column.unwrap(), arg));
    }
    result.sort_unstable_by_key(|r| r.3);
    result
}
fn ordinary(s: &Snapshot) {
    let file = s.files.iter().find(|f| f.path == "src/Native.cs").unwrap();
    let method = |qn: &str| file.nodes.iter().find(|n| n.qualified_name == qn).unwrap().id.as_str();
    let matches: Vec<_> = file.edges.iter().filter(|e| e.kind == "calls"
        && e.source == method("Native::Use::Run") && e.target == method("Native::Service::Ping")
        && (e.line, e.column) == (Some(8), Some(12))).collect();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].metadata["basis"], "csharp-block-namespace-nominal-declaration");
}
fn expected_without(index: usize) -> Vec<Relation<'static>> {
    WANT.iter().enumerate().filter_map(|(i, r)| (i != index).then_some(*r)).collect()
}
fn unsupported_argument_body_abstains(s: &Snapshot) {
    assert_eq!(relations(s).iter().filter(|r| r.5.is_some()).count(), 0);
    assert_eq!(relations(s).iter().map(|r| r.1).collect::<Vec<_>>(),
        ["Extensions::ServicesExtensions::LegacyRegister", "Wiring::Services::LegacyNative"]);
    ordinary(s);
}

#[test]
fn exact_int_literal_receiver_links_preserve_niladic_and_raw_cache() {
    let d = tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, root);
    assert_eq!(relations(&base), WANT);
    ordinary(&base);
    let before = raw(&db);
    let refs: Vec<_> = before["src/Client.cs"].references.iter().filter(|r| r.reference_kind == "calls")
        .map(|r| (r.reference_name.as_str(), r.line, r.column)).collect();
    assert_eq!(refs, [("builder.Services.Register", 5, 12), ("builder.Services.NativeOnly", 6, 12),
        ("builder.Services.LegacyRegister", 9, 12), ("builder.Services.LegacyNative", 10, 12)]);
    for (target_path, target_name, at) in [
        ("src/Extensions.cs", "Extensions::ServicesExtensions::Register", 5),
        ("src/Model.cs", "Wiring::Services::NativeOnly", 6),
    ] {
        let target = base.files.iter().find(|f| f.path == target_path).unwrap()
            .nodes.iter().find(|n| n.qualified_name == target_name).unwrap();
        let caller = base.files.iter().find(|f| f.path == "src/Client.cs").unwrap()
            .nodes.iter().find(|n| n.qualified_name == "Client::Setup::Configure").unwrap();
        let public = db.query(Some("r"), "callers", &json!({"symbol":target.id})).unwrap();
        let edges = public["edges"].as_array().unwrap();
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0]["from"]["id"], caller.id);
        assert_eq!(edges[0]["to"]["id"], target.id);
        assert_eq!(edges[0]["line"], at);
        assert_eq!(edges[0]["column"], 12);
    }
    assert!(base.files.iter().all(|f| f.source.is_none()));
    for value in ["0", "2147483647"] {
        put(root, "src/Client.cs", &CLIENT.replace("(1)", &format!("({value})")));
        let changed = snap(&mut db, root);
        assert_eq!(relations(&changed), WANT);
        ordinary(&changed);
        assert_eq!(changed, snap(&mut Store::memory().unwrap(), root));
    }
    put(root, "src/Client.cs", CLIENT_NO_IMPORT);
    let no_import = snap(&mut db, root);
    assert_eq!(relations(&no_import), [("Client::Setup::Configure", "Wiring::Services::NativeOnly",
        INSTANCE, 4, 12, Some(SHAPE))]);
    ordinary(&no_import);
    put(root, "src/Client.cs", CLIENT);
    assert_eq!(snap(&mut db, root), base);
    assert_eq!(raw(&db), before);
    let noop = index(&mut db, root, "r", &Default::default()).unwrap();
    assert!(!noop.published && noop.extracted == 0);
    assert_eq!(base, snap(&mut Store::memory().unwrap(), root));
}

#[test]
fn instance_priority_and_unsupported_callee_shapes_never_fall_back() {
    let d = tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, root);
    assert_eq!(relations(&base), WANT);
    let exact_instance = MODEL.replace("public void NativeOnly", "public void Register(int value) {}\n        public void NativeOnly");
    put(root, "src/Model.cs", &exact_instance);
    let priority = snap(&mut db, root);
    let mut expected = WANT.to_vec();
    expected[0] = ("Client::Setup::Configure", "Wiring::Services::Register", INSTANCE, 5, 12, Some(SHAPE));
    assert_eq!(relations(&priority), expected);
    ordinary(&priority);
    put(root, "src/Model.cs", MODEL);

    // All variants compile as a library: the extension may be applicable but
    // this narrow proof does not perform conversion, inference or overload resolution.
    for candidate in [
        EXTENSIONS.replace("services, int value)", "services, long value)"),
        EXTENSIONS.replace("services, int value)", "services, uint value)"),
        EXTENSIONS.replace("services, int value)", "services, int value = 0)"),
        EXTENSIONS.replace("services, int value)", "services, params int[] value)"),
        EXTENSIONS.replace("public static void Register", "internal static void Register"),
        EXTENSIONS.replace("Register(this Wiring.Services services, int value)", "Register<T>(this Wiring.Services services, T value)"),
        EXTENSIONS.replace("services, int value) {}", "services, int value) {}\n        public static void Register(this Wiring.Services services, long value) {}"),
    ] {
        put(root, "src/Extensions.cs", &candidate);
        let got = snap(&mut db, root);
        assert_eq!(relations(&got), expected_without(0), "unsupported extension: {candidate}");
        assert_eq!(got, snap(&mut Store::memory().unwrap(), root));
        ordinary(&got);
    }
    let same_name_extension = EXTENSIONS.replace("public static void LegacyRegister",
        &format!("{EXTENSION_NATIVE_ONLY}\n        public static void LegacyRegister"));
    put(root, "src/Extensions.cs", &same_name_extension);
    for candidate in [
        MODEL.replace("NativeOnly(int value)", "NativeOnly(long value)"),
        MODEL.replace("NativeOnly(int value)", "NativeOnly(string value)"),
        MODEL.replace("NativeOnly(int value)", "NativeOnly()"),
        MODEL.replace("NativeOnly(int value)", "NativeOnly(int value = 0)"),
        MODEL.replace("NativeOnly(int value)", "NativeOnly(params int[] value)"),
        MODEL.replace("public void NativeOnly", "internal void NativeOnly"),
        MODEL.replace("public void NativeOnly", "private void NativeOnly"),
        MODEL.replace("NativeOnly(int value)", "NativeOnly<T>(T value)"),
        MODEL.replace("public void NativeOnly(int value) {}", "public int NativeOnly(int value) { return 0; }"),
        MODEL.replace("NativeOnly(int value) {}", "NativeOnly(int value) {}\n        public void NativeOnly(long value) {}"),
    ] {
        put(root, "src/Model.cs", &candidate);
        let got = snap(&mut db, root);
        assert_eq!(relations(&got), expected_without(1), "unsupported receiver must veto extension fallback: {candidate}");
        assert_eq!(got, snap(&mut Store::memory().unwrap(), root));
        ordinary(&got);
    }
    put(root, "src/Extensions.cs", EXTENSIONS);
    put(root, "src/Model.cs", MODEL);
    assert_eq!(snap(&mut db, root), base);
}

#[test]
fn argument_shapes_implicit_object_and_namespace_controls() {
    let d = tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, root);
    for (argument, declaration) in [
        ("value: 1", "int value"), ("(int)1", "int value"), ("-1", "int value"),
        ("0x1", "int value"), ("1L", "long value"), ("2147483648", "uint value"),
        ("1u", "uint value"), ("\"1\"", "string value"),
    ] {
        let consumer = CLIENT.replace("Register(1)", &format!("Register({argument})"));
        let provider = EXTENSIONS.replace("services, int value)", &format!("services, {declaration})"));
        put(root, "src/Client.cs", &consumer);
        put(root, "src/Extensions.cs", &provider);
        let got = snap(&mut db, root);
        unsupported_argument_body_abstains(&got);
        assert_eq!(got, snap(&mut Store::memory().unwrap(), root));
    }
    // Both ref/out source forms are valid with an explicit local. The held
    // receiver collector does not admit local bindings or modified arguments.
    for (argument, declaration, local, body) in [
        ("ref value", "ref int value", "int value = 1;", "{}"),
        ("out value", "out int value", "int value;", "{ value = 1; }"),
    ] {
        let consumer = CLIENT.replace("builder.Services.Register(1);",
            &format!("{local}\n            builder.Services.Register({argument});"));
        let provider = EXTENSIONS.replace("services, int value) {}",
            &format!("services, {declaration}) {body}"));
        put(root, "src/Client.cs", &consumer);
        put(root, "src/Extensions.cs", &provider);
        unsupported_argument_body_abstains(&snap(&mut db, root));
    }
    put(root, "src/Client.cs", &CLIENT.replace("builder.Services.Register(1)",
        "Extensions.ServicesExtensions.Register(builder.Services, 1)"));
    put(root, "src/Extensions.cs", EXTENSIONS);
    unsupported_argument_body_abstains(&snap(&mut db, root));

    // The compiler binds Object.Equals(object), not the identically named extension.
    put(root, "src/Client.cs", &CLIENT.replace("Register(1)", "Equals(1)"));
    put(root, "src/Extensions.cs", &EXTENSIONS.replace("void Register(", "void Equals("));
    let object = snap(&mut db, root);
    assert_eq!(relations(&object), expected_without(0));
    put(root, "src/Client.cs", CLIENT);
    put(root, "src/Extensions.cs", EXTENSIONS);

    put(root, "src/Near.cs", NEAR);
    let near = snap(&mut db, root);
    assert_eq!(relations(&near), expected_without(0));
    ordinary(&near);
    fs::remove_file(root.join("src/Near.cs")).unwrap();
    put(root, "src/Decoy.cs", DECOY);
    assert_eq!(relations(&snap(&mut db, root)), WANT);
    fs::remove_file(root.join("src/Decoy.cs")).unwrap();

    let many = CLIENT.replace("            builder.Services.Register(1);\n",
        &"            builder.Services.Register(1);\n".repeat(65));
    put(root, "src/Client.cs", &many);
    unsupported_argument_body_abstains(&snap(&mut db, root));
    put(root, "src/Client.cs", CLIENT);
    assert_eq!(snap(&mut db, root), base);
}

#[test]
fn omitted_foreign_and_scip_source_authority_preserve_or_retract_the_same_profile() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    seed(&root);
    put(&root, ".gitignore", "src/hidden/\n");
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, &root);
    assert_eq!(relations(&base), WANT);
    let before = raw(&db);
    // Valid nearer extension in omitted source; the closed corpus cannot
    // certify any declared-property relation until the omission disappears.
    put(&root, "src/hidden/Near.cs", NEAR);
    let withheld = snap(&mut db, &root);
    assert_ne!(withheld.revision, base.revision);
    assert!(relations(&withheld).is_empty());
    assert_eq!(raw(&db), before);
    assert_eq!(withheld, snap(&mut Store::memory().unwrap(), &root));
    ordinary(&withheld);
    fs::remove_dir_all(root.join("src/hidden")).unwrap();
    assert_eq!(snap(&mut db, &root), base);
    put(&root, "foreign/Other.csproj", DEMO);
    put(&root, "foreign/Extensions.cs", EXTENSIONS);
    put(&root, "foreign/Model.cs", MODEL);
    let foreign = snap(&mut db, &root);
    // relations() binds each target ID to the exact original src path.
    assert_eq!(relations(&foreign), WANT);
    fs::remove_dir_all(root.join("foreign")).unwrap();
    assert_eq!(snap(&mut db, &root), base);
    for (path, text) in [("src/Client.cs", CLIENT), ("src/Extensions.cs", EXTENSIONS), ("src/Model.cs", MODEL)] {
        let scip = d.path().join("authority.scip");
        fs::write(&scip, Artifact { docs: vec![Doc { path: path.into(), text: text.into() }] }.encode_to_vec()).unwrap();
        index(&mut db, &root, "r", &IndexOptions { scip: vec![scip], ..Default::default() }).unwrap();
        assert!(relations(&db.snapshot("r").unwrap().unwrap()).is_empty());
        index(&mut db, &root, "r", &IndexOptions { no_scip_guard: true, ..Default::default() }).unwrap();
        assert_eq!(db.snapshot("r").unwrap().unwrap(), base);
    }
}
