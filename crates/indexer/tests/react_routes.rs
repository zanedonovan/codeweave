use cg_core::{GraphFile, Snapshot, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
fn run(st: &mut Store, root: &Path) -> Snapshot {
    cg_indexer::index(st, root, "sample", &Default::default()).unwrap();
    st.snapshot("sample").unwrap().unwrap()
}
fn routes(s: &Snapshot) -> BTreeMap<String, Vec<String>> {
    let names: BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.clone(), format!("{}:{}", f.path, n.name)))
        })
        .collect();
    let mut result = BTreeMap::new();
    for GraphFile { nodes, edges, .. } in &s.files {
        for n in nodes.iter().filter(|n| n.kind == "route") {
            let mut r = edges
                .iter()
                .filter(|e| e.source == n.id && e.kind == "references")
                .map(|e| names[&e.target].clone())
                .collect::<Vec<_>>();
            r.sort();
            result.insert(n.name.clone(), r);
        }
    }
    result
}
#[test]
fn actual_router_symbol_lexical_owner_and_component_export_define_the_route() {
    let root = tempfile::tempdir().unwrap();
    let put = |f: &str, s: &str| std::fs::write(root.path().join(f), s).unwrap();
    put("Home.tsx", "export function Home(){return null}\n");
    put("Decoy.tsx", "export function Home(){return null}\n");
    put("barrel.ts", "export {Home as Welcome} from './Home';\n");
    put(
        "Routes.tsx",
        r#"import {Route as R} from 'react-router-dom';
import {Route as F} from 'react-router-mock';
import {Welcome as H} from './barrel';
export function App(){return <><R path="/x" element={<H/>}/><R component={H} path='/legacy'/><R path='/spread' {...opts} component={H}/><F path='/fake' element={<H/>}/></>;}
export function Rebound(R){return <R path="/shadow" element={<H/>}/>;}
export function Local(H){return <R path="/local" element={<H/>}/>;}
export function Masked(){function R(){};return <R path="/nested-router" element={<H/>}/>;}
export function MaskedTarget(){class H{};return <R path="/nested-target" element={<H/>}/>;}
export function Dynamic(){return <R path={p} element={<H/>}/>;}
export function Dup(){return <R path='/first' path='/second' element={<H/>}/>;}
export function Separated(){return <><R path='/orphan'/><Other element={<H/>}/></>;}
"#,
    );
    let mut st = Store::memory().unwrap();
    let s = run(&mut st, root.path());
    assert_eq!(
        routes(&s),
        BTreeMap::from([
            ("/legacy".into(), vec!["Home.tsx:Home".into()]),
            ("/local".into(), vec![]),
            ("/nested-target".into(), vec![]),
            ("/x".into(), vec!["Home.tsx:Home".into()])
        ])
    );
    let f = s.files.iter().find(|f| f.path == "Routes.tsx").unwrap();
    let owner = &f.nodes.iter().find(|n| n.name == "App").unwrap().id;
    let target = &s
        .files
        .iter()
        .find(|f| f.path == "Home.tsx")
        .unwrap()
        .nodes
        .iter()
        .find(|n| n.name == "Home")
        .unwrap()
        .id;
    assert_eq!(
        f.edges
            .iter()
            .filter(|e| &e.source == owner && &e.target == target)
            .map(|e| e.kind.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from(["references"])
    );
    std::fs::remove_file(root.path().join("Home.tsx")).unwrap();
    assert!(routes(&run(&mut st, root.path()))
        .values()
        .all(|e| e.is_empty()));
}

const NEST: &str = r#"import {Controller as Api, Get as Read} from '@nestjs/common';
import * as Nest from '@nestjs/common';
@Api('v1')
export class Green {
  @Read('ready')
  ready() { return 'ok' }
}
@Nest.Controller('staff')
export class Other {
  @Nest.Post()
  ready() {}
}
"#;
const FACTORY: &str = r#"import {createBrowserRouter as make} from 'react-router-dom';
import * as rr from 'react-router';
import {View} from './View';
const first=make([{path:'/dashboard',element:<View/>}]);
const second=rr.createBrowserRouter([{path:'/login',Component:View}]);
"#;

#[test]
fn route_sites_use_real_imports_and_actual_member_or_component_not_other_name() {
    let dir = tempfile::tempdir().unwrap();
    let put = |p: &str, s: &str| std::fs::write(dir.path().join(p), s).unwrap();
    put("http.ts", NEST);
    put("data.tsx", FACTORY);
    put("View.ts", "export function View(){return null}");
    put("other.ts", "export function View(){return null}");
    let mut db = Store::memory().unwrap();
    let cold = run(&mut db, dir.path());
    let seen = routes(&cold);
    assert_eq!(
        seen,
        BTreeMap::from([
            ("/dashboard".into(), vec!["View.ts:View".into()]),
            ("/login".into(), vec!["View.ts:View".into()]),
            ("GET /v1/ready".into(), vec!["http.ts:ready".into()]),
            ("POST /staff".into(), vec!["http.ts:ready".into()])
        ]),
        "source nodes {:?}",
        cold.files
            .iter()
            .find(|f| f.path == "http.ts")
            .unwrap()
            .nodes
            .iter()
            .map(|n| (&n.qualified_name, n.start_line, n.end_line))
            .collect::<Vec<_>>()
    );
    let file = cold.files.iter().find(|f| f.path == "http.ts").unwrap();
    for (route, line, target) in [("GET /v1/ready", 5, 6), ("POST /staff", 10, 11)] {
        let r = file.nodes.iter().find(|n| n.name == route).unwrap();
        assert_eq!((r.start_line, r.start_column), (line, 2));
        assert_eq!(r.metadata["registrationVerified"], false);
        let edge = file
            .edges
            .iter()
            .find(|e| e.source == r.id && e.metadata["role"] == "decorates-declared-handler")
            .unwrap();
        assert_eq!(edge.kind, "references");
        assert_eq!(
            file.nodes
                .iter()
                .find(|n| n.id == edge.target)
                .unwrap()
                .start_line,
            target
        );
    }
    assert_eq!(cold.revision, run(&mut db, dir.path()).revision);
    put("http.ts", &NEST.replace("@nestjs/common", "local-mock"));
    put("data.tsx", &FACTORY.replace("react-router", "router-mock"));
    assert!(routes(&run(&mut db, dir.path())).is_empty());
}
#[test]
fn unknown_or_competing_sources_do_not_become_bound_routes() {
    let dir = tempfile::tempdir().unwrap();
    let put = |p: &str, s: &str| std::fs::write(dir.path().join(p), s).unwrap();
    put("amb.ts", "export * from './a';export * from './b';");
    for p in ["a.ts", "b.ts"] {
        put(p, "export function View(){return null}")
    }
    put(
        "x.tsx",
        r#"import {createBrowserRouter as bind} from 'react-router';
import type {createBrowserRouter as typed} from 'react-router';
import {createBrowserRouter as fake} from 'react-router-copy';
import {View} from './amb';
bind([{path:'/unresolved', Component:View}]);
bind([{path:'/spread', Component:View, ...opts}]);
bind([{path:'/dupe', Component:View, Component:Other}]);
bind([{path:'/getter',get Component(){return View}}]);
bind([{path:'/computed', [prop]:View}]);
bind([{path:'/both', element:<View/>, Component:View}]);
bind([{path:'/parts', Component:View},...others]);
typed([{path:'/type', Component:View}]);fake([{path:'/fake', Component:View}]);
function inner(bind){return bind([{path:'/shadow', Component:View}])}
"#,
    );
    put(
        "n.ts",
        r#"import {Controller as C, Get as G} from '@nestjs/common';
import type {Get as T} from '@nestjs/common';
import {Get as Fake} from 'nestjs-lookalike';
@C(dynamic) class Dynamic { @G('x') run(){} }
@C('a') class A { @T() t(){} @Fake() f(){} @G(a) variable(){} @G() @G('again') ambiguous(){} }
@C('b') @C('c') class C2 { @G() f() {} }
@C('mixed') @custom() class Mixed { @G() member() {} }
@C('z') class Stacked { @G(dynamic) @G('apparent') competing(){} @custom() @G('replaced') replaced(){} }
@C('c') class C3 { @G() static stat(){} @G() get val(){return 1} @G() dup(){} dup(){} }
function local(C){ @C() class Inner { @G() member() {} } return Inner; }
"#,
    );
    let s = run(&mut Store::memory().unwrap(), dir.path());
    assert_eq!(routes(&s), BTreeMap::from([("/unresolved".into(), vec![])]));
}
#[test]
fn explicit_syntax_has_original_utf16_and_does_not_assert_runtime() {
    let src = "/* 🌿 */ app.get('/ready', guard, handlers.serve)";
    let parsed = cg_indexer::route_candidates::inspect("express", "routes.ts", src).unwrap();
    let [n] = &parsed.nodes[..] else { panic!() };
    let [r] = &parsed.references[..] else {
        panic!()
    };
    assert_eq!(n.name, "GET /ready");
    assert_eq!(n.start_column, "/* 🌿 */ ".encode_utf16().count() as u32);
    assert_eq!(
        r.column,
        src[..src.find("serve").unwrap()].encode_utf16().count() as u32
    );
    assert_eq!(n.metadata["scope"], "syntaxCandidate");
    for (p, s) in [
        (
            "apps/nextjs-pages/x.tsx",
            "export default function Page(){return null}",
        ),
        (
            "src/pages/layout.config.tsx",
            "export default function Page(){return null}",
        ),
        ("src/pages/z.tsx", "export const Page=() => null"),
    ] {
        assert!(cg_indexer::route_candidates::inspect("react", p, s)
            .unwrap()
            .nodes
            .is_empty())
    }
}
#[test]
fn compiler_owned_router_controller_or_component_has_precedence() {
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
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("repo");
    std::fs::create_dir(&p).unwrap();
    for (name, src) in [
        ("http.ts", NEST),
        ("data.tsx", FACTORY),
        ("View.ts", "export function View(){return null}"),
    ] {
        std::fs::write(p.join(name), src).unwrap();
    }
    for (f, data) in [
        (
            "package.json",
            r#"{"dependencies":{"@sveltejs/kit":"2.20.8"}}"#,
        ),
        (
            "src/routes/login/+page.svelte",
            "<script>export let data;</script>",
        ),
        (
            "src/routes/login/+page.server.js",
            "export const load = () => ({})",
        ),
    ] {
        let path = p.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }
    for path in [
        "http.ts",
        "data.tsx",
        "View.ts",
        "src/routes/login/+page.svelte",
        "src/routes/login/+page.server.js",
    ] {
        let artifact = dir.path().join("overlay.scip");
        std::fs::write(
            &artifact,
            Artifact {
                docs: vec![Doc {
                    path: path.into(),
                    text: std::fs::read_to_string(p.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut db = Store::memory().unwrap();
        cg_indexer::index(
            &mut db,
            &p,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        let snapshot = db.snapshot("r").unwrap().unwrap();
        let data_edges = snapshot
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["synthesizedBy"] == "sveltekit-page-data")
            .count();
        assert_eq!(
            data_edges,
            if path.starts_with("src/routes/") {
                0
            } else {
                1
            }
        );
        let seen = routes(&snapshot);
        match path {
            "http.ts" => assert!(!seen.contains_key("GET /v1/ready")),
            "data.tsx" => assert!(!seen.contains_key("/dashboard")),
            "View.ts" => assert!(seen["/dashboard"].is_empty()),
            _ => (),
        }
    }
}

const MOUNT_ROOT: &str = include_str!("../../../verification/framework21/runtime/root.ts");
const MOUNT_FEATURE: &str = include_str!("../../../verification/framework21/runtime/features.ts");
const MOUNT_CTL: &str = include_str!("../../../verification/framework21/runtime/controllers.ts");
const MOUNT_PKG: &str = include_str!("../../../verification/framework21/runtime/package.json");
fn mount_project(p: &Path) {
    for (n, b) in [
        ("root.ts", MOUNT_ROOT),
        ("features.ts", MOUNT_FEATURE),
        ("controllers.ts", MOUNT_CTL),
        ("package.json", MOUNT_PKG),
    ] {
        std::fs::write(p.join(n), b).unwrap()
    }
}
fn mounted(st: &Store) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for k in ["GET /v1/quote", "GET /users/:id"] {
        let v = st
            .query(Some("sample"), "node", &serde_json::json!({"symbol":k}))
            .unwrap();
        if let Some(hint) = v["nodes"][0].get("declaredMount") {
            assert_eq!(hint["runtimeVerified"], false);
            assert_eq!(hint["sourceFile"], "root.ts");
            out.insert(k.into(), hint["path"].as_str().unwrap().into());
        }
    }
    out
}
#[test]
fn mount_navigation_keeps_bare_handler_and_fails_closed_for_source_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    mount_project(p);
    let mut st = Store::memory().unwrap();
    let expected = BTreeMap::from([
        ("GET /v1/quote".into(), "/admin/v1/quote".into()),
        ("GET /users/:id".into(), "/admin/teams/users/:id".into()),
    ]);
    let first = run(&mut st, p);
    assert_eq!(mounted(&st), expected);
    let bare = routes(&first);
    let test = |st: &mut Store, s: &str, f: &str, expect: &BTreeMap<String, String>| {
        std::fs::write(p.join(f), s).unwrap();
        let snapshot = run(st, p);
        assert_eq!(&mounted(st), expect, "changed {f}: {s}");
        snapshot
    };
    let none = BTreeMap::new();
    for s in [
        MOUNT_ROOT.replace(".register(", ".forChild("),
        MOUNT_ROOT.replace("'admin'", "getPath()"),
        MOUNT_ROOT.replace("path:'admin'", "path:'admin',...opts"),
        MOUNT_ROOT.replace("path:'admin'", "path:'admin',path:'x'"),
        MOUNT_ROOT.replace("from '@nestjs/core'", "from './mock'"),
        MOUNT_ROOT.replace("RM.register", "RouterModule.register"),
        MOUNT_ROOT.replace("Module } from", "Module as Different } from"),
        MOUNT_ROOT.replace("Module({ imports", "Module({ providers: [Other], imports"),
        MOUNT_ROOT.replace("BillingModule, Users,", ""),
        format!("{MOUNT_ROOT}\nRM.register=()=>null;"),
        MOUNT_ROOT.replace("class App", "class RM"),
    ] {
        let _ = test(&mut st, &s, "root.ts", &none);
    }
    let users = BTreeMap::from([("GET /users/:id".into(), "/admin/teams/users/:id".into())]);
    test(
        &mut st,
        &MOUNT_ROOT.replace("]}])", "]},{ path:'other',module:BillingModule}])"),
        "root.ts",
        &users,
    );
    test(&mut st, MOUNT_ROOT, "root.ts", &expected);
    std::fs::write(p.join("features.tsx"), MOUNT_FEATURE).unwrap();
    run(&mut st, p);
    assert!(mounted(&st).is_empty());
    std::fs::remove_file(p.join("features.tsx")).unwrap();
    let restored = run(&mut st, p);
    assert_eq!(mounted(&st), expected);
    assert_eq!(routes(&restored), bare);
    std::fs::write(
        p.join("barrel.ts"),
        "export { BillingModule, UserModule } from './features';",
    )
    .unwrap();
    test(
        &mut st,
        &MOUNT_ROOT.replace("'./features'", "'./barrel'"),
        "root.ts",
        &none,
    );
    test(&mut st, MOUNT_ROOT, "root.ts", &expected);
    for cfg in [
        r#"{"extends":"./other.json"}"#,
        r#"{"compilerOptions":{"paths":{"@nestjs/core":["./lookalike"]}}}"#,
    ] {
        test(&mut st, cfg, "tsconfig.json", &none);
    }
    test(&mut st, "{}", "tsconfig.json", &expected);
    test(
        &mut st,
        &MOUNT_PKG.replace("11.1.3", "npm:lookalike@11.1.3"),
        "package.json",
        &none,
    );
    test(&mut st, MOUNT_PKG, "package.json", &expected);
    // Two declaration files with identical symbol spellings but different nearest package ownership.
    std::fs::create_dir(p.join("sub")).unwrap();
    std::fs::write(p.join("sub/package.json"), MOUNT_PKG).unwrap();
    std::fs::write(
        p.join("sub/features.ts"),
        MOUNT_FEATURE.replace("'./controllers'", "'../controllers'"),
    )
    .unwrap();
    test(
        &mut st,
        &MOUNT_ROOT.replace("'./features'", "'./sub/features'"),
        "root.ts",
        &none,
    );
}
#[test]
fn builtin_framework_names_are_source_candidates_only_and_dynamic_middle_segments_are_not_dropped()
{
    use cg_indexer::route_candidates::{inspect, nest_source_signal};
    let v = |p, s| {
        inspect("vapor", p, s)
            .unwrap()
            .nodes
            .iter()
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        v("r.swift", "app.get(\"users\", use: read)\n"),
        ["GET /users"]
    );
    for s in [
        "router.get(\"users\", User.parameter, \"edit\", use: self.edit)",
        "/* app.get(\"fake\", use: fake) */",
        "driver.get(\"key\", use: load)",
        "app.get(\"a/b\", use: read)",
        "app.get(name, use: read)",
        "router.grouped(\"x\")",
    ] {
        assert!(v("r.swift", s).is_empty(), "{s}")
    }
    for p in [
        "src/routes/part/not+page.svelte",
        "src/routes/parts/[slug]/+page.svelte",
        "foo/+page.svelte",
    ] {
        assert!(inspect("svelte", p, "").unwrap().nodes.is_empty(), "{p}")
    }
    assert_eq!(
        inspect("svelte", "src/routes/user/+page.svelte", "")
            .unwrap()
            .nodes[0]
            .name,
        "/user"
    );
    let x = inspect(
        "astro",
        "src/pages/p.astro",
        "---\nimport { getEntry } from 'astro:content';\nconst p = Astro.props;\n---\n<div/>",
    )
    .unwrap();
    assert_eq!(
        x.references
            .iter()
            .map(|r| (r.line, r.reference_name.as_str()))
            .collect::<Vec<_>>(),
        [(2, "astro:content"), (3, "Astro.props")]
    );
    assert!(inspect(
        "astro",
        "src/pages/p.astro",
        "---\nconst Astro = local;\nconst p = Astro.props;\n---\n"
    )
    .unwrap()
    .references
    .is_empty());
    assert!(nest_source_signal("p.controller.ts", "@Controller('x')\nexport class C {}").unwrap());
    assert!(
        !nest_source_signal("p.controller.ts", "// @Controller('x')\nexport class C {}").unwrap()
    );
}

#[test]
fn swiftpm_wrapper_observations_require_real_target_unique_type_and_declaration_source() {
    const PKG:&str="// swift-tools-version: 5.9\nimport PackageDescription\nlet package = Package(name: \"Demo\", targets: [.target(name: \"M\"), .target(name: \"Other\")])\n";
    const WRAP: &str = "@propertyWrapper public struct Label<T> { public var wrappedValue: T }\n";
    const VIA:&str="@propertyWrapper struct Via { var wrappedValue: Int\n init(through: Pivot.Type) { wrappedValue = 0 }\n}\n";
    const USER:&str="struct Command {\n @Label var title: String\n @Via(through: Pivot.self) var count: Int\n}\n";
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    for x in ["Sources/M", "Sources/Other"] {
        std::fs::create_dir_all(p.join(x)).unwrap();
    }
    let put = |n: &str, s: &str| std::fs::write(p.join(n), s).unwrap();
    for (n, s) in [
        ("Sources/M/Use.swift", USER),
        ("Sources/M/A.swift", WRAP),
        ("Sources/M/B.swift", VIA),
        ("Sources/M/C.swift", "struct Pivot {}"),
        ("Sources/Other/Decoy.swift", WRAP),
    ] {
        put(n, s);
    }
    let mut st = Store::memory().unwrap();
    let facts = |st: &mut Store| {
        let s = run(st, p);
        let mut ret = Vec::new();
        for f in &s.files {
            for e in &f.edges {
                if e.metadata["synthesizedBy"] != "swiftpm-wrapper-type" {
                    continue;
                }
                assert_eq!(e.metadata["runtimeVerified"], false);
                assert_eq!(e.kind, "references");
                let nodes: Vec<_> = s
                    .files
                    .iter()
                    .flat_map(|x| &x.nodes)
                    .filter(|n| n.id == e.target || n.id == e.source)
                    .collect();
                assert_eq!(nodes.len(), 2);
                let src = nodes.iter().find(|n| n.id == e.source).unwrap();
                let dst = nodes.iter().find(|n| n.id == e.target).unwrap();
                assert_eq!(src.name, "Command");
                assert_eq!(src.file_path, "Sources/M/Use.swift");
                ret.push((dst.file_path.clone(), e.line.unwrap(), e.column.unwrap()));
            }
        }
        ret.sort();
        ret
    };
    assert!(facts(&mut st).is_empty());
    put("Package.swift", PKG);
    let yes = vec![
        ("Sources/M/A.swift".to_owned(), 2, 2),
        ("Sources/M/B.swift".to_owned(), 3, 2),
        ("Sources/M/C.swift".to_owned(), 3, 15),
    ];
    assert_eq!(facts(&mut st), yes);
    for x in [
        PKG.replace(".target(name: \"M\")", ".target(name: \"Replacement\")"),
        PKG.replace(".target(name: \"Other\")", ".target(name: \"M\")"),
        PKG.replace("name: \"M\"", "name: \"M\", path: \"Elsewhere\""),
        PKG.replace("PackageDescription", "FakeDescription"),
    ] {
        put("Package.swift", &x);
        assert!(facts(&mut st).is_empty());
    }
    put("Package.swift", PKG);
    put("Sources/M/D.swift", "struct Label {}");
    assert_eq!(facts(&mut st), yes[1..]);
    put("Sources/M/D.swift", "typealias Label = Wrong");
    assert!(facts(&mut st).is_empty());
    std::fs::remove_file(p.join("Sources/M/D.swift")).unwrap();
    put(
        "Sources/M/A.swift",
        "public struct Label { public var wrappedValue: String }",
    );
    assert_eq!(facts(&mut st), yes[1..]);
    put("Sources/M/A.swift", WRAP);
    put("Sources/M/Use.swift", &format!("import Unverified\n{USER}"));
    assert!(facts(&mut st).is_empty());
    put("Sources/M/Use.swift", USER);
    assert_eq!(facts(&mut st), yes);
    std::fs::create_dir_all(p.join("Sources/M/pieces/Sources")).unwrap();
    put("Sources/M/pieces/Sources/D.swift", "struct Pivot {}");
    assert!(facts(&mut st).is_empty());
    std::fs::remove_file(p.join("Sources/M/pieces/Sources/D.swift")).unwrap();
    assert_eq!(facts(&mut st), yes);
}
#[test]
fn sveltekit_data_stays_with_its_own_declared_server_export_and_retracts() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let put = |n: &str, s: &str| {
        let v = p.join(n);
        std::fs::create_dir_all(v.parent().unwrap()).unwrap();
        std::fs::write(v, s).unwrap()
    };
    let pkg = r#"{"devDependencies":{"@sveltejs/kit":"2.20.8"}}"#;
    let page = "<script>export let data;</script>\n<h1>{data.title}</h1>";
    let loader = "export function load(){return {title:'x'}}";
    let x = "src/routes/login/+page.svelte";
    let y = "src/routes/register/+page.svelte";
    let a = "src/routes/login/+page.server.js";
    let b = "src/routes/register/+page.server.ts";
    for (f, s) in [
        (x, page),
        (
            y,
            "<script>let { data } = $props();</script><p>{data.title}</p>",
        ),
        (a, loader),
        (b, "export const load = () => ({title:'y'});"),
    ] {
        put(f, s);
    }
    let mut store = Store::memory().unwrap();
    let inspect = |store: &mut Store| {
        let s = run(store, p);
        let mut out = Vec::new();
        for file in &s.files {
            for e in &file.edges {
                if e.metadata["synthesizedBy"] != "sveltekit-page-data" {
                    continue;
                }
                assert_eq!(e.source, format!("file:{}", file.path));
                assert_eq!(e.kind, "references");
                assert_eq!(e.metadata["runtimeVerified"], false);
                let guess = e.metadata["targetFile"].as_str().unwrap();
                let dest = s.files.iter().find(|f| f.path == guess).unwrap();
                assert!(dest
                    .nodes
                    .iter()
                    .any(|n| n.id == e.target && n.name == "load"));
                out.push((file.path.clone(), guess.to_owned()));
            }
        }
        out.sort();
        out
    };
    let yes = vec![(x.to_owned(), a.to_owned()), (y.to_owned(), b.to_owned())];
    assert!(inspect(&mut store).is_empty());
    put("package.json", pkg);
    assert_eq!(inspect(&mut store), yes);
    for (f, s) in [
        (x, "<script context='module'>export let data;</script>"),
        (x, "<script>const data = null;</script>"),
        (a, "export {load} from './other.js';"),
        (a, "export default function load(){}"),
        (a, "function load(){}"),
        (a, "export const load = 123;"),
    ] {
        put(f, s);
        assert_eq!(inspect(&mut store), yes[1..]);
        put(x, page);
        put(a, loader);
    }
    for f in [
        "src/routes/login/+page.server.ts",
        "src/routes/login/+page.js",
        "src/routes/login/+page@group.svelte",
        "src/routes/login/+page@.svelte",
        "src/routes/login/package.json",
    ] {
        put(f, "{}");
        assert_eq!(inspect(&mut store), yes[1..]);
        std::fs::remove_file(p.join(f)).unwrap();
    }
    put("svelte.config.js", "export default {};");
    assert_eq!(inspect(&mut store), yes);
    for cfg in [
        "export default {kit:{files:{routes:'custom'}}}",
        "export default dynamic();",
    ] {
        put("svelte.config.js", cfg);
        assert!(inspect(&mut store).is_empty());
    }
    std::fs::remove_file(p.join("svelte.config.js")).unwrap();
    put("package.json", &pkg.replace("2.20.8", "npm:fake@2.20.8"));
    assert!(inspect(&mut store).is_empty());
    put("package.json", pkg);
    assert_eq!(inspect(&mut store), yes);
}

#[path = "react_routes/express_candidates.rs"]
mod express_candidates;
#[cfg(target_os = "linux")]
#[path = "react_routes/express_publication.rs"]
mod express_publication;

#[test]
fn sveltekit_exact_generated_page_and_server_types_remain_route_local() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let put = |name: &str, source: &str| {
        let path = p.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    };
    let package = r#"{"devDependencies":{"@sveltejs/kit":"2.20.8"}}"#;
    let plain_page = "<script>export let data;</script>\n<h1>{data.title}</h1>\n";
    let typed_page = "<script lang=\"ts\">\nimport type { PageData } from './$types';\nexport let data: PageData;\n</script>\n<h1>{data.title}</h1>\n";
    let plain_loader = "export function load(){return {title:'x'}}\n";
    let typed_loader = "import type { PageServerLoad } from './$types';\nexport const load: PageServerLoad = () => ({title:'x'});\n";
    let routes = [
        (
            "plain",
            plain_page,
            "+page.server.js",
            plain_loader,
            (1, 19),
            (1, 16),
        ),
        (
            "typed-page",
            typed_page,
            "+page.server.js",
            plain_loader,
            (3, 11),
            (1, 16),
        ),
        (
            "typed-loader",
            plain_page,
            "+page.server.ts",
            typed_loader,
            (1, 19),
            (2, 13),
        ),
        (
            "both",
            typed_page,
            "+page.server.ts",
            typed_loader,
            (3, 11),
            (2, 13),
        ),
    ];
    for (route, page, loader_name, loader, _, _) in routes {
        put(&format!("src/routes/{route}/+page.svelte"), page);
        put(&format!("src/routes/{route}/{loader_name}"), loader);
    }
    let mut store = Store::memory().unwrap();
    let read = |s: &cg_core::Snapshot| {
        let mut found = std::collections::BTreeMap::new();
        for f in &s.files {
            for edge in f
                .edges
                .iter()
                .filter(|e| e.metadata["synthesizedBy"] == "sveltekit-page-data")
            {
                let route = f
                    .path
                    .strip_prefix("src/routes/")
                    .unwrap()
                    .strip_suffix("/+page.svelte")
                    .unwrap();
                let &(name, _, loader_name, _, site, target) =
                    routes.iter().find(|r| r.0 == route).unwrap();
                let target_file = format!("src/routes/{name}/{loader_name}");
                let df = s.files.iter().find(|g| g.path == target_file).unwrap();
                let n = df.nodes.iter().find(|n| n.id == edge.target).unwrap();
                assert_eq!(n.name, "load");
                assert_eq!(edge.source, format!("file:{}", f.path));
                assert_eq!(edge.kind, "references");
                assert_eq!(edge.provenance, "heuristic");
                assert_eq!(edge.metadata["basis"], "declared-server-loader");
                assert_eq!(edge.metadata["runtimeVerified"], false);
                assert_eq!((edge.line, edge.column), (Some(site.0), Some(site.1)));
                assert_eq!(edge.metadata["targetFile"], target_file);
                assert_eq!(edge.metadata["targetLine"], target.0);
                assert_eq!(edge.metadata["targetColumn"], target.1);
                assert!(found.insert(route.to_owned(), edge.clone()).is_none());
            }
        }
        found
    };
    let check = |db: &mut Store, expected: &[&str]| {
        let warm = run(db, p);
        let fresh = run(&mut Store::memory().unwrap(), p);
        let a = read(&warm);
        let b = read(&fresh);
        assert_eq!(warm.revision, fresh.revision);
        assert_eq!(a, b);
        assert_eq!(a.keys().map(String::as_str).collect::<Vec<_>>(), expected);
        warm.revision
    };
    assert!(read(&run(&mut store, p)).is_empty());
    put("package.json", package);
    let all = ["both", "plain", "typed-loader", "typed-page"];
    let other = ["plain", "typed-loader", "typed-page"];
    let original = check(&mut store, &all);
    assert_eq!(check(&mut store, &all), original);
    let page = "src/routes/both/+page.svelte";
    let loader = "src/routes/both/+page.server.ts";
    let page_negatives = [
        typed_page.replace("import type", "import"),
        typed_page
            .replace("{ PageData }", "{ PageData as PD }")
            .replace(": PageData", ": PD"),
        typed_page.replace("./$types", "./other"),
        typed_page.replace("{ PageData }", "{ PageData, Other }"),
        typed_page.replace(
            "import type { PageData } from './$types';",
            "import { type PageData } from './$types';",
        ),
        typed_page.replace(": PageData", ""),
        typed_page.replace(": PageData", ": string"),
        typed_page.replace(": PageData", ": Promise<PageData>"),
        typed_page.replace(
            "export let data: PageData;",
            "export let data: PageData, other = 0;",
        ),
        typed_page.replace(
            "export let data: PageData;",
            "export let data: PageData = {} as PageData;",
        ),
        typed_page.replace(
            "export let data: PageData;",
            "const extra = 1;\nexport let data: PageData;",
        ),
        typed_page.replace(
            "export let data: PageData;",
            "let { data }: { data: PageData } = $props();",
        ),
    ];
    for bad in page_negatives {
        put(page, &bad);
        check(&mut store, &other);
        put(page, typed_page);
        check(&mut store, &all);
    }
    let loader_negatives = [
        typed_loader.replace("import type", "import"),
        typed_loader
            .replace("{ PageServerLoad }", "{ PageServerLoad as PSL }")
            .replace(": PageServerLoad", ": PSL"),
        typed_loader.replace("./$types", "./other"),
        typed_loader.replace("{ PageServerLoad }", "{ PageServerLoad, Other }"),
        typed_loader.replace(": PageServerLoad", ""),
        typed_loader.replace(": PageServerLoad", ": () => {title: string}"),
        typed_loader.replace(": PageServerLoad", ": Promise<PageServerLoad>"),
        typed_loader.replace(
            "export const load: PageServerLoad = () => ({title:'x'});",
            "export const load: PageServerLoad = 1 as unknown as PageServerLoad;",
        ),
        typed_loader.replace(
            "export const load: PageServerLoad = () => ({title:'x'});",
            "export function load(){return {title:'x'}}",
        ),
        typed_loader.replace("export const load:", "const extra = 1;\nexport const load:"),
    ];
    for bad in loader_negatives {
        put(loader, &bad);
        check(&mut store, &other);
        put(loader, typed_loader);
        check(&mut store, &all);
    }
    put("src/routes/both/+page.server.js", plain_loader);
    check(&mut store, &other);
    std::fs::remove_file(p.join("src/routes/both/+page.server.js")).unwrap();
    assert_eq!(check(&mut store, &all), original);
    // Existing no-import annotation behavior and physical declaration positions stay unchanged.
    put(
        page,
        &typed_page.replace("import type { PageData } from './$types';", "// no import"),
    );
    check(&mut store, &all);
    put(page, typed_page);
    put(
        loader,
        &typed_loader.replace(
            "import type { PageServerLoad } from './$types';",
            "// no import",
        ),
    );
    check(&mut store, &all);
    put(loader, typed_loader);
    assert_eq!(check(&mut store, &all), original);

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
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let overlay = tempfile::tempdir().unwrap();
    for path in [page, loader] {
        let artifact = overlay.path().join("overlay.scip");
        std::fs::write(
            &artifact,
            Artifact {
                docs: vec![Doc {
                    path: path.into(),
                    text: std::fs::read_to_string(p.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut db = Store::memory().unwrap();
        cg_indexer::index(
            &mut db,
            p,
            "sample",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            read(&db.snapshot("sample").unwrap().unwrap())
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            other
        );
    }

    // A real local generated-module competitor must block only the route relying on it.
    for name in ["$types.ts", "$Types.d.ts", "$types"] {
        let path = format!("src/routes/both/{name}");
        put(&path, "export type PageData = unknown;");
        check(&mut store, &other);
        std::fs::remove_file(p.join(&path)).unwrap();
        assert_eq!(check(&mut store, &all), original);
    }
    put(".ignore", "src/routes/both/$types.ts\n");
    put(
        "src/routes/both/$types.ts",
        "export type PageData = unknown;",
    );
    let ignored = run(&mut store, p);
    assert!(
        !ignored
            .files
            .iter()
            .any(|f| f.path == "src/routes/both/$types.ts")
    );
    assert_eq!(
        read(&ignored)
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        other
    );
    check(&mut store, &other);
    std::fs::remove_file(p.join("src/routes/both/$types.ts")).unwrap();
    check(&mut store, &all);
    std::fs::remove_file(p.join(".ignore")).unwrap();
    assert_eq!(check(&mut store, &all), original);
    put(
        "src/routes/plain/$types.ts",
        "export type PageData = unknown;",
    );
    check(&mut store, &all);
    std::fs::remove_file(p.join("src/routes/plain/$types.ts")).unwrap();
    put(
        "src/routes/both/$types-helper.ts",
        "export type PageData = unknown;",
    );
    check(&mut store, &all);
    std::fs::remove_file(p.join("src/routes/both/$types-helper.ts")).unwrap();
    std::fs::create_dir(p.join("src/routes/both/$types")).unwrap();
    check(&mut store, &other);
    std::fs::remove_dir(p.join("src/routes/both/$types")).unwrap();
    assert_eq!(check(&mut store, &all), original);
    std::fs::remove_file(p.join("package.json")).unwrap();
    check(&mut store, &[]);
    put("package.json", package);
    assert_eq!(check(&mut store, &all), original);
}
