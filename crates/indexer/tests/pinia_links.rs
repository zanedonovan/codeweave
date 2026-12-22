use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{collections::BTreeSet, fs, path::Path};
use tempfile::tempdir;
fn put(root: &Path, path: &str, src: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, src).unwrap()
}
fn links(s: &Snapshot) -> BTreeSet<(String, String, String)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<std::collections::BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "pinia-store")
        .map(|e| {
            let src = nodes[&e.source];
            let dst = nodes[&e.target];
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            assert!(e
                .line
                .is_some_and(|x| x >= src.start_line && x <= src.end_line));
            (src.name.clone(), dst.file_path.clone(), dst.name.clone())
        })
        .collect()
}
fn row(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}
#[test]
fn pinia_requires_imported_factory_specific_store_public_action_and_scoped_receiver() {
    let d = tempdir().unwrap();
    let p = d.path();
    for (f,s) in [
 ("live.ts","import {defineStore as ds} from 'pinia';\nexport const useShop=ds('shop',{ actions: { async submit() { return 1 }, close(){} }, getters:{ total(){} } });"),
 ("other.ts","import * as p from 'pinia';\nexport const useShop=p.defineStore('other',{actions:{submit(){return false}}});"),
 ("setup.ts","import {defineStore} from 'pinia';\nexport const useLedger=defineStore('ledger',()=>{\nconst save=async()=>0;\nconst privateFn=()=>1;\nreturn {record:save};\n});"),
 ("look.ts","import {defineStore} from 'pinia-mock';\nexport const useShop=defineStore('fake',{ actions:{submit(){}} });"),
 ("barrel.ts","export {useShop as selected} from './live';"),
 ("use.ts","import {selected as start} from './barrel';\nimport {useShop as shadow} from './look';\nimport {useShop as other} from './other';\nimport {useLedger} from './setup';\nexport function apply(){\n const shop=start();\n const ledger=useLedger();\n const wrong=shadow();\n const alternate=other();\n shop.submit(); ledger.record(); alternate.submit();\n shop.$patch({}); shop.total(); ledger.privateFn(); wrong.submit();\n}\nexport function noMatch(start:any){ const shop=start();shop.submit(); }\nexport function shadowBlock(){const shop=start();{const shop={submit(){}};shop.submit();}}\nexport function changed(){const shop=start();shop.submit=()=>0;shop.submit();}"),
 ("Client.vue","<template>🚀</template><script lang='ts'>import {selected as store} from './barrel';\nexport function vueSubmit(){const active=store();active.close()}\n</script>")
 ]{put(p,f,s)}
    let mut db = Store::memory().unwrap();
    index(&mut db, p, "state", &Default::default()).unwrap();
    let s = db.snapshot("state").unwrap().unwrap();
    assert_eq!(
        links(&s),
        BTreeSet::from([
            row("apply", "live.ts", "submit"),
            row("apply", "other.ts", "submit"),
            row("apply", "setup.ts", "save"),
            row("vueSubmit", "live.ts", "close")
        ]),
        "{:#?}",
        links(&s)
    );
    fs::remove_file(p.join("live.ts")).unwrap();
    index(&mut db, p, "state", &Default::default()).unwrap();
    assert_eq!(
        links(&db.snapshot("state").unwrap().unwrap()),
        BTreeSet::from([
            row("apply", "other.ts", "submit"),
            row("apply", "setup.ts", "save")
        ])
    );
}
#[test]
fn dynamic_or_duplicate_shape_and_type_only_import_do_not_grant_an_action() {
    let d = tempdir().unwrap();
    let p = d.path();
    put(
        p,
        "state.ts",
        r#"import {defineStore} from 'pinia';
export const hidden=defineStore('bad',()=>{
 const start=()=>1;
 const stop=()=>0;
 if(env) return {start:stop};
 return {start};
});
export const spread=defineStore('opaque',{actions:{begin(){},...others}});
export const duplicate=defineStore('dup',{actions:{request(){},request(){}}});
export const once=defineStore('one',{actions:{apply(){}}});
"#,
    );
    put(
        p,
        "runner.ts",
        r#"import {hidden,spread,duplicate} from './state';
import type {once} from './state';
export function go(){
 const a=hidden();const b=spread();const d=duplicate();const c=once();
 a.start();b.begin();d.request();c.apply();
}"#,
    );
    let mut db = Store::memory().unwrap();
    index(&mut db, p, "state", &Default::default()).unwrap();
    assert!(links(&db.snapshot("state").unwrap().unwrap()).is_empty());
}

