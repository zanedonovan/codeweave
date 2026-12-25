//! Source-only ArkUI page hints. No SDK, UI handler invocation, or route table.
use cg_core::{Edge, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
#[cfg(target_os = "linux")]
use serde_json::json;
use std::{fs, path::Path};
use tempfile::tempdir;

const HOME_PATH: &str = "entry/src/main/ets/pages/Home.ets";
const DETAIL_PATH: &str = "entry/src/main/ets/pages/Detail.ets";
const OTHER_MODULE: &str = "feature/src/main/ets/pages/Detail.ets";
const HOME: &str = "import router from '@ohos.router';\n\n@Entry\n@Component\nstruct Home {\n  openDetail(id: string): void {\n    /* 🧭 */ router.pushUrl({ url: 'pages/Detail', params: { id: id } });\n  }\n\n  build() {\n    Column() {\n      Text(\"home\")\n    }\n  }\n}\n";
const DETAIL: &str = "@Entry\n@Component\nstruct Detail {\n  build() {\n    Column() {\n      Text(\"detail\")\n    }\n  }\n}\n";
// Exact unchanged MIT original L330 source fixture, used only as a native
// source-navigation translation; this is not execution of the original test.
#[cfg(target_os = "linux")]
const ORIGINAL_HOME: &str = "import router from '@ohos.router';\n\n@Entry\n@Component\nstruct Home {\n  openDetail(id: string): void {\n    router.pushUrl({ url: 'pages/Detail', params: { id: id } });\n  }\n\n  build() {\n    Column() {\n      Button('go').onClick(this.openDetail)\n    }\n  }\n}\n";
fn put(root: &Path, path: &str, source: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, source).unwrap();
}
fn seed(root: &Path, home: &str) {
    put(root, HOME_PATH, home);
    put(root, DETAIL_PATH, DETAIL);
    put(root, OTHER_MODULE, DETAIL);
}
fn hints(s: &Snapshot) -> Vec<&Edge> {
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "arkui-route")
        .collect()
}
fn observe(root: &Path, store: &mut Store, expected: bool) -> Snapshot {
    index(store, root, "r", &IndexOptions::default()).unwrap();
    let snapshot = store.snapshot("r").unwrap().unwrap();
    assert_eq!(hints(&snapshot).len(), usize::from(expected));
    assert!(snapshot.files.iter().all(|f| f.source.is_none()));
    assert!(store.raw_cache("r").unwrap().iter().all(|(_, f)| f
        .edges
        .iter()
        .all(|e| e.kind != "possible_page_source_target")));
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, root, "r", &IndexOptions::default()).unwrap();
    assert_eq!(snapshot, fresh.snapshot("r").unwrap().unwrap());
    assert!(
        !index(store, root, "r", &IndexOptions::default())
            .unwrap()
            .published
    );
    snapshot
}

