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

#[test]
fn explicit_class_static_or_structural_contract_never_selects_neighbor_by_member_name() {
    use serde_json::json;
    let d = tempdir().unwrap();
    let root = d.path();
    let mut st = Store::memory().unwrap();
    put(root,"api.ts","export class Foo { static bar(x:number){return x+1;} }\nexport type Handle = { name:string; stop:()=>Promise<boolean> };");
    put(
        root,
        "other.ts",
        "export class Foo { static bar(x:number){return x-4;} stop(){return false;} }",
    );
    let source="import {Foo as F} from './api';\nimport type {Handle as H} from './api';\nexport function run(){return F.bar(41)}\nexport async function finish(rec:H){return await rec.stop()}\nexport function shadow(F:{bar: (n:number)=>number}){return F.bar(41)}\nexport function wrong(){return F.bar('x')}\nexport function arity(){return F.bar()}\nexport async function narrow(r:H){if(r) return r.stop();return false;}\nexport function optional(r:H){return r?.stop()}";
    put(root, "caller.ts", source);
    let snap = |st: &mut Store| {
        index(st, root, "r", &Default::default()).unwrap();
        st.snapshot("r").unwrap().unwrap()
    };
    let g = snap(&mut st);
    assert_eq!(
        callees(&g, "caller.ts", "run"),
        [("api.ts".to_owned(), "bar".to_owned())]
    );
    assert_eq!(
        callees(&g, "caller.ts", "finish"),
        [("api.ts".to_owned(), "stop".to_owned())]
    );
    for n in ["shadow", "wrong", "arity", "narrow", "optional"] {
        assert!(callees(&g, "caller.ts", n).is_empty(), "{n}");
    }
    for cmd in ["callers", "callees", "impact"] {
        let res = st
            .query(
                Some("r"),
                cmd,
                &if cmd == "callees" {
                    json!({"symbol":"finish","file":"caller.ts"})
                } else {
                    json!({"symbol":"Handle::stop","file":"api.ts"})
                },
            )
            .unwrap();
        assert!(
            res.to_string().contains("declared-signature"),
            "{cmd}: {res}"
        );
    }
    let h = st
        .query(
            Some("r"),
            "callers",
            &json!({"symbol":"Foo::bar","file":"api.ts"}),
        )
        .unwrap();
    assert!(!h.to_string().contains("declared-signature"));
    // Same caller source; changing static → instance and callable → numeric
    // must retract both edges rather than borrow the neighbor's declarations.
    put(
        root,
        "api.ts",
        "export class Foo { bar(x:number){return x;} }\nexport type Handle = { stop:number };",
    );
    let h = snap(&mut st);
    assert!(callees(&h, "caller.ts", "run").is_empty());
    assert!(callees(&h, "caller.ts", "finish").is_empty());
    assert_eq!(h, snap(&mut Store::memory().unwrap()));
}

#[test]
fn named_member_access_requires_ordinary_visible_and_literal_compatible_signature() {
    let d = tempdir().unwrap();
    let root = d.path();
    let mut st = Store::memory().unwrap();
    let base = "export class Foo { static go(n:number){return n;} }";
    let c = "import { Foo } from './api';\nexport function run(){return Foo.go(2);}";
    for (name,target,caller,ok) in [
      ("valid",base,c,true),
      ("type-only",base,"import type { Foo } from './api'; export function run(){return Foo.go(2)}",false),
      ("private","export class Foo { private static go(n:number){return n;} }",c,false),
      ("instance","export class Foo { go(n:number){return n;} }",c,false),
      ("getter","export class Foo { static get go(){return (n:number)=>n;} }",c,false),
      ("turbofish",base,"import {Foo} from './api';export function run(){return Foo.go<number>(2)}",false),
      ("unsafe_this","export class Foo { static go(this:never,n:number){return n;} }",c,false),
      ("overload","export class Foo { static go(x: string): string; static go(x: number):number; static go(x:unknown){return x;} }",c,false),
      ("written member","export class Foo { static go(x:number){return x;} }\nFoo.go = (n:number) => n-1;",c,false),
      ("contract","export type Foo={go:(n:number)=>void};","import type {Foo} from './api';export function run(x:Foo){return x.go(2)}",true),
      ("generic shadow","export type Foo={go:(n:number)=>void};","import type {Foo} from './api';export function run<Foo>(x:Foo){return x.go(2)}",false),
      ("optional signature","export type Foo={go?:(n:number)=>void};","import type {Foo} from './api';export function run(x:Foo){return x.go(2)}",false),
      ("competing value import","import {Z as Foo} from './other';export class Foo { static go(n:number){return n;} }",c,false),
      ("optional call","export type Foo={go:(n:number)=>void};","import type {Foo} from './api';export function run(x:Foo){return x.go?.(2)}",false),
      ("reflection mutation","export class Foo {static go(n:number){return n} } export function mutate(){Object [\"defineProperty\"](Foo,'go',{value:null})}",c,false),
      ("unresolved overload","export type Foo={go:((n:number)=>boolean)|((n:string)=>string)};","import type {Foo} from './api';export function run(x:Foo){return x.go(2)}",false),
    ]{
        put(root,"api.ts",target);put(root,"use.ts",caller);
        index(&mut st,root,"r",&Default::default()).unwrap();
        let g=st.snapshot("r").unwrap().unwrap();
        assert_eq!(!callees(&g,"use.ts","run").is_empty(),ok,"{name}");
    }
}

