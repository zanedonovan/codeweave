use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const RTK: &str = include_str!("fixtures/frontend_stores/rtk-query.json");
const VUEX: &str = include_str!("fixtures/frontend_stores/vuex-dispatch.json");
fn put(p: &Path, f: &str, s: &str) {
    let path = p.join(f);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, s).unwrap()
}
fn seed(p: &Path, raw: &str) {
    for (f, s) in serde_json::from_str::<BTreeMap<String, String>>(raw).unwrap() {
        put(p, &f, &s)
    }
}
fn pairs(s: &Snapshot, pass: &str) -> BTreeSet<(String, String, String)> {
    let ids = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == pass)
        .map(|e| {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            let from = ids[&e.source];
            let to = ids[&e.target];
            assert!(e
                .line
                .is_some_and(|l| l >= from.start_line && l <= from.end_line));
            (from.name.clone(), to.file_path.clone(), to.name.clone())
        })
        .collect()
}
fn row(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}
fn snap(d: &Path, db: &mut Store) -> Snapshot {
    index(db, d, "front", &Default::default()).unwrap();
    db.snapshot("front").unwrap().unwrap()
}
#[test]
fn rtk_generated_hook_binds_its_react_api_builder_and_endpoint_kind() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, RTK);
    put(
        p,
        "collision.ts",
        r#"import {createApi} from '@reduxjs/toolkit/query/react';
export const live = createApi({endpoints: builder=>({getItems: builder.query({query(){return '/live'}})})});
export const other = createApi({endpoints: builder=>({getItems: builder.mutation({query(){return '/other'}}), getForeign: fake.query({query(){return 'x'}})})});
export const {useGetItemsQuery} = live;
export const {useGetItemsMutation,useGetForeignQuery} = other;
export const {useLazyGetItemsQuery} = other;
export const {useGetThingQuery} = unrelated;
"#,
    );
    put(
        p,
        "fake.ts",
        r#"import {createApi} from '@reduxjs/toolkit/query/react-mock';
export const api=createApi({endpoints:b=>({getThing:b.query({query(){}})})});
export const {useGetThingQuery}=api;
"#,
    );
    let mut db = Store::memory().unwrap();
    let s = snap(p, &mut db);
    let got = pairs(&s, "rtk-query");
    let expect = BTreeSet::from([
        row("useGetFiatRampsQuery", "fiatRampApi.ts", "getFiatRamps"),
        row("useLazyGetFiatRampsQuery", "fiatRampApi.ts", "getFiatRamps"),
        row("usePlaceOrderMutation", "fiatRampApi.ts", "placeOrder"),
        row("useGetDashboardsQuery", "dashApi.ts", "getDashboards"),
        row(
            "useCheckConnectionMutation",
            "dashApi.ts",
            "checkConnection",
        ),
        row("useGetItemsQuery", "collision.ts", "getItems"),
        row("useGetItemsMutation", "collision.ts", "getItems"),
    ]);
    assert_eq!(got, expect);
    let ids = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    for e in s
        .files
        .iter()
        .find(|f| f.path == "collision.ts")
        .unwrap()
        .edges
        .iter()
        .filter(|e| e.metadata["synthesizedBy"] == "rtk-query")
    {
        assert_eq!(
            ids[&e.target].start_line,
            if ids[&e.source].name == "useGetItemsQuery" {
                2
            } else {
                3
            },
            "not interchangeable across two same-name APIs"
        );
    }
    put(
        p,
        "collision.ts",
        "export const {useGetItemsQuery}=unrelated;",
    );
    assert_eq!(pairs(&snap(p, &mut db), "rtk-query").len(), 5);
}
#[test]
fn vuex_missing_store_does_not_authorize_cross_file_dispatch_alias_and_actual_registration_do() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, VUEX);
    let mut db = Store::memory().unwrap();
    let missing = pairs(&snap(p, &mut db), "vuex-dispatch");
    assert_eq!(
        missing,
        BTreeSet::from([row("login", "store/modules/user.js", "SET_TOKEN")])
    );
    put(p,"store/index.js","import {createStore} from 'vuex';\nimport unit from './modules/user';\nexport default createStore({modules:{account:unit}});");
    put(
        p,
        "barrel.js",
        "export {default as configured} from './store'",
    );
    put(
        p,
        "checked.js",
        r#"import {configured as billing} from './barrel';
export function verified(){billing.dispatch('account/login',{});billing.commit('account/SET_TOKEN',1);}
export function wrongName(){billing.dispatch('user/login',{});}
export function spoof(billing){billing.dispatch('account/login',{});}
export function dynamic(name){billing.dispatch(name,{});}
export function wrongKind(){billing.commit('account/login',{});}
"#,
    );
    let s = snap(p, &mut db);
    let got = pairs(&s, "vuex-dispatch");
    assert_eq!(
        got,
        BTreeSet::from([
            row("login", "store/modules/user.js", "SET_TOKEN"),
            row("verified", "store/modules/user.js", "login"),
            row("verified", "store/modules/user.js", "SET_TOKEN")
        ])
    );
    put(p,"store/index.js","import {createStore} from 'vuex-mock';\nimport unit from './modules/user';\nexport default createStore({ modules:{account:unit} });");
    assert_eq!(pairs(&snap(p, &mut db), "vuex-dispatch"), missing);
}
#[test]
fn vuex_star_never_forwards_a_default_and_two_named_reexports_never_guess() {
    let d = tempdir().unwrap();
    let p = d.path();
    seed(p, VUEX);
    let src="import {createStore} from 'vuex';\nimport unit from './store/modules/user';\nexport default createStore({modules:{user:unit}});";
    put(p, "first.js", src);
    put(p, "second.js", src);
    put(p, "a.js", "export {default as selected} from './first'");
    put(p, "b.js", "export {default as selected} from './second'");
    put(p, "star.js", "export * from './first';");
    put(p, "ambig.js", "export * from './a';export * from './b';");
    put(
        p,
        "uses.js",
        r#"import absent from './star';
import {selected} from './ambig';
import direct from './first';
export function verify(){direct.dispatch('user/login',{});}
export function noDefault(){absent.dispatch('user/login',{});}
export function collision(){selected.dispatch('user/login',{});}
"#,
    );
    let mut db = Store::memory().unwrap();
    let s = snap(p, &mut db);
    assert_eq!(
        pairs(&s, "vuex-dispatch"),
        BTreeSet::from([
            row("login", "store/modules/user.js", "SET_TOKEN"),
            row("verify", "store/modules/user.js", "login")
        ])
    );
}
#[test]
fn rtk_lazy_word_can_be_a_real_name_and_hook_generation_respects_ambiguity_and_order() {
    let d = tempdir().unwrap();
    let p = d.path();
    for (f, entries) in [
        ("only.ts", "lazyGetUser: b.query({query(){return 1}})"),
        (
            "ambiguous.ts",
            "lazyGetUser:b.query({query(){return 1}}), getUser:b.query({query(){return 2}})",
        ),
    ] {
        put(p,f,&format!("import {{createApi}} from '@reduxjs/toolkit/query/react';\nexport const api=createApi({{endpoints:b=>({{{entries}}})}});\nexport const {{useLazyGetUserQuery}}=api;"));
    }
    put(p,"early.ts","import {createApi} from '@reduxjs/toolkit/query/react';\nexport const {useGetUserQuery}=api;\nexport const api=createApi({endpoints:b=>({getUser:b.query({query(){}})})});");
    put(p,"replaced.ts","import {createApi} from '@reduxjs/toolkit/query/react';\nexport const api=createApi({endpoints:b=>({getUser:b.query({query(){}}),getUser:fake.query({})})});\nexport const {useGetUserQuery}=api;");
    let mut db = Store::memory().unwrap();
    assert_eq!(
        pairs(&snap(p, &mut db), "rtk-query"),
        BTreeSet::from([row("useLazyGetUserQuery", "only.ts", "lazyGetUser")])
    );
}
#[test]
fn unused_private_vuex_shaped_object_is_not_an_exported_module() {
    let d = tempdir().unwrap();
    let p = d.path();
    put(p,"fake.js","const dummy={namespaced:true,actions:{run({commit}){commit('SET',1)}},mutations:{SET(s){}}};\nexport const doc='not a store';");
    let mut db = Store::memory().unwrap();
    assert!(pairs(&snap(p, &mut db), "vuex-dispatch").is_empty());
}
