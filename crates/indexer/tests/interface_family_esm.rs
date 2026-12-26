use cg_core::{GraphFile,Snapshot,Store};
use cg_indexer::{index,IndexOptions};
use serde_json::{json,Value};
use std::fs;
use std::path::Path;

// Same literal source fixture as the independently observed old local CLI
// baseline: direct named aliases qualify; multi/namespace/barrel stay omitted.
const FIXTURE:[(&str,&str);10]=[
    ("nodes.ts","export interface Port { serve(): number; }\nexport class Local implements Port { serve() { return 7; } }\n"),
    ("named.ts","import { Port } from './nodes';\nexport class Named implements Port { serve() { return 8; } }\n"),
    ("alias.ts","import { Port as Alias } from './nodes';\nexport class Aliased implements Alias { serve() { return 9; } }\n"),
    ("type_alias.ts","import type { Port as TypeAlias } from './nodes';\nexport class TypeAliased implements TypeAlias { serve() { return 10; } }\n"),
    ("multi.ts","import { Port as MultiPort, Local } from './nodes';\nexport class Multi implements MultiPort { serve() { return 11; } }\n"),
    ("barrel.ts","export { Port } from './nodes';\n"),
    ("via_barrel.ts","import { Port } from './barrel';\nexport class ViaBarrel implements Port { serve() { return 12; } }\n"),
    ("namespace.ts","import * as Api from './nodes';\nexport class Namespace implements Api.Port { serve() { return 13; } }\n"),
    ("decoy.ts","export interface Port { serve(): number; }\n"),
    ("via_decoy.ts","import { Port } from './decoy';\nexport class ViaDecoy implements Port { serve() { return 14; } }\n"),
];
fn put_fixture(dir:&Path) {for (path,text) in FIXTURE {fs::write(dir.join(path),text).unwrap();}}
fn sig(s:&Snapshot,path:&str)->String {
    let n:Vec<_>=s.files.iter().filter(|f|f.path==path).flat_map(|f|&f.nodes)
        .filter(|n|n.is_ts_interface_signature() && n.qualified_name=="Port::serve").collect();
    assert_eq!(n.len(),1);n[0].id.clone()
}
fn query(s:&Store,rev:&str,id:&str,expanded:bool)->Value {
    let args=if expanded {json!({"id":id,"includeDirectNamedEsm":true})} else {json!({"id":id})};
    s.navigate_local_cancellable("r",rev,"interfaceFamily",&args,||false).unwrap()
}
fn counts(v:&Value,declared:usize,admitted_cross:usize,omitted_cross:usize) {
    assert_eq!(v["result"]["declaredClassCount"],declared);
    assert_eq!(v["result"]["admittedCrossFileSources"],admitted_cross);
    assert_eq!(v["result"]["omittedCrossFileSources"],omitted_cross);
    assert_eq!(v["result"]["runtimeVerified"],false);
}

#[test]
fn actual_direct_named_esm_is_opt_in_and_keeps_old_graph_revision() {
    let dir=tempfile::tempdir().unwrap();
    put_fixture(dir.path());
    let mut store=Store::memory().unwrap();
    let opts=IndexOptions::default();
    let publish=|s:&mut Store|{index(s,dir.path(),"r",&opts).unwrap();s.snapshot("r").unwrap().unwrap()};
    let first=publish(&mut store);
    let id=sig(&first,"nodes.ts");
    let ordinary=query(&store,&first.revision,&id,false);
    assert_eq!(ordinary["result"]["declaredClassCount"],1);
    assert_eq!(ordinary["result"]["omittedCrossFileSources"],6);
    assert!(ordinary["result"].get("admittedCrossFileSources").is_none());
    let explicit_false=store.navigate_local_cancellable("r",&first.revision,"interfaceFamily",&json!({"id":id,"includeDirectNamedEsm":false}),||false).unwrap();
    assert_eq!(explicit_false,ordinary);
    let expanded=query(&store,&first.revision,&id,true);
    counts(&expanded,4,3,3);
    assert_eq!(expanded["result"]["sameFileDeclaredClassCount"],1);
    assert_eq!(expanded["result"]["uniqueIndexedDirectMethodCount"],4);
    for (path,name,col) in [("alias.ts","Aliased",32),("named.ts","Named",30),("type_alias.ts","TypeAliased",36)] {
        let row=expanded["result"]["samples"].as_array().unwrap().iter().find(|r|r["class"]["filePath"]==path).unwrap();
        assert_eq!(row["class"]["name"],name);
        assert_eq!(row["basis"],"esm-export");
        assert_eq!(row["implementsSites"],json!([{"line":2,"column":col}]));
        assert_eq!(row["member"]["qualifiedName"],format!("{name}::serve"));
        assert_eq!(row["runtimeVerified"],false);
    }
    assert_eq!(expanded["result"]["samples"].as_array().unwrap().len(),4);
    assert_eq!(expanded["revision"],first.revision);
    assert_eq!(store.snapshot("r").unwrap().unwrap(),first);
    counts(&query(&store,&first.revision,&sig(&first,"decoy.ts"),true),1,1,0);
    assert!(store.navigate_local_cancellable("r",&first.revision,"interfaceFamily",&json!({"id":id,"includeDirectNamedEsm":"true"}),||false).is_err());
    // Retarget an otherwise identical alias to a different exact interface.
    fs::write(dir.path().join("alias.ts"),FIXTURE[2].1.replace("./nodes","./decoy")).unwrap();
    let edited=publish(&mut store);
    assert!(store.navigate_local_cancellable("r",&first.revision,"interfaceFamily",&json!({"id":id,"includeDirectNamedEsm":true}),||false).is_err());
    counts(&query(&store,&edited.revision,&id,true),3,2,3);
    counts(&query(&store,&edited.revision,&sig(&edited,"decoy.ts"),true),2,2,0);
    // A competing indexed relative extension must not inherit the resolver's
    // priority choice as a stronger or more certain declaration certificate.
    fs::write(dir.path().join("alias.ts"),FIXTURE[2].1).unwrap();
    fs::write(dir.path().join("nodes.tsx"),"export interface Port { serve(): number; }").unwrap();
    let competing=publish(&mut store);
    counts(&query(&store,&competing.revision,&id,true),1,0,6);
    fs::remove_file(dir.path().join("nodes.tsx")).unwrap();
    assert_eq!(publish(&mut store),first);
    let mut fresh=Store::memory().unwrap();
    assert_eq!(publish(&mut fresh).files,first.files);
    assert_eq!(query(&fresh,&first.revision,&id,true),expanded);
    assert!(!index(&mut store,dir.path(),"r",&opts).unwrap().published);
}