#[test]
fn source_or_target_scip_coverage_supersedes_both_ts_member_bridges() {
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
    let d = tempdir().unwrap();
    let root = d.path().join("repo");
    fs::create_dir(&root).unwrap();
    let files=[("api.ts","export class C { static work(){return 1} }\nexport type Handle={go:()=>number};"),("use.ts","import {C} from './api';import type {Handle} from './api';\nexport function concrete(){return C.work()}\nexport function contract(h:Handle){return h.go()}")];
    for (p, s) in files {
        put(&root, p, s);
    }
    for evidence in [None, Some(0), Some(1)] {
        let mut st = Store::memory().unwrap();
        let mut o = cg_indexer::IndexOptions::default();
        if let Some(ix) = evidence {
            let (path, text) = files[ix];
            let dst = d.path().join("authority.scip");
            fs::write(
                &dst,
                Artifact {
                    docs: vec![Doc {
                        path: path.into(),
                        text: text.into(),
                        encoding: 1,
                    }],
                }
                .encode_to_vec(),
            )
            .unwrap();
            o.scip = vec![dst];
        }
        index(&mut st, &root, "r", &o).unwrap();
        let g = st.snapshot("r").unwrap().unwrap();
        let got: Vec<_> = g
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| {
                matches!(
                    e.metadata["basis"].as_str(),
                    Some("ts-imported-static-method" | "ts-callable-type-property")
                )
            })
            .collect();
        assert_eq!(
            got.len(),
            if evidence.is_none() { 2 } else { 0 },
            "{evidence:?}"
        );
    }
    let files = [
        (
            "api.ts",
            "export class C { go(){return 1} }\nexport const one=new C();",
        ),
        (
            "use.ts",
            "import {one as obj} from './api';export function run(){return obj.go()}",
        ),
    ];
    for (p, src) in files {
        put(&root, p, src)
    }
    for covered in [None, Some(0), Some(1)] {
        let mut st = Store::memory().unwrap();
        let mut o = cg_indexer::IndexOptions::default();
        if let Some(ix) = covered {
            let (path, text) = files[ix];
            let dst = d.path().join("authority.scip");
            fs::write(
                &dst,
                Artifact {
                    docs: vec![Doc {
                        path: path.into(),
                        text: text.into(),
                        encoding: 1,
                    }],
                }
                .encode_to_vec(),
            )
            .unwrap();
            o.scip = vec![dst];
        }
        index(&mut st, &root, "r", &o).unwrap();
        let g = st.snapshot("r").unwrap().unwrap();
        let links = g
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "es-local-declared-member")
            .count();
        assert_eq!(links, usize::from(covered.is_none()), "{covered:?}");
    }
}

#[cfg(unix)]
#[test]
fn selective_sync_refuses_unrepresentable_static_declaration_on_a_previously_ordinary_repo() {
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    let mut st = Store::memory().unwrap();
    put(&root, "api.ts", "export class C {}\n");
    put(
        &root,
        "use.ts",
        "import { C } from './api';\nexport function run(){return C.go(7);}\n",
    );
    index(&mut st, &root, "r", &Default::default()).unwrap();
    let before = st.snapshot("r").unwrap().unwrap();
    let key = cg_indexer::checkout_identity(&root, &fs::File::open(&root).unwrap()).unwrap();
    st.set_provenance(
        "r",
        &before.revision,
        &serde_json::json!({"origin":"worktree","_localCliRoot":key}),
    )
    .unwrap();
    put(
        &root,
        "api.ts",
        "export class C { static go(n:number){return n;} }\n",
    );
    let err = cg_indexer::sync_paths(
        &mut st,
        fs::File::open(&root).unwrap(),
        &root,
        "r",
        &before.revision,
        &["api.ts".into()],
    )
    .unwrap_err();
    assert!(err.to_string().contains("full"), "{err}");
    assert_eq!(st.snapshot("r").unwrap().unwrap(), before);
    index(&mut st, &root, "r", &Default::default()).unwrap();
    let after = st.snapshot("r").unwrap().unwrap();
    assert_eq!(
        callees(&after, "use.ts", "run"),
        [("api.ts".into(), "go".into())]
    );
}

