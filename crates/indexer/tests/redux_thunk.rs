//! Checks tagged, source-bound dispatches only, never raw same-name calls from other passes.
use cg_core::Store;
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const INPUT: &str = include_str!("registry_fixtures/thunks.ts");
fn put(p: &Path, f: &str, s: &str) {
    fs::write(p.join(f), s).unwrap();
}
fn facts(s: &mut Store, p: &Path) -> BTreeSet<(String, String, String)> {
    index(s, p, "test", &Default::default()).unwrap();
    let fs = s.snapshot("test").unwrap().unwrap().files;
    let names: BTreeMap<_, _> = fs
        .iter()
        .flat_map(|f| {
            f.nodes.iter().map(|n| {
                (
                    n.id.clone(),
                    (format!("{}:{}", f.path, n.name), n.kind.clone()),
                )
            })
        })
        .collect();
    let mut got = BTreeSet::new();
    for e in fs
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "redux-thunk")
    {
        assert_eq!(names[&e.source].1, "constant");
        assert_eq!(names[&e.target].1, "constant");
        assert_eq!(e.kind, "calls");
        assert_eq!(e.provenance, "heuristic");
        assert_eq!(e.metadata["dispatchAt"], e.metadata["registeredAt"]);
        assert!(e.line.is_some() && e.column.is_some());
        got.insert((
            names[&e.source].0.clone(),
            names[&e.target].0.clone(),
            e.metadata["registeredAt"].as_str().unwrap().into(),
        ));
    }
    got
}
#[test]
fn original_fixture_matches_only_actual_dispatches_and_retracts_deleted_bindings() {
    let t = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    let p = t.path();
    put(p, "thunks.ts", INPUT);
    put(
        p,
        "package.json",
        r#"{"name":"app","dependencies":{"@reduxjs/toolkit":"^2"}}"#,
    );
    put(
        p,
        "service.ts",
        "export function deepThunk() { return 'wrong'; }",
    );
    let v = facts(&mut s, p);
    assert_eq!(v.len(), 2, "{v:?}");
    for (a, b, l) in [
        ("innerThunk", "deepThunk", 8),
        ("outerThunk", "innerThunk", 12),
    ] {
        assert!(v.contains(&(
            format!("thunks.ts:{a}"),
            format!("thunks.ts:{b}"),
            format!("thunks.ts:{l}")
        )));
    }
    put(
        p,
        "thunks.ts",
        &INPUT.replace("return dispatch(deepThunk(n))", "return deepThunk(n)"),
    );
    let got = facts(&mut s, p);
    assert_eq!(got.len(), 1);
    assert!(got.iter().all(|(a, _, _)| a == "thunks.ts:outerThunk"));
}
#[test]
fn respects_aliased_factory_and_static_module_identity_and_real_callback_parameter() {
    let t = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    let p = t.path();
    let inner="import { createAsyncThunk as make } from '@reduxjs/toolkit';\nexport const work = make('inner', async (n: number) => n);\n";
    let outer="import * as rt from '@reduxjs/toolkit';\nimport { work as job } from './worker';\nexport const run = rt.createAsyncThunk('outer', async (_, { dispatch: submit }) => { return submit(job()); });\n";
    put(p, "worker.ts", inner);
    put(p, "unrelated.ts", inner);
    put(p, "outer.ts", outer);
    let got = facts(&mut s, p);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got.contains(&(
        "outer.ts:run".into(),
        "worker.ts:work".into(),
        "outer.ts:3".into()
    )));
    put(
        p,
        "outer.ts",
        &outer
            .replace("{ dispatch: submit }", "api")
            .replace("submit(job())", "api.dispatch(job())"),
    );
    assert_eq!(facts(&mut s, p), got);
    fs::remove_file(p.join("worker.ts")).unwrap();
    assert!(facts(&mut s, p).is_empty());
}
#[test]
fn rejects_fake_factories_nested_or_shadowed_dispatch_lookalikes_and_type_only_targets() {
    let t = tempdir().unwrap();
    let mut s = Store::memory().unwrap();
    let p = t.path();
    let one="import { createAsyncThunk as make } from '@reduxjs/toolkit';\nexport const work=make('work',async(x)=>x);\nexport const run=make('run',async(x,{dispatch})=>{ return dispatch(work()); });";
    for bad in [
        one.replace("@reduxjs/toolkit", "./custom"),
        one.replace("{dispatch}", "{other}"),
        one.replace(
            "return dispatch(work())",
            "const work = local; return dispatch(work())",
        ),
        one.replace(
            "return dispatch(work())",
            "{const dispatch = fake; return dispatch(work());}",
        ),
        one.replace("return dispatch(work())", "return ()=>dispatch(work())"),
        one.replace("return dispatch(work())", "return 'dispatch(work())'"),
        one.replace(
            "return dispatch(work())",
            "dispatch = replacement; return dispatch(work())",
        ),
        one.replace("import {", "import type {"),
        one.replace("async(x,{dispatch})", "async(work,{dispatch})"),
        one.replace(
            "return dispatch(work())",
            "return dispatch(work(), fakeMeta)",
        ),
    ] {
        put(p, "one.ts", &bad);
        assert!(facts(&mut s, p).is_empty(), "{bad}");
    }
}
