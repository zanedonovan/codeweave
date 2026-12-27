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

    // The newly admitted nested renderer uses the same canonical source/target
    // precedence as ordinary JSX. Covering the wrapper file with SCIP must
    // withhold both external mounts and nested child mounts; covering only the
    // caller must leave the independently owned nested child mounts intact.
    let nested = tmp.path().join("nested");
    put(&nested, "button.tsx", NESTED_HOC_BUTTON);
    put(&nested, "page.tsx", NESTED_HOC_PAGE);
    for (path, expected) in [
        ("button.tsx", BTreeSet::new()),
        (
            "page.tsx",
            BTreeSet::from([
                ("Button".into(), "Child".into()),
                ("Other".into(), "Child".into()),
            ]),
        ),
    ] {
        let artifact = tmp.path().join("nested-input.scip");
        fs::write(
            &artifact,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(nested.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut db = Store::memory().unwrap();
        cg_indexer::index(
            &mut db,
            &nested,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            mounted(&db.snapshot("r").unwrap().unwrap())
                .into_iter()
                .collect::<BTreeSet<_>>(),
            expected,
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

const NESTED_HOC_BUTTON: &str = include_str!("fixtures/jsx_render/nested/button.tsx");
const NESTED_HOC_PAGE: &str = include_str!("fixtures/jsx_render/nested/page.tsx");
const NESTED_HOC_CONTROLS: &str = include_str!("fixtures/jsx_render/nested/controls.tsx");

#[test]
fn nested_imported_memo_forward_ref_is_a_component_with_exact_body_and_public_render_sites() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(root, "button.tsx", NESTED_HOC_BUTTON);
    put(root, "page.tsx", NESTED_HOC_PAGE);
    put(root, "controls.tsx", NESTED_HOC_CONTROLS);
    let mut store = Store::memory().unwrap();
    let snapshot = index(&mut store, root);
    assert_eq!(
        kinds(&snapshot, "component"),
        BTreeSet::from(["Button", "Other", "Single", "Again"].map(String::from))
    );
    let button = snapshot
        .files
        .iter()
        .find(|f| f.path == "button.tsx")
        .unwrap();
    let page = snapshot
        .files
        .iter()
        .find(|f| f.path == "page.tsx")
        .unwrap();
    let find = |name| button.nodes.iter().find(|n| n.name == name).unwrap();
    let page_node = page.nodes.iter().find(|n| n.name == "Page").unwrap();
    for (name, line, end_line, column) in [
        ("Button", 4, 7, 13),
        ("Other", 8, 8, 13),
        ("Single", 9, 9, 13),
        ("Again", 10, 10, 13),
    ] {
        let n = find(name);
        assert_eq!(n.kind, "component");
        assert_eq!(n.qualified_name, name);
        assert_eq!(
            (n.start_line, n.end_line, n.start_column),
            (line, end_line, column)
        );
    }
    let renders: BTreeSet<_> = page
        .edges
        .iter()
        .filter(|e| e.metadata["synthesizedBy"] == "jsx-render")
        .map(|e| {
            assert_eq!(e.source, page_node.id);
            assert_eq!(e.kind, "references");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let name = button
                .nodes
                .iter()
                .find(|n| n.id == e.target)
                .unwrap()
                .name
                .as_str();
            (name, e.line.unwrap(), e.column.unwrap())
        })
        .collect();
    assert_eq!(
        renders,
        BTreeSet::from([
            ("Button", 2, 33),
            ("Other", 2, 42),
            ("Single", 2, 50),
            ("Again", 2, 59)
        ])
    );
    let child = find("Child");
    let child_renders: BTreeSet<_> = button
        .edges
        .iter()
        .filter(|e| e.metadata["synthesizedBy"] == "jsx-render")
        .map(|e| {
            assert_eq!(e.target, child.id);
            assert_eq!(e.kind, "references");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let name = button
                .nodes
                .iter()
                .find(|n| n.id == e.source)
                .unwrap()
                .name
                .as_str();
            (name, e.line.unwrap(), e.column.unwrap())
        })
        .collect();
    assert_eq!(
        child_renders,
        BTreeSet::from([("Button", 6, 35), ("Other", 8, 99)])
    );
    for tool in ["callers", "impact"] {
        let got = store
            .query(Some("r"), tool, &json!({"symbol":child.id}))
            .unwrap();
        let found = names(&got);
        assert!(
            found.contains("Button") && found.contains("Other"),
            "{tool}: {got}"
        );
    }
    let controls = snapshot
        .files
        .iter()
        .find(|f| f.path == "controls.tsx")
        .unwrap();
    // The standalone helper itself legitimately renders ControlChild; no
    // unproved nested wrapper or comparator may claim that render relationship.
    let control_renders: Vec<_> = controls
        .edges
        .iter()
        .filter(|e| e.metadata["synthesizedBy"] == "jsx-render")
        .map(|e| {
            (
                controls
                    .nodes
                    .iter()
                    .find(|n| n.id == e.source)
                    .unwrap()
                    .name
                    .as_str(),
                controls
                    .nodes
                    .iter()
                    .find(|n| n.id == e.target)
                    .unwrap()
                    .name
                    .as_str(),
            )
        })
        .collect();
    assert_eq!(control_renders, [("helper", "ControlChild")]);
    let calls: Vec<_> = button
        .edges
        .iter()
        .filter(|e| {
            e.kind == "calls" && e.source == find("Button").id && e.target == find("useThing").id
        })
        .collect();
    assert_eq!(calls.len(), 1);
    assert_eq!((calls[0].line, calls[0].column), (Some(5), Some(14)));
    for component in ["Button", "Other", "Single", "Again"] {
        for tool in ["callers", "impact"] {
            let got = store
                .query(Some("r"), tool, &json!({"symbol":find(component).id}))
                .unwrap();
            assert!(names(&got).contains("Page"), "{component} {tool}: {got}");
        }
    }

    // The compatibility walker remains the original name-only projection.
    // The store's canonical source cache deliberately has the new component
    // kind and body reference for this file, not an unchanged raw cache.
    let raw = cg_extract::extract_raw("button.tsx", NESTED_HOC_BUTTON, "tsx").unwrap();
    let raw_button = raw.nodes.iter().find(|n| n.name == "Button").unwrap();
    let raw_file = raw.nodes.iter().find(|n| n.kind == "file").unwrap();
    assert_eq!(raw_button.kind, "constant");
    assert!(raw
        .nodes
        .iter()
        .any(|n| n.name == "Other" && n.kind == "component"));
    assert!(raw.references.iter().any(|r| r.reference_kind == "calls"
        && r.reference_name == "useThing"
        && r.from_node_id == raw_file.id
        && (r.line, r.column) == (5, 14)));
    assert!(!raw.references.iter().any(|r| r.reference_kind == "calls"
        && r.reference_name == "useThing"
        && r.from_node_id == raw_button.id));
    let cached = store.raw_cache("r").unwrap();
    let cached_button = &cached
        .iter()
        .find(|(_, f)| f.path == "button.tsx")
        .unwrap()
        .1;
    let owner = cached_button
        .nodes
        .iter()
        .find(|n| n.name == "Button")
        .unwrap();
    assert_eq!(owner.kind, "component");
    assert!(cached_button
        .references
        .iter()
        .any(|r| r.reference_kind == "calls"
            && r.reference_name == "useThing"
            && r.from_node_id == owner.id
            && (r.line, r.column) == (5, 14)));

    // Replace one imported wrapper with a valid local value alias. Only the
    // affected named profile disappears; warm/fresh and restoration agree.
    let edited = NESTED_HOC_BUTTON.replace(
        "export const Button=cache(wrap",
        "const LocalForward=React.forwardRef;\nexport const Button=cache(LocalForward",
    );
    put(root, "button.tsx", &edited);
    let withheld = index(&mut store, root);
    assert_eq!(
        kinds(&withheld, "component"),
        BTreeSet::from(["Other", "Single", "Again"].map(String::from))
    );
    assert_eq!(
        mounted(&withheld).into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from([
            ("Page".into(), "Other".into()),
            ("Page".into(), "Single".into()),
            ("Page".into(), "Again".into()),
            ("Other".into(), "Child".into()),
            ("helper".into(), "ControlChild".into())
        ])
    );
    assert_eq!(withheld, index(&mut Store::memory().unwrap(), root));
    put(root, "button.tsx", NESTED_HOC_BUTTON);
    assert_eq!(snapshot, index(&mut store, root));
    assert_eq!(cached, store.raw_cache("r").unwrap());
    assert_eq!(snapshot, index(&mut Store::memory().unwrap(), root));
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
}

#[test]
fn nested_hoc_requires_exact_runtime_imports_direct_calls_and_direct_render() {
    let graph = cg_extract::extract("controls.tsx", NESTED_HOC_CONTROLS, "tsx").unwrap();
    for symbol in [
        "UnknownForward",
        "UnknownMemo",
        "TwoLevels",
        "Comparator",
        "IndirectRender",
        "Optional",
        "OptionalMemo",
    ] {
        assert!(
            graph
                .nodes
                .iter()
                .any(|n| n.name == symbol && n.kind == "constant"),
            "{symbol}"
        );
        assert!(
            !graph
                .nodes
                .iter()
                .any(|n| n.name == symbol && n.kind == "component"),
            "{symbol}"
        );
    }
    // Source-only refusal tests: a type-only import, mutable member binding,
    // unrelated package, and unbound name do not establish React runtime roles.
    for source in [
        "import {memo as cache} from 'react'; import type {forwardRef as wrap} from 'react'; export const Widget=cache(wrap(()=>null));",
        "import * as React from 'react'; React.forwardRef=other; export const Widget=React.memo(React.forwardRef(()=>null));",
        "import {memo as cache} from 'react'; import {forwardRef as wrap} from 'other'; export const Widget=cache(wrap(()=>null));",
        "import {memo as cache} from 'react'; export const Widget=cache(wrap(()=>null));",
        "import {memo as cache,forwardRef as wrap} from 'react'; export const Widget=cache(wrap(async()=>null));",
    ] {
        let g = cg_extract::extract("refused.tsx", source, "tsx").unwrap();
        assert!(g.nodes.iter().any(|n| n.name == "Widget" && n.kind == "constant"), "{source}");
        assert!(!g.nodes.iter().any(|n| n.name == "Widget" && n.kind == "component"), "{source}");
    }
}