#[test]
fn ambient_path_spelling_cannot_supply_an_implementation_body_or_executable_caller() {
    let d = tempdir().unwrap();
    let root = d.path();
    put(
        root,
        "api.d.ts",
        "export class Foo { static go() {return 1;} }",
    );
    put(
        root,
        "real.ts",
        "export class Real { static go() {return 1;} }",
    );
    put(
        root,
        "use.ts",
        "import {Foo} from './api.d';export function run(){return Foo.go();}",
    );
    put(
        root,
        "ambient.d.ts",
        "import {Real} from './real';export function fake(){return Real.go();}",
    );
    let mut st = Store::memory().unwrap();
    index(&mut st, root, "r", &Default::default()).unwrap();
    let g = st.snapshot("r").unwrap().unwrap();
    assert!(callees(&g, "use.ts", "run").is_empty());
    assert!(callees(&g, "ambient.d.ts", "fake").is_empty());
}

#[test]
fn same_module_receivers_require_compatible_actual_declarations_and_retract() {
    let d = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let baseline="class A { go() {return 1} } class B {go(){return 2}}\nexport function param(a:A){return a.go()} export function local(){const b=new B();return b.go()}";
    let p = d.path();
    for (name,src,want) in [
        ("start",baseline.to_string(),vec![("local","B::go",None),("param","A::go",Some("possible-virtual"))]),
        ("retarget",baseline.replace("a:A","a:B"),vec![("local","B::go",None),("param","B::go",Some("possible-virtual"))]),
        ("static",baseline.replace("class B {go","class B {static go"),vec![("param","A::go",Some("possible-virtual"))]),
        ("private",baseline.replace("class A { go","class A { private go"),vec![("local","B::go",None)]),
        ("tdz",baseline.replace("const b=new B();return b.go()","const B=new B();return B.go()"),vec![("param","A::go",Some("possible-virtual"))]),
        ("ambient",baseline.replace("class A","declare class A"),vec![]),
        ("mutation",format!("{baseline}\nexport function mutate(){{return Object.defineProperty(A.prototype,'go',null)}}"),vec![]),
        ("restored",baseline.to_string(),vec![("local","B::go",None),("param","A::go",Some("possible-virtual"))])
    ]{
        put(p,"source.ts",&src);index(&mut store,p,"r",&Default::default()).unwrap();let s=store.snapshot("r").unwrap().unwrap();
        let f=&s.files[0];let mut actual=vec![];
        for e in f.edges.iter().filter(|e|e.kind=="calls"){
            let Some(to)=f.nodes.iter().find(|n|n.id==e.target&&n.name=="go")else{continue};
            let from=f.nodes.iter().find(|n|n.id==e.source).unwrap();
            actual.push((from.name.as_str(),to.qualified_name.as_str(),e.dispatch_semantics()));
        }
        actual.sort();assert_eq!(actual,want,"{name}");
        let mut fresh=Store::memory().unwrap();index(&mut fresh,p,"r",&Default::default()).unwrap();
        assert_eq!(s.files,fresh.snapshot("r").unwrap().unwrap().files,"{name}");
    }
}

#[test]
fn full_only_provider_cannot_authorize_ordinary_ctor_when_prototype_is_overwritten() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    put(
        d.path(),
        "caller.ts",
        "import {C} from './provider';export function run(){const x = new C();return x.go()}",
    );
    let base = "export class C {go(){return 1}}";
    for (provider, n) in [
        (base.to_string(), 1),
        (
            format!("{base}\nObject.defineProperty(C.prototype,'go',descriptor);"),
            0,
        ),
        (base.to_string(), 1),
    ] {
        put(d.path(), "provider.ts", &provider);
        index(&mut st, d.path(), "r", &Default::default()).unwrap();
        let latest = st.snapshot("r").unwrap().unwrap();
        let file = latest.files.iter().find(|f| f.path == "caller.ts").unwrap();
        assert_eq!(file.edges.iter().filter(|e| e.kind == "calls").count(), n);
    }
}

