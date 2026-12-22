use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::index;
use cg_indexer::route_candidates::{declares_goframe, inspect};
use std::fs;
use tempfile::tempdir;
fn sample(path: &str, src: &str) -> GraphFile {
    let d = tempdir().unwrap();
    fs::write(d.path().join(path), src).unwrap();
    let mut st = Store::memory().unwrap();
    index(&mut st, d.path(), "r", &Default::default()).unwrap();
    let Snapshot { mut files, .. } = st.snapshot("r").unwrap().unwrap();
    files.pop().unwrap()
}
fn constructors(f: &GraphFile) -> Vec<(&str, &str)> {
    let name = |id: &str| f.nodes.iter().find(|n| n.id == id).unwrap().name.as_str();
    f.edges
        .iter()
        .filter(|e| e.metadata["basis"] == "ordinary-local-python-class")
        .map(|e| {
            assert_eq!(e.kind, "instantiates");
            assert!(!f
                .edges
                .iter()
                .any(|d| d.kind == "calls" && d.source == e.source && d.target == e.target));
            (name(&e.source), name(&e.target))
        })
        .collect()
}
#[test]
fn python_construction_rejects_rebinding_nested_and_nonordinary_classes() {
    let src = "class Service:\n    pass\ndef build():\n    return Service()\n";
    assert_eq!(constructors(&sample("app.py", src)), [("build", "Service")]);
    for no in [
        format!("{src}Service=lambda: None\n"),
        src.replace("return Service()", "return Service(1)"),
        src.replace("    pass", "    def __init__(self, value): pass"),
        src.replace("    pass", "    @staticmethod\n    def __init__(): pass"),
        src.replace("    pass", "    def __init__(self): return True"),
        format!("{src}from foreign import *\n"),
        src.replace("build()", "build(Service)"),
        src.replace(
            "    return Service()",
            "    return Service()\n    Service = fake",
        ),
        src.replace("class Service:", "@decorate\nclass Service:"),
        src.replace("class Service:", "class Service(metaclass=Factory):"),
        src.replace("    pass", "    def __new__(cls): return object()"),
        src.replace("class Service:", "def Service():"),
        src.replace("return Service()", "return lambda: Service()"),
        src.replace("class Service:", "class Service(Base):"),
        src.replace("return Service()", "return [Service() for x in xs]"),
        format!("{src}def configure():\n    globals()['Service']=factory\n"),
    ] {
        assert!(constructors(&sample("app.py", &no)).is_empty(), "{no}");
    }
}
#[test]
fn go_fragments_have_real_utf16_sites_without_claiming_receiver_identity() {
    let s = "// r.GET(\"/ghost\", skipped)\n/*🌟*/ r.GET(\"/yes\", hit)\n";
    let c = inspect("go", "routes.go", s).unwrap();
    assert_eq!(c.nodes.len(), 1);
    assert_eq!((c.nodes[0].start_line, c.nodes[0].start_column), (2, 7));
    assert_eq!((c.references[0].line, c.references[0].column), (2, 21));
    assert_eq!(c.nodes[0].metadata["registrationVerified"], false);
    assert!(inspect("go", "broken.go", "r.GET(\"/oops\",x")
        .unwrap()
        .nodes
        .is_empty());
    assert!(inspect("go", "x.go", "r.GET(\"/path\"+x,f)\n//x")
        .unwrap()
        .nodes
        .is_empty());
    assert!(inspect("go", "x.go", &"r.Get(\"/path\", f)\n".repeat(1025)).is_err());
    assert!(inspect(
        "goframe",
        "api.go",
        "type X struct { wrong.Meta `path:\"/no\"` }"
    )
    .unwrap()
    .nodes
    .is_empty());
}
#[test]
fn ordinary_go_mod_requires_real_direct_requirement_not_comment_replace_or_prefix() {
    let m = "module example.org/service\nrequire (\n github.com/gogf/gf/v2 v2.4.0 // indirect\n)\n";
    assert!(declares_goframe(m));
    for nope in [
        m.replace("gf/v2", "gf/v20"),
        m.replace("v2.4.0", "v1.4.0"),
        m.replace("require (", "// require ("),
        m.replace("v2.4.0", "v2.04.0"),
        format!("{m}replace github.com/gogf/gf/v2 => ./fake\n"),
        m.replace(")\n", "\n"),
        m.repeat(2),
        format!("{m}malformed directive text\n"),
    ] {
        assert!(!declares_goframe(&nope), "{nope}")
    }
}
const GO:&str="package app\nimport h \"net/http\"\nfunc serve(w h.ResponseWriter,r *h.Request) { w.WriteHeader(204) }\nfunc Register(){h.HandleFunc(\"/ready\", serve)}\n";
#[test]
fn net_http_registers_only_compatible_unshadowed_local_declarations() {
    fn sites(f: &GraphFile) -> Vec<String> {
        f.nodes
            .iter()
            .filter(|n| n.metadata["framework"] == "net/http")
            .map(|r| {
                let v = f
                    .edges
                    .iter()
                    .filter(|e| e.source == r.id)
                    .collect::<Vec<_>>();
                assert_eq!(v.len(), 1);
                assert_eq!(v[0].kind, "references");
                assert_eq!(v[0].metadata["runtimeVerified"], false);
                assert_eq!(
                    f.nodes.iter().find(|n| n.id == v[0].target).unwrap().name,
                    "serve"
                );
                r.name.clone()
            })
            .collect()
    }
    assert_eq!(sites(&sample("srv.go", GO)), ["ANY /ready"]);
    for no in [
        GO.replace("net/http", "example.org/net/http"),
        GO.replace("func Register()", "func Register(h Fake)"),
        GO.replace("func Register()", "func Register(serve Fn)"),
        GO.replace("*h.Request", "h.Request"),
        GO.replace("h.ResponseWriter", "fake.ResponseWriter"),
        GO.replace("\"/ready\"", "pattern"),
        GO.replace("\"/ready\"", "\"GET /ready\""),
        GO.replace("Register(){", "Register(){ if false {") + "}",
        GO.replace("/ready", "/one/../two"),
        GO.replace("h.HandleFunc", "mux.HandleFunc"),
        GO.replace("func serve", "func other"),
    ] {
        assert!(sites(&sample("srv.go", &no)).is_empty(), "{no}");
    }
}