#[test]
fn explicit_setup_function_named_alias_and_direct_const_only_conserve_runtime_scope() {
    let d = tempdir().unwrap();
    let p = d.path();
    put(
        p,
        "state.ts",
        r#"import {defineStore} from 'pinia';
export const launch=defineStore('run',()=>{
 function execute(){return 1}
 const n=1;
 return { run:execute, n };
});
export const shape=defineStore('options',{actions:{ fromArrow:()=>2, scalar:3 }});
export const nope=defineStore('opaque',()=>foo());
export const opaque=defineStore('opaque',()=>{ const x=()=>3; return {...others,x}; });
export const complex=defineStore('complex',{actions:{[key](){},fake(){}}});
export const arrayOptions=defineStore('none',badOptions);
"#,
    );
    put(
        p,
        "run.ts",
        r#"import {launch,shape,nope,opaque,complex,arrayOptions} from './state';
export async function go() {
 let u=launch(); u.run();
 before.run();
 const before=launch();
 const store=await launch(); store.run(); store.n();
 const other=shape(); other.fromArrow(); other.scalar();
 const bad=nope(); bad.run();
 const unknown=opaque(); unknown.x();
 const dyn=complex(); dyn.fake();
 const nothing=arrayOptions(); nothing.fake();
}
export function beforeOnly(){ before.run(); const before=launch(); }
"#,
    );
    let mut db = Store::memory().unwrap();
    index(&mut db, p, "state", &Default::default()).unwrap();
    let s = db.snapshot("state").unwrap().unwrap();
    assert_eq!(
        links(&s),
        BTreeSet::from([
            row("go", "state.ts", "execute"),
            row("go", "state.ts", "fromArrow")
        ])
    );
}
#[test]
fn fanout_limit_is_per_source_unique_targets_not_number_of_rows_in_the_store() {
    let d = tempdir().unwrap();
    let p = d.path();
    let actions = (0..84)
        .map(|i| format!("act{i}(){{}}"))
        .collect::<Vec<_>>()
        .join(",\n");
    put(p,"state.ts",&format!("import {{defineStore}} from 'pinia';\nexport const make=defineStore('big',{{actions:{{\n{actions}\n}}}});"));
    let calls = (0..84)
        .map(|i| format!("s.act{i}();"))
        .collect::<Vec<_>>()
        .join("\n");
    put(
        p,
        "use.ts",
        &format!(
            "import {{make}} from './state';\nexport function emit(){{const s=make();\n{calls}\n}}"
        ),
    );
    let mut db = Store::memory().unwrap();
    index(&mut db, p, "state", &Default::default()).unwrap();
    let actual = links(&db.snapshot("state").unwrap().unwrap());
    assert_eq!(actual.len(), 80);
    assert!(actual.contains(&row("emit", "state.ts", "act0")));
    assert!(actual.contains(&row("emit", "state.ts", "act79")));
    assert!(!actual.contains(&row("emit", "state.ts", "act80")));
}
#[test]
fn pinned_upstream_store_pair_contains_three_exact_action_owners() {
    let d = tempdir().unwrap();
    let cases: std::collections::BTreeMap<String, String> =
        serde_json::from_str(include_str!("fixtures/frontend_stores/pinia-store.json")).unwrap();
    for (p, s) in cases {
        put(d.path(), &p, &s)
    }
    let mut store = Store::memory().unwrap();
    index(&mut store, d.path(), "pinia", &Default::default()).unwrap();
    assert_eq!(
        links(&store.snapshot("pinia").unwrap().unwrap()),
        BTreeSet::from([
            row("init", "authStore.ts", "getMenu"),
            row("init", "authStore.ts", "setToken"),
            row("init", "chatStore.ts", "getList"),
        ])
    );
}
#[test]
fn compiler_covered_source_or_target_vetoes_heuristic_graph_augmentation() {
    // Synthetic SCIP document (not an actual compiler run): exact text, zero
    // occurrences. This boundary must not be "repaired" using generated actions.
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
    let source="import {defineStore as scoped} from 'pinia';\nexport const make=scoped('job',{actions:{run(){}}});";
    let runner =
        "import {make} from './state';\nexport function work(){const store=make();store.run();}";
    for (covered, exact) in [("state.ts", source), ("run.ts", runner)] {
        let d = tempdir().unwrap();
        let p = d.path().join("repo");
        fs::create_dir(&p).unwrap();
        put(&p, "state.ts", source);
        put(&p, "run.ts", runner);
        let mut st = Store::memory().unwrap();
        index(&mut st, &p, "case", &Default::default()).unwrap();
        assert_eq!(links(&st.snapshot("case").unwrap().unwrap()).len(), 1);
        let file = d.path().join("strict.scip");
        fs::write(
            &file,
            Idx {
                docs: vec![Doc {
                    path: covered.into(),
                    text: exact.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut st,
            &p,
            "case",
            &cg_indexer::IndexOptions {
                scip: vec![file],
                ..Default::default()
            },
        )
        .unwrap();
        let s = st.snapshot("case").unwrap().unwrap();
        assert!(links(&s).is_empty());
        let covered_file = s.files.iter().find(|f| f.path == covered).unwrap();
        assert!(covered_file
            .nodes
            .iter()
            .any(|n| n.metadata.get("scipDocumentHash").is_some()));
        assert!(!covered_file
            .nodes
            .iter()
            .any(|n| n.metadata["synthesizedBy"] == "pinia-store-action"));
    }
}

#[test]
fn accessors_are_not_action_methods_and_opaque_shapes_do_not_leak_public_actions() {
    let d = tempdir().unwrap();
    let p = d.path();
    put(
        p,
        "state.ts",
        r#"import {defineStore} from 'pinia';
export const visible=defineStore('v',{actions:{
    get label(){return 'state';},
    set value(v){this.raw=v;},
    get(){return 1;},
    ok(){return 2;},
}});
export const spread=defineStore('x',{...base,actions:{run(){}}});
export const repeated=defineStore('d',{actions:{run(){}},actions:{run(){}}});
export const missing=defineStore('m',{state(){return {}}});
export const conditional=defineStore('c',()=>{const run=()=>1; if(enabled){return {run};}});
export const empty=defineStore('e',()=>{return;});
export const shorthand=defineStore('s',()=>{const local=()=>1;return {run:local, unknown:other.method};});
export const nonobject=defineStore('n',()=>{return makeAtRuntime();});
"#,
    );
    put(
        p,
        "site.ts",
        r#"import {visible,spread,repeated,missing,conditional,empty,shorthand,nonobject} from './state';
export function main(){
 const a=visible();a.label();a.value();a.get();a.ok();
 const b=spread();b.run(); const c=repeated();c.run(); const d=missing();d.run();
 const e=conditional();e.run(); const f=empty();f.run(); const g=shorthand();g.run();
 const h=nonobject();h.run();
}
"#,
    );
    let mut db = Store::memory().unwrap();
    index(&mut db, p, "state", &Default::default()).unwrap();
    assert_eq!(
        links(&db.snapshot("state").unwrap().unwrap()),
        BTreeSet::from([
            row("main", "state.ts", "get"),
            row("main", "state.ts", "ok")
        ])
    );
}
