//! Source-owned C# extension declaration navigation; no runtime/assembly claim.
#![cfg(target_os = "linux")]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};
use tempfile::tempdir;
const BASIS: &str = "csharp-declared-extension-receiver";
const CLIENT: &str = r#"using Extensions;
namespace Client {
    public sealed class Setup {
        public void Configure(Wiring.Builder builder) {
            builder.Services.Register();
            builder.Services.NativeOnly();
        }
    }
}
"#;
const DEMO: &str = r#"<Project />
"#;
const EXTENSIONS: &str = r#"namespace Extensions {
    public static class ServicesExtensions {
        public static void Register(this Wiring.Services services) {}
    }
}
"#;
const MODEL: &str = r#"namespace Wiring {
    public sealed class Services {
        public void NativeOnly() {}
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
fn calls(snapshot: &Snapshot) -> Vec<(&str, &str, u32, u32)> {
    let nodes: BTreeMap<_, _> = snapshot.files.iter().flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n)).collect();
    snapshot.files.iter().flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == BASIS)
        .map(|e| {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.metadata["classpathVerified"], false);
            assert_eq!(e.metadata["receiverBinding"], "typed-parameter-property");
            assert_eq!(e.metadata["receiverType"], "Wiring.Services");
            assert_eq!(e.metadata["extensionNamespace"], "Extensions");
            (nodes[e.source.as_str()].qualified_name.as_str(), nodes[e.target.as_str()].qualified_name.as_str(),
                e.line.unwrap(), e.column.unwrap())
        }).collect()
}
const WANT: &[(&str, &str, u32, u32)] = &[("Client::Setup::Configure", "Extensions::ServicesExtensions::Register", 5, 12)];
fn raw(db: &Store) -> BTreeMap<String, GraphFile> {
    db.raw_cache("r").unwrap().into_iter().map(|(_, f)| (f.path.clone(), f)).collect()
}
fn ordinary(snapshot: &Snapshot) {
    let f = snapshot.files.iter().find(|f| f.path == "src/Native.cs").unwrap();
    let method = |qn: &str| f.nodes.iter().find(|n| n.qualified_name == qn).unwrap().id.as_str();
    let matching = f.edges.iter().filter(|e| e.kind == "calls"
        && e.source == method("Native::Use::Run") && e.target == method("Native::Service::Ping")
        && (e.line, e.column) == (Some(8), Some(12))).collect::<Vec<_>>();
    assert_eq!(matching.len(), 1);
    assert_eq!(matching[0].metadata["basis"], "csharp-block-namespace-nominal-declaration");
}
#[test]
fn exact_compiler_oriented_property_extension_and_original_ordinary_control() {
    let d = tempdir().unwrap();
    seed(d.path());
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, d.path());
    assert_eq!(calls(&base), WANT);
    ordinary(&base);
    let consumer = base.files.iter().find(|f| f.path == "src/Client.cs").unwrap();
    let target = base.files.iter().find(|f| f.path == "src/Extensions.cs").unwrap()
        .nodes.iter().find(|n| n.qualified_name == "Extensions::ServicesExtensions::Register").unwrap();
    let caller = consumer.nodes.iter().find(|n| n.qualified_name == "Client::Setup::Configure").unwrap();
    // Exact previously indexed raw calls remain separate from the new resolution.
    let before = raw(&db);
    let observed: Vec<_> = before["src/Client.cs"].references.iter()
        .filter(|r| r.from_node_id == caller.id && r.reference_kind == "calls")
        .map(|r| (r.reference_name.as_str(), r.line, r.column)).collect();
    assert_eq!(observed, [("builder.Services.Register", 5, 12), ("builder.Services.NativeOnly", 6, 12)]);
    let direct = consumer.edges.iter().filter(|e| e.kind == "calls" && e.source == caller.id).collect::<Vec<_>>();
    assert_eq!(direct.len(), 1, "do not infer the adjacent instance property call");
    assert_eq!(direct[0].target, target.id);
    let visible = db.query(Some("r"), "callers", &json!({"symbol":target.id})).unwrap();
    let edges = visible["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0]["kind"], "calls");
    assert_eq!(edges[0]["from"]["id"], caller.id);
    assert_eq!(edges[0]["to"]["id"], target.id);
    assert_eq!(edges[0]["line"], 5);
    assert_eq!(edges[0]["column"], 12);
    assert!(base.files.iter().all(|f| f.source.is_none()));
    let noop = index(&mut db, d.path(), "r", &Default::default()).unwrap();
    assert!(!noop.published);
    assert_eq!(noop.extracted, 0);
    assert_eq!(raw(&db), before);
    assert_eq!(base, db.snapshot("r").unwrap().unwrap());
    assert_eq!(base, snap(&mut Store::memory().unwrap(), d.path()));
}
#[test]
fn instance_precedence_overload_generic_and_competing_namespace_are_not_extension_edges() {
    let d = tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, root);
    assert_eq!(calls(&base), WANT);
    // Compiler-valid: this direct declared instance method wins over extension lookup.
    put(root, "src/Model.cs", &MODEL.replace("public void NativeOnly()", "public void Register() {}\n        public void NativeOnly()"));
    let instance = snap(&mut db, root);
    assert!(calls(&instance).is_empty(), "instance member must veto extension");
    assert_eq!(instance, snap(&mut Store::memory().unwrap(), root));
    put(root, "src/Model.cs", MODEL);
    for candidate in [
        // Valid overload set, only first is applicable; profile omits overloads.
        EXTENSIONS.replace("services) {}", "services) {}\n        public static void Register(this Wiring.Services services, int value) {}"),
        // Valid inferred generic extension; never infer type arguments here.
        EXTENSIONS.replace("Register(this Wiring.Services services)", "Register<T>(this T services)"),
        // Valid alternate receiver with instance precedence supplied below.
        EXTENSIONS.replace("public static void Register", "internal static void Register"),
    ] {
        put(root, "src/Extensions.cs", &candidate);
        assert!(calls(&snap(&mut db, root)).is_empty());
    }
    put(root, "src/Extensions.cs", EXTENSIONS);
    // An extension in the caller's own namespace takes precedence over imported ones.
    put(root, "src/Near.cs", "namespace Client { public static class Nearer { public static void Register(this Wiring.Services services) {} } }\n");
    assert!(calls(&snap(&mut db, root)).is_empty());
    fs::remove_file(root.join("src/Near.cs")).unwrap();
    // A genuinely unimported namespace is not the selected declaration.
    put(root, "src/Decoy.cs", "namespace Decoys { public static class Different { public static void Register(this Wiring.Services services) {} } }\n");
    assert_eq!(calls(&snap(&mut db, root)), WANT);
    fs::remove_file(root.join("src/Decoy.cs")).unwrap();
    // No implicit extension authority for an explicit ordinary static call.
    put(root, "src/Client.cs", &CLIENT.replace("using Extensions;\n", "")
        .replace("builder.Services.Register()", "Extensions.ServicesExtensions.Register(builder.Services)"));
    assert!(calls(&snap(&mut db, root)).is_empty());
    put(root, "src/Client.cs", CLIENT);
    assert_eq!(snap(&mut db, root), base);
}
#[test]
fn implicit_object_members_take_precedence_even_on_sealed_source_classes() {
    let d = tempdir().unwrap();
    let root = d.path();
    seed(root);
    let mut db = Store::memory().unwrap();
    let base = snap(&mut db, root);
    assert_eq!(calls(&base), WANT);
    for member in ["ToString", "GetType", "GetHashCode"] {
        // Compiler-valid, but the implicit Object instance member wins.
        // An identically named static extension does not become the callee.
        let consumer = CLIENT.replace("Register()", &format!("{member}()"));
        let provider = EXTENSIONS.replace("Register(", &format!("{member}("));
        put(root, "src/Client.cs", &consumer);
        put(root, "src/Extensions.cs", &provider);
        let got = snap(&mut db, root);
        assert!(calls(&got).is_empty(), "implicit Object member must not link to extension: {member}");
        ordinary(&got);
        let observations = raw(&db);
        let raw_calls: Vec<_> = observations["src/Client.cs"].references.iter()
            .filter(|r| r.reference_kind == "calls")
            .map(|r| (r.reference_name.as_str(), r.line, r.column))
            .collect();
        let wanted = format!("builder.Services.{member}");
        assert_eq!(raw_calls, [(wanted.as_str(), 5, 12), ("builder.Services.NativeOnly", 6, 12)]);
    }
    put(root, "src/Client.cs", CLIENT);
    put(root, "src/Extensions.cs", EXTENSIONS);
    assert_eq!(snap(&mut db, root), base);
}