#[test]
fn same_file_bare_call_must_not_override_nearer_lexical_binding() {
    let source = r#"function callback(){return 100;}
const arrow = ()=>1;
function direct(){return callback()+arrow();}
function parameter(callback:()=>number){return callback();}
function local(){const callback=()=>200; return callback();}
function assigned(){let callback:()=>number; callback=()=>400; return callback();}
function destructure({callback}:{callback:()=>number}){return callback();}
function lambda(){const call=(callback:()=>number)=>callback(); return call;}
function caught(){try{throw ()=>500;}catch(callback){if(typeof callback==="function"){return callback();}}}
function hoisted(){if(true){var callback=()=>200;} return callback();}
function writeInBlock(){let callback:()=>number; if(true){callback=()=>1;} return callback();}
function shadowThenOuter(){ {let callback=()=>2; callback=()=>3;} return callback();}
function writesProperty(){const x={callback:0}; x.callback=4; return callback();}
function nested(){ function onlyHere(){return 4;} return onlyHere(); }
function astral(callback:()=>number){ /* 🧭 */ return callback(); }
"#;
    let d = tempdir().unwrap();
    put(d.path(), "scope.ts", &source.replace('\n', "\r\n"));
    let mut store = Store::memory().unwrap();
    index(&mut store, d.path(), "scope", &Default::default()).unwrap();
    let before = store.snapshot("scope").unwrap().unwrap();
    let call = |s: &Snapshot, name: &str| callees(s, "scope.ts", name);
    assert_eq!(
        call(&before, "direct"),
        vec![
            ("scope.ts".into(), "arrow".into()),
            ("scope.ts".into(), "callback".into())
        ]
    );
    for name in [
        "parameter",
        "local",
        "assigned",
        "destructure",
        "lambda",
        "caught",
        "hoisted",
        "writeInBlock",
        "astral",
    ] {
        assert!(
            call(&before, name).is_empty(),
            "{name}: {:?}",
            call(&before, name)
        );
    }
    for (name, target) in [
        ("shadowThenOuter", "callback"),
        ("writesProperty", "callback"),
        ("nested", "onlyHere"),
    ] {
        assert_eq!(
            call(&before, name),
            vec![("scope.ts".into(), target.into())]
        );
    }
    let edited = source.replace(
        "parameter(callback:()=>number)",
        "parameter(other:()=>number)",
    );
    put(d.path(), "scope.ts", &edited);
    index(&mut store, d.path(), "scope", &Default::default()).unwrap();
    let changed = store.snapshot("scope").unwrap().unwrap();
    assert_eq!(
        call(&changed, "parameter"),
        vec![("scope.ts".into(), "callback".into())]
    );
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, d.path(), "scope", &Default::default()).unwrap();
    assert_eq!(
        changed.files,
        fresh.snapshot("scope").unwrap().unwrap().files
    );
    put(d.path(), "scope.ts", source);
    index(&mut store, d.path(), "scope", &Default::default()).unwrap();
    let restored = store.snapshot("scope").unwrap().unwrap();
    for name in [
        "parameter",
        "local",
        "assigned",
        "destructure",
        "lambda",
        "caught",
        "hoisted",
        "writeInBlock",
        "astral",
    ] {
        assert!(call(&restored, name).is_empty(), "{name}");
    }
}

#[test]
fn runtime_class_enum_and_namespace_bindings_not_types_shadow_a_callable() {
    let source = r#"function target(){return 1;}
function classShadow(){class target{}; return target();}
function enumShadow(){enum target {A}; return target();}
namespace Scope {namespace target {export const x=1;} export function moduleShadow(){return target();}}
function classExpression(){const C=class target {run(){return target();}}; return target();}
function typeOnly(){type target=number;return target();}
function interfaceOnly(){interface target {x:number};return target();}
"#;
    let d = tempdir().unwrap();
    put(d.path(), "scope.ts", source);
    let mut store = Store::memory().unwrap();
    index(&mut store, d.path(), "r", &Default::default()).unwrap();
    let g = store.snapshot("r").unwrap().unwrap();
    let calls = |name| callees(&g, "scope.ts", name);
    // A named class expression's nested call might be attributed to an
    // enclosing callable by the extractor. Inspect its actual source site.
    let f = &g.files.iter().find(|f| f.path == "scope.ts").unwrap();
    let target = f
        .nodes
        .iter()
        .find(|n| n.name == "target" && n.kind == "function" && n.start_line == 1)
        .unwrap();
    let line5 = source.lines().nth(4).unwrap().find("target();").unwrap() as u32;
    assert!(!f.edges.iter().any(|e| e.kind == "calls"
        && e.target == target.id
        && (matches!(e.line, Some(2 | 3 | 4)) || (e.line == Some(5) && e.column == Some(line5)))));
    for name in ["classExpression", "typeOnly", "interfaceOnly"] {
        assert_eq!(calls(name), vec![("scope.ts".into(), "target".into())]);
    }
}