#[cfg(target_os = "linux")]
#[test]
fn arkui_literal_page_hint_uses_one_exact_same_module_owner_and_utf16_site() {
    let dir = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let numeric = HOME.replace("id: id", "id: 12");
    for (source, col) in [
        (HOME, "    /* 🧭 */ ".encode_utf16().count() as u32),
        (ORIGINAL_HOME, 4),
        (&numeric, "    /* 🧭 */ ".encode_utf16().count() as u32),
    ] {
        seed(dir.path(), source);
        let s = observe(dir.path(), &mut store, true);
        let edges = hints(&s);
        let [e] = edges.as_slice() else {
            panic!("expected one source hint")
        };
        let nodes = || s.files.iter().flat_map(|f| &f.nodes);
        let caller = nodes()
            .find(|n| n.file_path == HOME_PATH && n.qualified_name == "Home::openDetail")
            .unwrap();
        let detail = nodes()
            .find(|n| n.file_path == DETAIL_PATH && n.kind == "struct" && n.name == "Detail")
            .unwrap();
        let decoy = nodes()
            .find(|n| n.file_path == OTHER_MODULE && n.kind == "struct" && n.name == "Detail")
            .unwrap();
        assert_ne!(detail.id, decoy.id);
        assert_eq!((&e.source, &e.target), (&caller.id, &detail.id));
        assert_eq!((e.line, e.column), (Some(7), Some(col)));
        assert_eq!(e.kind, "possible_page_source_target");
        assert_eq!(e.provenance, "heuristic");
        assert_eq!(
            e.metadata,
            json!({"synthesizedBy":"arkui-route","runtimeVerified":false,"registrationVerified":false,"routeUrl":"pages/Detail","targetSourcePath":DETAIL_PATH})
        );
        assert!(s
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .all(|e| !(e.kind == "calls" && e.source == caller.id && e.target == detail.id)));
        for (op, target, file) in [
            ("impact", "Detail", DETAIL_PATH),
            ("callers", "Detail", DETAIL_PATH),
            ("callees", "openDetail", HOME_PATH),
        ] {
            let result = store
                .query(
                    Some("r"),
                    op,
                    &json!({"symbol":target,"file":file,"depth":1}),
                )
                .unwrap();
            let actual = result["edges"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["kind"] == "possible_page_source_target")
                .count();
            assert_eq!(actual, usize::from(op == "impact"));
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn arkui_page_hint_withdraws_on_unproved_source_or_target_without_fallback() {
    let d = tempdir().unwrap();
    let root = d.path();
    let mut store = Store::memory().unwrap();
    seed(root, HOME);
    observe(root, &mut store, true);
    for changed in [
        HOME.replace("'pages/Detail'", "'pages/' + id"),
        HOME.replace("'pages/Detail'", "`pages/${id}`"),
        HOME.replace("'pages/Detail'", "'../pages/Detail'"),
        HOME.replace("'pages/Detail'", "'/pages/Detail'"),
        HOME.replace("'pages/Detail'", "'pages/Detail?x=1'"),
        HOME.replace("params: { id: id }", "url: 'pages/Detail'"),
        HOME.replace("params: { id: id }", "params: { id: id, id: id }"),
        HOME.replace("params: { id: id }", "...id"),
        HOME.replace("params: { id: id }", "params: { ...id }"),
        HOME.replace("url:", "[id]:"),
        HOME.replace("router.pushUrl", "router['pushUrl']"),
        HOME.replace("router.pushUrl", "router?.pushUrl"),
        HOME.replace("router.pushUrl", "if (id) router.pushUrl"),
        HOME.replace("router.pushUrl", "const alias = router; alias.pushUrl"),
        HOME.replace("import router", "import nav")
            .replace("router.pushUrl", "nav.pushUrl"),
        HOME.replace("'@ohos.router'", "'./router'"),
        HOME.replace("id: string", "router: string")
            .replace("id: id", "id: 'value'"),
        HOME.replace("@Component\n", ""),
    ] {
        assert_ne!(changed, HOME);
        put(root, HOME_PATH, &changed);
        observe(root, &mut store, false);
        put(root, HOME_PATH, HOME);
        observe(root, &mut store, true);
    }
    // The similarly named page in another module never substitutes for the
    // exact omitted or structurally unqualified same-module target.
    fs::remove_file(root.join(DETAIL_PATH)).unwrap();
    observe(root, &mut store, false);
    put(root, DETAIL_PATH, &DETAIL.replace("@Entry\n", ""));
    observe(root, &mut store, false);
    put(
        root,
        DETAIL_PATH,
        &DETAIL.replace("struct Detail", "struct Other"),
    );
    observe(root, &mut store, false);
    put(root, DETAIL_PATH, DETAIL);
    observe(root, &mut store, true);
    put(root, ".gitignore", &format!("{DETAIL_PATH}\n"));
    observe(root, &mut store, false);
    fs::remove_file(root.join(".gitignore")).unwrap();
    observe(root, &mut store, true);
}

#[cfg(target_os = "linux")]
#[test]
fn arkui_page_hint_rejects_manifest_or_alias_presence_without_source_change() {
    let d = tempdir().unwrap();
    let root = d.path();
    let mut store = Store::memory().unwrap();
    seed(root, HOME);
    const SHIM: &str = "export default { pushUrl() {} };\n";
    put(root, "shim.ts", SHIM);
    observe(root, &mut store, true);
    let revision = store.revision("r").unwrap().unwrap();
    for (path, data) in [
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"paths":{"@ohos.router":["./shim.ts"]}}}"#,
        ),
        (
            "entry/oh-package.json5",
            r#"{name:'entry',dependencies:{'@ohos.router':'file:../fake'}}"#,
        ),
        (
            "entry/src/main/ets/pages/oh-package.json5",
            r#"{name:'pages'}"#,
        ),
        ("package.json", r#"{"name":"example"}"#),
        ("entry/src/main/module.json5", r#"{module:{name:'entry'}}"#),
        ("AppScope/app.json5", r#"{app:{bundleName:'example'}}"#),
    ] {
        put(root, path, data);
        let without = observe(root, &mut store, false);
        assert_ne!(without.revision, revision);
        fs::remove_file(root.join(path)).unwrap();
        assert_eq!(observe(root, &mut store, true).revision, revision);
    }
    fs::create_dir(root.join("entry/oh_modules")).unwrap();
    observe(root, &mut store, false);
    fs::remove_dir(root.join("entry/oh_modules")).unwrap();
    observe(root, &mut store, true);
    for shadow in [
        "declare module '@ohos.router' { const fake: number; export default fake; }\n",
        "declare module '@ohos.\\u0072outer' { const fake: number; export default fake; }\n",
    ] {
        put(root, "shim.ts", shadow);
        observe(root, &mut store, false);
        put(root, "shim.ts", SHIM);
        assert_eq!(observe(root, &mut store, true).revision, revision);
    }
}

#[cfg(not(target_os = "linux"))]
#[test]
fn arkui_page_hint_abstains_without_held_source_identity() {
    let d = tempdir().unwrap();
    seed(d.path(), HOME);
    observe(d.path(), &mut Store::memory().unwrap(), false);
}
