use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index,IndexOptions};
use serde_json::{json,Value};
use std::fs;

fn family_source(count:usize,implement:bool)->String {
    let mut source=String::from("export interface INodeType { execute(): unknown; }\n");
    for i in 0..count {
        source.push_str(&format!("export class Worker{i} {} {{ execute() {{ return {i}; }} }}\n",
            if implement {"implements INodeType"} else {""}));
    }
    source
}
fn signature(s:&Snapshot,path:&str)->String {
    let mut nodes=s.files.iter().filter(|f| f.path==path).flat_map(|f|&f.nodes)
        .filter(|n|n.is_ts_interface_signature() && n.qualified_name=="INodeType::execute");
    let id=nodes.next().unwrap().id.clone();assert!(nodes.next().is_none());id
}
fn family(store:&Store,rev:&str,id:&str)->Value {
    store.navigate_local_cancellable("r",rev,"interfaceFamily",&json!({"id":id}),||false).unwrap()
}

#[test]
fn actual_direct_family_counts_cross_file_omission_and_read_only_revisions() {
    let d=tempfile::tempdir().unwrap();
    let dir=d.path();
    let file=dir.join("nodes.ts");
    fs::write(&file,family_source(9,true)).unwrap();
    fs::write(dir.join("decoy.ts"),"export interface INodeType { execute(): unknown; }\nexport class Decoy implements INodeType { execute() { return 'P209B_PRIVATE'; } }").unwrap();
    fs::write(dir.join("cross.ts"),"import type { INodeType } from './nodes';\nexport class Cross implements INodeType { execute() { return 12; } }").unwrap();
    let mut store=Store::memory().unwrap();
    let opts=IndexOptions{store_source:true,..Default::default()};
    let publish=|s:&mut Store|{index(s,dir,"r",&opts).unwrap();s.snapshot("r").unwrap().unwrap()};
    let first=publish(&mut store);
    let id=signature(&first,"nodes.ts");
    let answer=family(&store,&first.revision,&id);
    assert_eq!(answer["repo"],"r");
    assert_eq!(answer["revision"],first.revision);
    let v=&answer["result"];
    assert_eq!(v["declaredClassCount"],9);
    assert_eq!(v["uniqueIndexedDirectMethodCount"],9);
    assert_eq!(v["ambiguousIndexedMemberCount"],0);
    assert_eq!(v["omittedCrossFileSources"],1);
    assert_eq!(v["omittedUnqualifiedSources"],0);
    assert_eq!(v["samples"].as_array().unwrap().len(),8);
    assert_eq!(v["samplesTruncated"],true);
    for row in v["samples"].as_array().unwrap() {
        assert_eq!(row["class"]["filePath"],"nodes.ts");
        assert_eq!(row["member"]["filePath"],"nodes.ts");
        assert_eq!(row["member"]["name"],"execute");
        assert_eq!(row["memberDisposition"],"uniqueIndexedDirectMethod");
        assert_eq!(row["implementsSites"].as_array().unwrap().len(),1);
        assert_eq!(row["basis"],"same-file");
        assert_eq!(row["runtimeVerified"],false);
    }
    assert_eq!(v["runtimeVerified"],false);
    assert!(!answer.to_string().contains("P209B_PRIVATE"));
    assert_eq!(family(&store,&first.revision,&signature(&first,"decoy.ts"))["result"]["declaredClassCount"],1);
    assert_eq!(store.snapshot("r").unwrap().unwrap(),first);
    let class=first.files.iter().flat_map(|f|&f.nodes).find(|n|n.kind=="class" && n.name=="Worker0").unwrap();
    assert!(store.navigate_local_cancellable("r",&first.revision,"interfaceFamily",&json!({"id":class.id}),||false).is_err());
    assert!(store.navigate_local_cancellable("r",&first.revision,"interfaceFamily",&json!({"id":id,"limit":1000}),||false).is_err());

    // A cross-file source alone does not contribute to the initial same-file count.
    // A changed retained source graph produces a different published revision.
    fs::write(&file,family_source(3,true)).unwrap();
    let edited=publish(&mut store);
    assert_eq!(signature(&edited,"nodes.ts"),id);
    assert!(store.navigate_local_cancellable("r",&first.revision,"interfaceFamily",&json!({"id":id}),||false).is_err());
    assert_eq!(family(&store,&edited.revision,&id)["result"]["declaredClassCount"],3);
    fs::write(&file,family_source(9,false)).unwrap();
    let empty=publish(&mut store);
    let empty_result=family(&store,&empty.revision,&id);
    assert_eq!(empty_result["result"]["declaredClassCount"],0);
    assert_eq!(empty_result["result"]["omittedCrossFileSources"],1);
    assert_eq!(empty_result["result"]["samples"].as_array().unwrap().len(),0);
    fs::write(&file,family_source(9,true)).unwrap();
    assert_eq!(publish(&mut store),first);
    let mut fresh=Store::memory().unwrap();
    let new=publish(&mut fresh);
    assert_eq!(new.files,first.files);
    assert_eq!(family(&fresh,&new.revision,&id),answer);
    assert!(!index(&mut store,dir,"r",&opts).unwrap().published);

    // Direct class relation, inherited implementation. Do not equate absence
    // of a direct stored member with absence of an implementation at runtime.
    fs::write(&file,"export interface INodeType { execute(): unknown; }\nclass Parent { execute() { return 0; } }\nexport class Child extends Parent implements INodeType {}\n").unwrap();
    let inherited=publish(&mut store);
    let v=family(&store,&inherited.revision,&id);
    assert_eq!(v["result"]["declaredClassCount"],1);
    assert_eq!(v["result"]["uniqueIndexedDirectMethodCount"],0);
    assert_eq!(v["result"]["samples"][0]["memberDisposition"],"noIndexedDirectMember");
}

