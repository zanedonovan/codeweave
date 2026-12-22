use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::{fs, path::Path};
use tempfile::tempdir;
fn put(d: &Path, p: &str, s: &str) {
    let p = d.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn callees(s: &Snapshot, f: &str, caller: &str) -> Vec<(String, String)> {
    let f = s.files.iter().find(|x| x.path == f).unwrap();
    let src = f.nodes.iter().find(|n| n.name == caller).unwrap();
    let mut out = f
        .edges
        .iter()
        .filter(|e| e.source == src.id && e.kind == "calls")
        .filter_map(|e| {
            s.files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .map(|n| (n.file_path.clone(), n.name.clone()))
        })
        .collect::<Vec<_>>();
    out.sort();
    out.dedup();
    out
}
#[test]
fn config_and_workspace_pin_the_export_not_its_namesake() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    for(p,s) in [("tsconfig.json",r#"{// alternate targets are ordered, not a bag of matches
 "compilerOptions":{"baseUrl":"./src","paths":{"@/*":["missing/*","current/*"],"@/fixed":["pinned"],},},}"#),
 ("package.json",r#"{"workspaces":{"packages":["packages/*"]}}"#),("packages/ui/package.json",r#"{"name":"@team/ui"}"#),
 ("packages/ui/actions/index.ts","export { sign as login } from './impl.js';"),("packages/ui/actions/impl.ts","export function sign(){return 2}"),
 ("src/current/run.ts","export function act(){return 1}"),("src/old/run.ts","export function act(){return 0}"),
 ("src/pinned.ts","export function point(){return 3}"),("src/current/fixed.ts","export function point(){return 0}"),
 ("src/main.ts","import {act} from '@/run'; import {login as enter} from '@team/ui/actions'; import * as fixed from '@/fixed'; export function use(){return act()+enter()+fixed.point()}")] {put(d.path(),p,s)}
    index(&mut st, d.path(), "esm", &Default::default()).unwrap();
    let s = st.snapshot("esm").unwrap().unwrap();
    assert_eq!(
        callees(&s, "src/main.ts", "use"),
        vec![
            ("packages/ui/actions/impl.ts".into(), "sign".into()),
            ("src/current/run.ts".into(), "act".into()),
            ("src/pinned.ts".into(), "point".into())
        ]
    );
    put(
        d.path(),
        "tsconfig.json",
        r#"{"compilerOptions":{"baseUrl":"./src","paths":{"@/*":["old/*"]}}}"#,
    );
    let r = index(&mut st, d.path(), "esm", &Default::default()).unwrap();
    assert!(r.published);
    assert_eq!(r.extracted, 0);
    let s = st.snapshot("esm").unwrap().unwrap();
    assert_eq!(
        callees(&s, "src/main.ts", "use"),
        vec![
            ("packages/ui/actions/impl.ts".into(), "sign".into()),
            ("src/old/run.ts".into(), "act".into())
        ]
    );
    put(
        d.path(),
        "packages/decoy/package.json",
        r#"{"name":"@team/ui"}"#,
    );
    put(
        d.path(),
        "packages/decoy/actions/index.ts",
        "export function login(){}",
    );
    index(&mut st, d.path(), "esm", &Default::default()).unwrap();
    assert_eq!(
        callees(&st.snapshot("esm").unwrap().unwrap(), "src/main.ts", "use"),
        vec![("src/old/run.ts".into(), "act".into())]
    );
}
#[test]
fn named_default_wildcard_export_chain_and_negative_controls() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    for(p,s)in [("auth.ts","export default function verify(){return 1}; export function signIn(){return 1}; function privateImpl(){return 4}"),
 ("barrel/index.ts","export {default as check,signIn as login} from '../auth';"),
 ("chain.ts","export * from './barrel'; export * from './cycle';"),("cycle.ts","export * from './chain';"),("other.ts","export function login(){return false}"),
 ("amb.ts","export * from './barrel'; export * from './other'"),
 ("forward.ts","import real from './auth'; export {real as local};"),
 ("app.ts","import {check,login} from './chain';import {local} from './forward';import {login as ambiguous} from './amb';import {privateImpl} from './auth';import type {signIn as typeOnly} from './auth';export function run(){return check()+login()+local()} export function bad(){return ambiguous()+privateImpl()+typeOnly()} export function shadow(login:()=>boolean){return login()}")] {put(d.path(),p,s)}
    index(&mut st, d.path(), "esm", &Default::default()).unwrap();
    let s = st.snapshot("esm").unwrap().unwrap();
    assert_eq!(
        callees(&s, "app.ts", "run"),
        vec![
            ("auth.ts".into(), "signIn".into()),
            ("auth.ts".into(), "verify".into())
        ]
    );
    for cname in ["bad", "shadow"] {
        assert!(callees(&s, "app.ts", cname).is_empty(), "{cname}");
    }
}
