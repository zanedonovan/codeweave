//! Source-grounded JSX graph and public navigation; JSX never becomes an imperative call.
use cg_core::{Snapshot, Store};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
fn put(p: &Path, f: &str, s: &str) {
    let p = p.join(f);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn inputs(prefix: &str) -> BTreeMap<String, String> {
    let x: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_str(include_str!("fixtures/jsx_render/original.json")).unwrap();
    x.into_iter()
        .find(|(k, _)| k.starts_with(prefix))
        .unwrap()
        .1
}
fn setup(p: &Path, prefix: &str) {
    for (f, s) in inputs(prefix) {
        put(p, &f, &s)
    }
}
fn index(st: &mut Store, p: &Path) -> Snapshot {
    cg_indexer::index(st, p, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn kinds(g: &Snapshot, k: &str) -> BTreeSet<String> {
    g.files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.kind == k)
        .map(|n| n.name.clone())
        .collect()
}
fn forms(g: &Snapshot) -> Vec<(String, String, String, u32, u32, String)> {
    let ids: BTreeMap<_, _> = g
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, &n.name))
        .collect();
    g.files
        .iter()
        .flat_map(|f| &f.edges)
        .map(|e| {
            (
                ids[&e.source].clone(),
                ids[&e.target].clone(),
                e.kind.clone(),
                e.line.unwrap_or(0),
                e.column.unwrap_or(0),
                e.metadata["synthesizedBy"].as_str().unwrap_or("").into(),
            )
        })
        .collect()
}
fn mounted(g: &Snapshot) -> Vec<(String, String)> {
    forms(g)
        .into_iter()
        .filter(|x| x.5 == "jsx-render")
        .map(|x| {
            assert_eq!(x.2, "references");
            (x.0, x.1)
        })
        .collect()
}
fn names(q: &Value) -> BTreeSet<String> {
    q["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["name"].as_str().map(str::to_string))
        .collect()
}
#[test]
fn original_hoc_kinds_on_literal_and_corrected_imports_noncomponents_and_body() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let mut st = Store::memory().unwrap();
    setup(p, "classifies");
    let s = inputs("classifies").remove("ui.tsx").unwrap();
    let original = index(&mut st, p);
    assert_eq!(
        kinds(&original, "component"),
        BTreeSet::from(["Button", "Boxed", "Wrapped"].map(String::from))
    );
    let expected = ["Bare", "Card", "Named", "Rewrapped"].map(String::from);
    assert!(expected
        .iter()
        .all(|n| kinds(&original, "constant").contains(n)));
    put(
        p,
        "ui.tsx",
        &format!("import {{memo,forwardRef}} from 'react';\n{s}"),
    );
    let corrected = index(&mut st, p);
    assert_eq!(
        kinds(&corrected, "component"),
        BTreeSet::from(
            [
                "Button",
                "Bare",
                "Card",
                "Named",
                "Rewrapped",
                "Boxed",
                "Wrapped"
            ]
            .map(String::from)
        )
    );
    fs::remove_file(p.join("ui.tsx")).unwrap();
    setup(p, "captures");
    setup(p, "does not");
    let g = index(&mut st, p);
    assert_eq!(kinds(&g, "component"), BTreeSet::from(["Widget".into()]));
    for k in ["Config", "Client", "Styles", "Total", "Theme", "cache"] {
        assert!(kinds(&g, "constant").contains(k));
    }
    assert!(forms(&g)
        .iter()
        .any(|e| e.0 == "Widget" && e.1 == "useThing" && e.2 == "calls" && e.3 == 4));
}
#[test]
fn original_jsx_navigation_route_dedup_and_public_callers_impact() {
    for (case, child, owner) in [
        ("emits", "Button", "Page"),
        ("indexes", "Home", "AppRoutes"),
    ] {
        let t = tempfile::tempdir().unwrap();
        setup(t.path(), case);
        let mut st = Store::memory().unwrap();
        let g = index(&mut st, t.path());
        let es = forms(&g);
        let hits: Vec<_> = es.iter().filter(|e| e.0 == owner && e.1 == child).collect();
        assert_eq!(hits.len(), 1, "{es:?}");
        assert_eq!((&*hits[0].2, &*hits[0].5), ("references", "jsx-render"));
        for tool in ["callers", "impact"] {
            let got = st.query(Some("r"), tool, &json!({"symbol":child})).unwrap();
            assert!(names(&got).contains(owner), "{tool}: {got}");
        }
        if case == "indexes" {
            assert!(es
                .iter()
                .any(|e| e.0 == "/home" && e.1 == "Home" && e.2 == "references"));
        }
    }
}
#[test]
fn scoped_alias_reexport_namespace_and_owner_do_not_match_wrong_or_shadowed_names() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path();
    let mut st = Store::memory().unwrap();
    put(p,"button.tsx","import {forwardRef as wrap, memo as cache} from 'react';\nimport s from 'styled-components';\nexport const Button=wrap((_p,_r)=><i/>);\nexport const Double=cache(Button);\nexport const Styled=s.div`color:red`;\nexport const Wrapped=s(Button)`color:red`;\nfunction Over(){return <i/>}\nOver=notAComponent;\nexport const Stale=cache(Over);\nfunction Swapped(){return <i/>}\n[Swapped]=[changed];\nexport const AlsoStale=cache(Swapped);\nfunction Remapped(){return <i/>}\n({a:Remapped}=changed);\nexport const Shape=cache(Remapped);\n");
    put(p, "decoy.tsx", "export function Button(){return null}");
    put(p, "barrel.ts", "export {Button as View} from './button';");
    put(p,"fake.tsx","import {memo as cache} from 'unrelated-react';\nimport type {forwardRef as wrap} from 'react';\nexport const Fake=cache(()=>null), TypeOnly=wrap(()=>null);");
    put(
        p,
        "page.tsx",
        r#"import * as UI from './barrel';import {View as H} from './barrel';import {memo as save} from 'react';
export function Alias(){return <H/>;}
export function Namespace(){return <UI.View/>;}
export const Shell=save(()=> <H/>);
export function Param(H){return <H/>;}
export function Nested(){function H(){};return <H/>;}
export function Block(){const H = notOurComponent;return <H/>;}
export function Hidden(){let el=<H/>;return null;}
export function Logs(){return log(<H/>);}
export function Sequence(){return (<H/>,null);}
export function Not(){return !!<H/>;}
export function Test(){return <H/>? 1:2;}
export function Choice(ok){return ok ? <H/> : null;}
export function Last(){return (sideEffect(), <H/>);}
export function Comments(){return "<H/>";}
"#,
    );
    put(p,"rebound.tsx","function Foo(){return <b/>} function Bar(){return null};[Foo]=[next];({a:Bar}=next);export function Stales(){return <><Foo/><Bar/></>}");
    let g = index(&mut st, p);
    assert_eq!(
        kinds(&g, "component"),
        BTreeSet::from(["Button", "Double", "Styled", "Wrapped", "Shell"].map(String::from))
    );
    let target_files: BTreeMap<_, _> = g
        .files
        .iter()
        .flat_map(|f| f.nodes.iter().map(|n| (&n.id, &f.path)))
        .collect();
    for e in g
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "jsx-render")
    {
        assert_eq!(target_files[&e.target], "button.tsx");
    }
    let set: BTreeSet<_> = mounted(&g).into_iter().collect();
    assert_eq!(
        set,
        BTreeSet::from(
            ["Alias", "Namespace", "Shell", "Choice", "Last"].map(|o| (o.into(), "Button".into()))
        )
    );
    fs::remove_file(p.join("button.tsx")).unwrap();
    assert!(mounted(&index(&mut st, p)).is_empty());
}