#[test]
fn authored_ambiguous_stored_members_and_non_source_relations_do_not_guess() {
    let d=tempfile::tempdir().unwrap();
    fs::write(d.path().join("nodes.ts"),family_source(1,true)).unwrap();
    let mut native=Store::memory().unwrap();index(&mut native,d.path(),"r",&Default::default()).unwrap();
    let mut graph=native.snapshot("r").unwrap().unwrap();
    let id=signature(&graph,"nodes.ts");
    let f=&mut graph.files[0];
    let method=f.nodes.iter().find(|n|n.qualified_name=="Worker0::execute").unwrap().clone();
    let edge=f.edges.iter().find(|e|e.target==method.id && e.kind=="contains").unwrap().clone();
    let mut duplicate=method;
    duplicate.id.push_str(":authored-alternate");
    f.nodes.push(duplicate.clone());
    let mut alternate=edge;
    alternate.target=duplicate.id;
    f.edges.push(alternate);
    graph.revision="authored".into();
    let mut store=Store::memory().unwrap();
    store.replace(&graph).unwrap();
    let r=family(&store,"authored",&id);
    assert_eq!(r["result"]["declaredClassCount"],1);
    assert_eq!(r["result"]["uniqueIndexedDirectMethodCount"],0);
    assert_eq!(r["result"]["ambiguousIndexedMemberCount"],1);
    assert!(r["result"]["samples"][0]["member"].is_null());
    // The exact implements relation must be supported by this file's recorded
    // raw reference and basis, not a bare invented normalized edge.
    let f:&mut GraphFile=&mut graph.files[0];
    f.references.retain(|r|r.reference_kind!="implements");
    graph.revision="no-source".into();store.replace(&graph).unwrap();
    let r=family(&store,"no-source",&id);
    assert_eq!(r["result"]["declaredClassCount"],0);
    assert_eq!(r["result"]["omittedUnqualifiedSources"],1);
    // The total incoming evidence cap fails closed before counting any prefix.
    let edge=graph.files[0].edges.iter().find(|e|e.kind=="implements").unwrap().clone();
    for i in 1..=512 { let mut added=edge.clone();added.column=Some(1000+i);graph.files[0].edges.push(added); }
    graph.revision="over-budget".into();store.replace(&graph).unwrap();
    assert!(store.navigate_local_cancellable("r","over-budget","interfaceFamily",&json!({"id":id}),||false)
        .unwrap_err().to_string().contains("direct evidence budget"));
    // Guessing by marker, name, or a stale/foreign ID is not a family grant.
    assert!(store.navigate_local_cancellable("r","over-budget","interfaceFamily",&json!({"id":"INodeType::execute"}),||false).is_err());
}

#[test]
fn authored_non_instance_members_and_cancelled_reads_are_not_admitted() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nodes.ts"), family_source(1, true)).unwrap();
    let mut native = Store::memory().unwrap();
    index(&mut native, dir.path(), "r", &Default::default()).unwrap();
    let snapshot = native.snapshot("r").unwrap().unwrap();
    let id = signature(&snapshot, "nodes.ts");
    for (revision, property, value) in [
        ("static", "isStatic", json!(true)),
        ("private", "visibility", json!("private")),
        ("protected", "visibility", json!("protected")),
    ] {
        let mut graph = snapshot.clone();
        graph.revision = revision.into();
        let method = graph.files[0].nodes.iter_mut()
            .find(|n| n.qualified_name == "Worker0::execute").unwrap();
        method.metadata[property] = value;
        let mut store = Store::memory().unwrap();
        store.replace(&graph).unwrap();
        let result = family(&store, revision, &id);
        assert_eq!(result["result"]["declaredClassCount"], 1);
        assert_eq!(result["result"]["uniqueIndexedDirectMethodCount"], 0);
        assert_eq!(result["result"]["samples"][0]["memberDisposition"], "unqualifiedIndexedMember");
        assert!(result["result"]["samples"][0]["member"].is_null());
        assert!(store.navigate_local_cancellable("r", revision, "interfaceFamily", &json!({"id":id}), || true).is_err());
    }
}