#[test]
fn authored_missing_compiler_owned_and_ambiguous_evidence_is_not_guessed() {
    let dir=tempfile::tempdir().unwrap();
    put_fixture(dir.path());
    let mut native=Store::memory().unwrap();
    index(&mut native,dir.path(),"r",&Default::default()).unwrap();
    let base=native.snapshot("r").unwrap().unwrap();
    let id=sig(&base,"nodes.ts");
    for variant in ["missing-raw","wrong-target-file","wrong-binding-site","wrong-implements-site","wrong-import-signature","duplicate-alias","compiler-owned"] {
        let mut graph=base.clone();
        let other_target=graph.files.iter().find(|f|f.path=="decoy.ts").unwrap().nodes.iter().find(|n|n.kind=="file").unwrap().id.clone();
        let alias:&mut GraphFile=graph.files.iter_mut().find(|f|f.path=="alias.ts").unwrap();
        match variant {
            "missing-raw"=>alias.references.retain(|r|!(r.reference_kind=="imports"&&r.reference_name=="Alias")),
            "wrong-target-file"=>alias.edges.iter_mut().find(|e|e.kind=="imports"&&e.metadata["basis"]=="esm-file").unwrap().target=other_target,
            "wrong-binding-site"=>alias.edges.iter_mut().find(|e|e.kind=="imports"&&e.metadata["basis"]=="esm-export").unwrap().column=Some(0),
            "wrong-implements-site"=>alias.edges.iter_mut().find(|e|e.kind=="implements").unwrap().column=Some(0),
            "wrong-import-signature"=>alias.nodes.iter_mut().find(|n|n.kind=="import").unwrap().signature=Some("import { Port as Wrong } from './nodes';".into()),
            "duplicate-alias"=>{
                let mut r=alias.references.iter().find(|r|r.reference_kind=="imports"&&r.reference_name=="Alias").unwrap().clone();
                r.column+=1;alias.references.push(r);
            }
            "compiler-owned"=>alias.nodes.iter_mut().find(|n|n.kind=="file").unwrap().metadata["scipDocumentHash"]=json!("owned"),
            _=>unreachable!(),
        }
        graph.revision=variant.into();
        let mut store=Store::memory().unwrap();store.replace(&graph).unwrap();
        let v=query(&store,variant,&id,true);
        counts(&v,3,2,4);
        assert_eq!(store.snapshot("r").unwrap().unwrap(),graph);
    }
}

#[test]
fn expanded_fact_file_budget_refuses_only_the_opt_in_profile() {
    let dir=tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nodes.ts"),FIXTURE[0].1).unwrap();
    // Root plus 32 additional candidate source files exceeds the total 32-file cap.
    for i in 0..32 {
        fs::write(dir.path().join(format!("remote{i}.ts")),
            format!("import {{ Port }} from './nodes';\nexport class Remote{i} implements Port {{ serve() {{ return {i}; }} }}")).unwrap();
    }
    let mut store=Store::memory().unwrap();index(&mut store,dir.path(),"r",&Default::default()).unwrap();
    let graph=store.snapshot("r").unwrap().unwrap();
    let id=sig(&graph,"nodes.ts");
    assert_eq!(query(&store,&graph.revision,&id,false)["result"]["omittedCrossFileSources"],32);
    let error=store.navigate_local_cancellable("r",&graph.revision,"interfaceFamily",&json!({"id":id,"includeDirectNamedEsm":true}),||false).unwrap_err();
    assert!(error.to_string().contains("file evidence budget"),"{error:#}");
    assert_eq!(store.snapshot("r").unwrap().unwrap(),graph);
}