#[test]
fn ambiguity_unbound_and_compiler_owned_endpoints_are_not_jsx_evidence() {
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
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("repo");
    setup(&root, "emits");
    let cases = [
        ("decoy.tsx", "export function Button(){return <i/>}"),
        (
            "barrel.ts",
            "export * from './button';export * from './decoy';",
        ),
        (
            "ambig.tsx",
            "import {Button} from './barrel';export function Ambiguous(){return <Button/>}",
        ),
        ("unbound.tsx", "export function Unbound(){return <Button/>}"),
        (
            "type.tsx",
            "import type {Button} from './button';export function TypeOnly(){return <Button/>}",
        ),
    ];
    for (f, s) in cases {
        put(&root, f, s);
    }
    assert_eq!(
        mounted(&index(&mut Store::memory().unwrap(), &root)),
        [("Page".into(), "Button".into())]
    );
    for path in ["page.tsx", "button.tsx"] {
        let artifact = tmp.path().join("input.scip");
        let mut db = Store::memory().unwrap();
        fs::write(
            &artifact,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(root.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        cg_indexer::index(
            &mut db,
            &root,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            mounted(&db.snapshot("r").unwrap().unwrap()).is_empty(),
            "{path}"
        );
    }
}
#[test]
fn route_retains_static_element_reference_when_component_body_is_not_available() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    setup(root, "indexes");
    put(
        root,
        "Home.tsx",
        "export function Home(){return renderAtRuntime()}",
    );
    let g = index(&mut Store::memory().unwrap(), root);
    let es = forms(&g);
    for o in ["AppRoutes", "/home"] {
        let hits: Vec<_> = es.iter().filter(|e| e.0 == o && e.1 == "Home").collect();
        assert_eq!(hits.len(), 1, "{o}: {hits:?}");
        assert_eq!(hits[0].2, "references");
        assert_ne!(hits[0].5, "jsx-render");
    }
}