#[cfg(unix)]
#[test]
fn arkts_ohpm_explicit_manifest_and_nominal_field_retract_without_name_guess() {
    let d = tempdir().unwrap();
    let src = "feature/goods/src/GoodsVm.ets";
    let report = "feature/goods/src/report.ts";
    let target = "core/data/src/CartRepository.ets";
    let other = "other/data/src/CartRepository.ets";
    let package = "feature/goods/oh-package.json5";
    let main = "core/data/oh-package.json5";
    let source="import { CartRepository } from 'data';\nexport class GoodsVm {\n  private cart: CartRepository = new CartRepository();\n  add(id: string): void { /* 🧭 */ this.cart.addToCart(id); }\n}\n";
    let member = "export class CartRepository {\n  addToCart(id: string): void {}\n}";
    for (p,s) in [
        (src,source),
        (report,"import { CartRepository } from 'data';\nexport function report(cart: CartRepository): string {return typeof cart;}"),
        (package,"{name:'goods',dependencies:{data:'file:../../core/data'}}"),
        (main,"{name:'data',main:'src/entry.ets'}"),
        ("core/data/src/entry.ets","export { CartRepository } from './CartRepository';"),
        (target,member),
        ("other/data/oh-package.json5","{name:'data',main:'src/entry.ets'}"),
        ("other/data/src/entry.ets","export { CartRepository } from './CartRepository';"),
        (other,member),
    ] {put(d.path(),p,s);}
    let mut store = Store::memory().unwrap();
    let mut replay = |want: Option<&str>| {
        let r = index(&mut store, d.path(), "r", &Default::default()).unwrap();
        let g = store.snapshot("r").unwrap().unwrap();
        let got = callees(&g, src, "add");
        assert_eq!(
            got,
            want.map(|p| vec![(p.into(), "addToCart".into())])
                .unwrap_or_default()
        );
        if let Some(path) = want {
            let f = g.files.iter().find(|f| f.path == src).unwrap();
            let e = f
                .edges
                .iter()
                .find(|e| e.metadata["basis"] == "arkts-ohpm-nominal-property")
                .unwrap();
            assert_eq!(e.line, Some(4));
            assert_eq!(
                e.column,
                Some(
                    source
                        .lines()
                        .nth(3)
                        .unwrap()
                        .split("this.cart")
                        .next()
                        .unwrap()
                        .encode_utf16()
                        .count() as u32
                )
            );
            assert_eq!(e.metadata["runtimeVerified"], false);
            let caller = g.files.iter().find(|f| f.path == report).unwrap();
            assert!(caller.edges.iter().any(|e| e.kind == "references"
                && g.files
                    .iter()
                    .find(|f| f.path == path)
                    .unwrap()
                    .nodes
                    .iter()
                    .any(|n| n.id == e.target && n.name == "CartRepository")));
        }
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, d.path(), "r", &Default::default()).unwrap();
        assert_eq!(g.files, fresh.snapshot("r").unwrap().unwrap().files);
        r
    };
    replay(Some(target));
    put(
        d.path(),
        package,
        "{name:'goods',dependencies:{data:'file:../../other/data'}}",
    );
    assert_eq!(replay(Some(other)).extracted, 0);
    put(
        d.path(),
        package,
        "{name:'goods',dependencies:{data:'version'}}",
    );
    assert_eq!(replay(None).extracted, 0);
    put(
        d.path(),
        package,
        "{name:'goods',dependencies:{data:'file:../../core/data'}}",
    );
    replay(Some(target));
    put(
        d.path(),
        target,
        &member.replace("addToCart(id", "private addToCart(id"),
    );
    replay(None);
    put(
        d.path(),
        target,
        &member.replace(
            "addToCart(id: string)",
            "addToCart(id: string, extra: number)",
        ),
    );
    replay(None);
    put(d.path(), target, member);
    put(
        d.path(),
        src,
        &source.replace(
            "  add(id",
            "  reset(x: CartRepository): void { this.cart = x; }\n  add(id",
        ),
    );
    replay(None);
    put(d.path(), src, source);
    replay(Some(target));
}