#[test]
fn manifest_evidence_requires_owning_package_not_an_alias_and_is_retractable() {
    let d = tempdir().unwrap();
    let put = |rel: &str, src: &str| {
        let path = d.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, src).unwrap();
    };
    put("app/x.ts", "export const x=1;");
    put(
        "app/package.json",
        r#"{"dependencies":{"react":"^18.0.0"}}"#,
    );
    put(
        "empty-nested/package.json",
        r#"{"dependencies":{"react":"^18.0.0"}}"#,
    );
    put("empty-nested/private/package.json", "{}");
    put("empty-nested/private/x.ts", "export const x=1;");
    put("aliased/x.ts", "export const x=1;");
    put(
        "aliased/package.json",
        r#"{"dependencies":{"react":"npm:other@18.0.0"}}"#,
    );
    let mut store = Store::memory().unwrap();
    let rev = index(&mut store, d.path(), "r", &Default::default())
        .unwrap()
        .revision;
    assert_eq!(
        store.derivation_evidence("r", &rev).unwrap().unwrap()["frameworkEvidence"],
        serde_json::json!([{"name":"react","basis":"declaredDependency","manifest":"app/package.json"}])
    );
    put("app/package.json", "{}");
    let next = index(&mut store, d.path(), "r", &Default::default())
        .unwrap()
        .revision;
    assert_ne!(rev, next);
    assert_eq!(
        store.derivation_evidence("r", &next).unwrap().unwrap()["frameworkEvidence"],
        serde_json::json!([])
    );
}
