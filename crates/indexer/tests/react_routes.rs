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
    for path in ["http.ts", "data.tsx", "View.ts"] {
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
        let seen = routes(&db.snapshot("r").unwrap().unwrap());
        match path {
            "http.ts" => assert!(!seen.contains_key("GET /v1/ready")),
            "data.tsx" => assert!(!seen.contains_key("/dashboard")),
            _ => assert!(seen["/dashboard"].is_empty()),
        }
    }
}
