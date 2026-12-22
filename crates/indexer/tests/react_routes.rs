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