#[test]
fn arkui_named_event_subscription_requires_exact_provider_constructor_constant_and_site() {
    let source = r#"import emitter from '@ohos.events.emitter';
export class EmitterConst {
  static readonly ADD_EVENT_ID: number = 2;
  static readonly OTHER_EVENT_ID: number = 2;
}
class EventsId {
  eventId: number;
  constructor(eventId: number) { this.eventId = eventId; }
}
export class Bus {
  subscribeCart(callback: Function): void {
    let a: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID);
    emitter.on(a, (eventData) => { callback(eventData); });
  }
  publishAdd(goodId: number): void {
    let b: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID);
    /* 🧭 */ emitter.emit(b);
  }
}
"#;
    let d = tempdir().unwrap();
    put(d.path(), "Bus.ets", source);
    let mut store = Store::memory().unwrap();
    let mut verify = |candidate: &str, yes: bool| {
        put(d.path(), "Bus.ets", candidate);
        index(&mut store, d.path(), "r", &Default::default()).unwrap();
        let g = store.snapshot("r").unwrap().unwrap();
        let f = &g.files[0];
        let links: Vec<_> = f
            .edges
            .iter()
            .filter(|e| e.metadata["synthesizedBy"] == "arkui-emitter")
            .collect();
        assert_eq!(links.len(), usize::from(yes), "{candidate}");
        if yes {
            let e = links[0];
            assert_eq!(e.kind, "possible_event_subscription");
            assert_eq!(e.metadata["deliveryVerified"], false);
            assert_eq!(e.metadata["runtimeVerified"], false);
            let pub_id = f
                .nodes
                .iter()
                .find(|n| n.qualified_name == "Bus::publishAdd")
                .unwrap()
                .id
                .as_str();
            let sub_id = f
                .nodes
                .iter()
                .find(|n| n.qualified_name == "Bus::subscribeCart")
                .unwrap()
                .id
                .as_str();
            assert_eq!(e.source, pub_id);
            assert_eq!(e.target, sub_id);
            assert_eq!(e.line, Some(17));
            let col = source
                .lines()
                .nth(16)
                .unwrap()
                .split("emitter.emit")
                .next()
                .unwrap()
                .encode_utf16()
                .count() as u32;
            assert_eq!(e.column, Some(col));
            assert_eq!(e.metadata["subscriptionAt"]["line"], 13);
            assert!(!f
                .edges
                .iter()
                .any(|e| e.kind == "calls" && e.source == pub_id && e.target == sub_id));
        }
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, d.path(), "r", &Default::default()).unwrap();
        assert_eq!(g.files, fresh.snapshot("r").unwrap().unwrap().files);
    };
    verify(source, true);
    for changed in [
        source.replace("'@ohos.events.emitter'","'./emitter'"),
        source.replace("emitter.emit(b);","emitter.emit({eventId:2});"),
        source.replace("let b: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID);","let b: EventsId = new EventsId(EmitterConst.OTHER_EVENT_ID);"),
        source.replace("this.eventId = eventId","this.eventId = 3"),
        source.replace("emitter.on(a, (eventData) => { callback(eventData); });","emitter.on(a, callback);"),
        source.replace("static readonly ADD_EVENT_ID","static ADD_EVENT_ID"),
        source.replace("/* 🧭 */ emitter.emit(b);","b = new EventsId(EmitterConst.OTHER_EVENT_ID); emitter.emit(b);"),
        format!("{source}\nObject.assign(emitter, {{}});"),
        format!("{source}\nconst mirror={{emitter}};"),
        format!("{source}\nconst mirror={{EmitterConst}};"),
        format!("{source}\nEmitterConst.reset();"),
        format!("{source}\nObject.assign(EmitterConst.prototype, {{}});"),
        format!("{source}\nconst leak=new Unknown(EmitterConst.prototype);"),
        format!("{source}\nfunction extra(){{ emitter.emit({{eventId:2}}); }}"),
        format!("{source}\nclass Extra {{\n subscribe(callback: Function) {{ let c: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID); emitter.on(c, callback); }}\n}}"),

        format!("{source}\nEmitterConst.ADD_EVENT_ID = 4;"),
        format!("{source}\nclass More {{\n publishAgain() {{ let c: EventsId = new EventsId(EmitterConst.ADD_EVENT_ID); emitter.emit(c); }}\n}}"),
    ] {verify(&changed,false);}
    verify(source, true);
}

#[path = "ts_nominal_cases/mod.rs"]
mod ts_nominal_cases;

#[test]
fn arkui_state_write_navigation_retracts_in_warm_and_fresh_indexes() {
    use serde_json::json;
    const SOURCE: &str = include_str!("fixtures/arkui-state.ets");
    let dir = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    let path = "Page.ets";
    let check = |store: &mut Store, source: &str, expected: &[&str]| {
        put(dir.path(), path, source);
        let report = index(store, dir.path(), "r", &Default::default()).unwrap();
        let snapshot = store.snapshot("r").unwrap().unwrap();
        let f = snapshot.files.iter().find(|f| f.path == path).unwrap();
        assert!(f.source.is_none(), "retention is opt-in");
        let mut got: Vec<_> = f
            .edges
            .iter()
            .filter(|e| e.metadata["synthesizedBy"] == "arkui-state")
            .map(|e| {
                assert_eq!(e.kind, "possible_render_impact");
                assert_eq!(e.metadata["runtimeVerified"], false);
                let node = f.nodes.iter().find(|n| n.id == e.target).unwrap();
                assert_eq!(node.qualified_name, "Page::build");
                f.nodes
                    .iter()
                    .find(|n| n.id == e.source)
                    .unwrap()
                    .name
                    .as_str()
            })
            .collect();
        got.sort_unstable();
        assert_eq!(got, expected);
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, dir.path(), "r", &Default::default()).unwrap();
        assert_eq!(snapshot, fresh.snapshot("r").unwrap().unwrap());
        for command in ["impact", "callers"] {
            let out = store
                .query(
                    Some("r"),
                    command,
                    &json!({"symbol":"build","file":path,"depth":1}),
                )
                .unwrap();
            let rows = out["edges"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["kind"] == "possible_render_impact")
                .count();
            assert_eq!(
                rows,
                if command == "impact" {
                    expected.len()
                } else {
                    0
                }
            );
        }
        for writer in ["addTodo", "reset", "describeCount"] {
            let out = store
                .query(Some("r"), "callees", &json!({"symbol":writer,"file":path}))
                .unwrap();
            assert!(out["edges"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["kind"] != "possible_render_impact"));
        }
        report.published
    };
    assert!(check(&mut store, SOURCE, &["addTodo", "reset"]));
    assert!(!check(&mut store, SOURCE, &["addTodo", "reset"]));
    check(
        &mut store,
        &SOURCE.replace("this.count = 0;", "return;"),
        &["addTodo"],
    );
    check(
        &mut store,
        &SOURCE.replace("@State count", "count"),
        &["addTodo"],
    );
    check(
        &mut store,
        &SOURCE.replace("@State todos", "todos"),
        &["reset"],
    );
    check(&mut store, &SOURCE.replace("@Entry\n", ""), &[]);
    check(&mut store, SOURCE, &["addTodo", "reset"]);
}