#[test]
fn held_omission_foreign_scope_and_compiler_authority_retract_only_the_profile() {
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
    assert_eq!(calls(&base), WANT);
    let before = raw(&db);
    put(&root, "src/hidden/Rival.cs", "namespace Extensions { public static class Rival { public static void Register(this Wiring.Services services) {} } }\n");
    let withheld = snap(&mut db, &root);
    assert_ne!(withheld.revision, base.revision);
    assert!(calls(&withheld).is_empty());
    assert!(!withheld.files.iter().any(|f| f.path == "src/hidden/Rival.cs"));
    assert_eq!(raw(&db), before);
    ordinary(&withheld);
    assert_eq!(withheld, snap(&mut Store::memory().unwrap(), &root));
    fs::remove_dir_all(root.join("src/hidden")).unwrap();
    assert_eq!(snap(&mut db, &root), base);
    put(&root, "foreign/Other.csproj", DEMO);
    put(&root, "foreign/Extensions.cs", EXTENSIONS);
    put(&root, "foreign/Model.cs", MODEL);
    let foreign = snap(&mut db, &root);
    assert_eq!(calls(&foreign), WANT);
    // Exact target must remain src, not a homonymous method in the other marker scope.
    let source = foreign.files.iter().find(|f| f.path == "src/Client.cs").unwrap();
    let target = foreign.files.iter().find(|f| f.path == "src/Extensions.cs").unwrap();
    let relation = source.edges.iter().find(|e| e.metadata["basis"] == BASIS).unwrap();
    assert!(target.nodes.iter().any(|n| n.id == relation.target));
    fs::remove_dir_all(root.join("foreign")).unwrap();
    assert_eq!(snap(&mut db, &root), base);
    for (path, text) in [("src/Client.cs", CLIENT), ("src/Extensions.cs", EXTENSIONS), ("src/Model.cs", MODEL)] {
        let scip = d.path().join("authority.scip");
        fs::write(&scip, Artifact { docs: vec![Doc { path: path.into(), text: text.into() }] }.encode_to_vec()).unwrap();
        index(&mut db, &root, "r", &IndexOptions { scip: vec![scip], ..Default::default() }).unwrap();
        assert!(calls(&db.snapshot("r").unwrap().unwrap()).is_empty());
        index(&mut db, &root, "r", &IndexOptions { no_scip_guard: true, ..Default::default() }).unwrap();
        assert_eq!(db.snapshot("r").unwrap().unwrap(), base);
    }
}
