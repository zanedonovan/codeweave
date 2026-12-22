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