fn reexports(s: &Snapshot, path: &str) -> Vec<(String, String, u32, u32)> {
    let mut out = vec![];
    for file in s.files.iter().filter(|f| f.path == path) {
        for e in file.edges.iter().filter(|e| e.metadata["basis"] == "esm-named-reexport") {
            assert_eq!(e.kind, "imports");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let target = s.files.iter().flat_map(|f| &f.nodes).find(|n| n.id == e.target).unwrap();
            let r = file.references.iter().find(|r| r.from_node_id == e.source
                && r.reference_kind == "imports" && Some(r.line) == e.line && Some(r.column) == e.column).unwrap();
            assert!(file.nodes.iter().any(|n| n.id == r.from_node_id && n.kind == "file"));
            out.push((target.file_path.clone(), target.name.clone(), r.line, r.column));
        }
    }
    out.sort();
    out
}

#[test]
fn named_reexports_use_source_side_sites_not_local_or_other_provider_names() {
    let d = tempdir().unwrap();
    let root = d.path();
    let mut st = Store::memory().unwrap();
    let source = "import { realHelper } from './decoy';\n/* 🧪 */ export { realHelper as first } from './util'; export { realHelper as second } from './alt';\nexport function direct(){return realHelper()}\n";
    for p in ["util.ts", "alt.ts", "decoy.ts"] { put(root, p, "export function realHelper(){return 1}\n"); }
    put(root, "index.ts", source);
    put(root, "typed.ts", "export type Shape = { ok: true };\n");
    put(root, "types.ts", "export type { Shape as Alias } from './typed';\n");
    put(root, "default.ts", "export { realHelper as default } from './util';\n");
    put(root, "chain.ts", "export { first as forwarded } from './index';\n");
    put(root, "consumer.ts", "import { first } from './index'; export function use(){return first()}\n");
    index(&mut st, root, "r", &Default::default()).unwrap();
    let g = st.snapshot("r").unwrap().unwrap();
    let line = source.lines().nth(1).unwrap();
    let cols = line.match_indices("realHelper").map(|(i, _)| line[..i].encode_utf16().count() as u32).collect::<Vec<_>>();
    assert_eq!(reexports(&g, "index.ts"), [
        ("alt.ts".into(), "realHelper".into(), 2, cols[1]),
        ("util.ts".into(), "realHelper".into(), 2, cols[0]),
    ]);
    assert_eq!(reexports(&g, "types.ts"), [("typed.ts".into(), "Shape".into(), 1, 14)]);
    assert_eq!(reexports(&g, "default.ts"), [("util.ts".into(), "realHelper".into(), 1, 9)]);
    assert_eq!(reexports(&g, "chain.ts"), [("util.ts".into(), "realHelper".into(), 1, 9)]);
    assert_eq!(callees(&g, "index.ts", "direct"), [("decoy.ts".into(), "realHelper".into())]);
    assert_eq!(callees(&g, "consumer.ts", "use"), [("util.ts".into(), "realHelper".into())]);
    let raw = st.raw_cache("r").unwrap();
    for f in &g.files {
        let (_, cached) = raw.iter().find(|(_, x)| x.path == f.path).unwrap();
        assert_eq!(cached.references, f.references);
        assert!(cached.edges.iter().all(|e| e.metadata["basis"] != "esm-named-reexport"));
    }
}

#[test]
fn named_reexports_withhold_missing_ambiguous_or_opaque_remote_sites_without_fallback() {
    let d = tempdir().unwrap();
    let root = d.path();
    let mut st = Store::memory().unwrap();
    put(root, "alt.ts", "export function realHelper(){return 2}\n");
    let base = "const realHelper=()=>7; import './alt';\n";
    put(root, "forward.ts", "export { helper as second } from './index';\n");
    for (name, provider, export, want, chained) in [
        ("local_shadow", "export function realHelper(){return 1}", "export { realHelper as helper } from './util';", true, true),
        ("missing", "export function realHelper(){return 1}", "export { realHelper as helper } from './missing';", false, false),
        ("private", "function realHelper(){return 1} export {}", "export { realHelper as helper } from './util';", false, false),
        ("duplicate_public_alias", "export function realHelper(){return 1}", "export { realHelper as helper } from './util'; export { realHelper as helper } from './alt';", false, false),
        ("escaped_origin", "export function realHelper(){return 1}", "export { realHelper as helper } from './ut\\u0069l';", false, false),
        ("external", "export function realHelper(){return 1}", "export { realHelper as helper } from 'util';", false, false),
        ("wildcard", "export function realHelper(){return 1}", "export * from './util';", false, false),
        ("namespace_star", "export function realHelper(){return 1}", "export * as helpers from './util';", false, false),
        ("source_default", "export default function realHelper(){return 1}", "export { default as helper } from './util';", false, true),
    ] {
        put(root, "util.ts", provider);
        put(root, "index.ts", &format!("{base}{export}\n"));
        index(&mut st, root, "r", &Default::default()).unwrap();
        let g = st.snapshot("r").unwrap().unwrap();
        assert_eq!(reexports(&g, "index.ts").len(), usize::from(want), "{name}");
        assert_eq!(reexports(&g, "forward.ts").len(), usize::from(chained), "{name}");
        let barrel = g.files.iter().find(|f| f.path == "index.ts").unwrap();
        assert!(barrel.edges.iter().filter(|e| e.kind == "imports" && e.line == Some(2))
            .all(|e| e.metadata["basis"] == "esm-named-reexport"), "{name}");
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, root, "r", &Default::default()).unwrap();
        assert_eq!(g.files, fresh.snapshot("r").unwrap().unwrap().files, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn named_reexport_selected_source_proof_retracts_and_restores() {
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    let mut st = Store::memory().unwrap();
    let src = "export { realHelper as helper } from './util';\n";
    put(&root, "util.ts", "export function realHelper(){return 1}\n");
    put(&root, "index.ts", src);
    index(&mut st, &root, "r", &Default::default()).unwrap();
    let before = st.snapshot("r").unwrap().unwrap();
    assert_eq!(reexports(&before, "index.ts").len(), 1);
    assert!(!index(&mut st, &root, "r", &Default::default()).unwrap().published);
    let key = cg_indexer::checkout_identity(&root, &fs::File::open(&root).unwrap()).unwrap();
    st.set_provenance("r", &before.revision, &serde_json::json!({"origin":"worktree","_localCliRoot":key})).unwrap();
    for (source, expected) in [("function realHelper(){return 1}\n", 0), ("export function realHelper(){return 1}\n", 1)] {
        put(&root, "util.ts", source);
        let revision = st.snapshot("r").unwrap().unwrap().revision;
        cg_indexer::sync_paths(&mut st, fs::File::open(&root).unwrap(), &root, "r", &revision, &["util.ts".into()]).unwrap();
        let g = st.snapshot("r").unwrap().unwrap();
        assert_eq!(reexports(&g, "index.ts").len(), expected);
        let mut fresh = Store::memory().unwrap();
        index(&mut fresh, &root, "r", &Default::default()).unwrap();
        assert_eq!(g.files, fresh.snapshot("r").unwrap().unwrap().files);
    }
    assert_eq!(st.snapshot("r").unwrap().unwrap().files, before.files);
}

#[test]
fn named_reexport_does_not_override_source_intermediate_or_provider_scip() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)] struct Doc {
        #[prost(string, tag="1")] path: String,
        #[prost(string, tag="5")] text: String,
        #[prost(int32, tag="6")] encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)] struct Artifact { #[prost(message, repeated, tag="2")] docs: Vec<Doc> }
    let d = tempdir().unwrap();
    let root = d.path().join("repo"); fs::create_dir(&root).unwrap();
    let files = [("api.ts", "export function call(){return 1}\n"),
        ("inner.ts", "export { call as middle } from './api';\n"),
        ("outer.ts", "export { middle as final } from './inner';\n")];
    for (p, s) in files { put(&root, p, s); }
    for covered in [None, Some(0), Some(1), Some(2)] {
        let mut st = Store::memory().unwrap();
        let mut opts = cg_indexer::IndexOptions::default();
        if let Some(ix) = covered {
            let (path,text) = files[ix]; let dst = d.path().join("authority.scip");
            fs::write(&dst, Artifact { docs: vec![Doc { path: path.into(), text: text.into(), encoding: 1 }] }.encode_to_vec()).unwrap();
            opts.scip = vec![dst];
        }
        index(&mut st, &root, "r", &opts).unwrap();
        let g=st.snapshot("r").unwrap().unwrap();
        assert_eq!(reexports(&g, "outer.ts").len(), usize::from(covered.is_none()), "{covered:?}");
    }
}
