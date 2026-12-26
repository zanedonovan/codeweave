use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::json;
use std::fs;

const SOURCE: &str = "export interface INodeType { execute(): unknown; }\nexport class HttpNode implements INodeType { execute() { return 0; } }\nexport class SetNode implements INodeType { execute() { return 1; } }\nexport interface Contract { /* 😀 */ read(key: string): number; }\nexport function useUnknown() { return unknown.execute(); }\n";
fn signature(n: &cg_core::Node) -> bool {
    n.metadata["model"] == "ts-interface-method-signature"
}
fn admitted(f: &GraphFile) -> Vec<&cg_core::Node> {
    f.nodes.iter().filter(|n| signature(n)).collect()
}

#[test]
fn raw_oracle_unchanged_and_canonical_contracts_have_exact_ownership() {
    let path = "src/nodes.ts";
    let raw = cg_extract::extract_raw(path, SOURCE, "typescript").unwrap();
    let published = cg_extract::extract(path, SOURCE, "typescript").unwrap();
    assert!(admitted(&raw).is_empty());
    let methods = admitted(&published);
    assert_eq!(methods.len(), 2);
    for (owner, name, line, expected_signature) in [
        ("INodeType", "execute", 1, "(): unknown"),
        ("Contract", "read", 4, "(key: string): number"),
    ] {
        let n = methods.iter().find(|n| n.name == name).unwrap();
        let parent = published.nodes.iter().find(|n| n.kind == "interface" && n.name == owner).unwrap();
        let text = SOURCE.lines().nth((line-1) as usize).unwrap();
        let start = text.find(&format!("{name}(")).unwrap();
        let end = text[start..].find(';').unwrap()+start;
        assert_eq!(n.qualified_name, format!("{owner}::{name}"));
        assert_eq!(n.kind, "method");
        assert_eq!((n.start_line,n.end_line,n.start_column,n.end_column),
            (line,line,text[..start].encode_utf16().count() as u32,text[..end].encode_utf16().count() as u32));
        assert_eq!(n.signature.as_deref(), Some(expected_signature));
        assert!(n.id.starts_with("ts-interface-method:") && n.id.len() == "ts-interface-method:".len()+64);
        assert_eq!(n.metadata["declarationOnly"], true);
        assert_eq!(n.metadata["runtimeVerified"], false);
        let edges: Vec<_> = published.edges.iter().filter(|e| e.source == n.id || e.target == n.id).collect();
        assert_eq!(edges.len(), 1);
        assert_eq!((edges[0].kind.as_str(),edges[0].source.as_str(),edges[0].target.as_str()),
            ("contains",parent.id.as_str(),n.id.as_str()));
    }
    let ids: std::collections::BTreeSet<_> = methods.iter().map(|n| n.id.as_str()).collect();
    let ordinary: Vec<_> = published.nodes.iter().filter(|n| !signature(n)).collect();
    assert_eq!(ordinary, raw.nodes.iter().collect::<Vec<_>>());
    assert_eq!(published.references, raw.references);
    let unchanged: Vec<_> = published.edges.iter().filter(|e| !ids.contains(e.target.as_str())).collect();
    assert_eq!(unchanged, raw.edges.iter().collect::<Vec<_>>());
}

#[test]
fn plain_signatures_are_distinct_from_executable_methods_and_unsupported_members() {
    let same_line = "export interface A { run(): void; } export interface B { run(): void; } export class C { run() {} }";
    for language in ["typescript", "tsx"] {
        let f = cg_extract::extract("same.ts", same_line, language).unwrap();
        let a = admitted(&f);
        assert_eq!(a.len(), 2);
        let names: std::collections::BTreeSet<_> = a.iter().map(|n| n.qualified_name.as_str()).collect();
        assert_eq!(names, ["A::run","B::run"].into_iter().collect());
        let ids: std::collections::BTreeSet<_> = f.nodes.iter().filter(|n| n.name=="run").map(|n| n.id.as_str()).collect();
        assert_eq!(ids.len(), 3);
    }
    let no = "export interface Over { run(): void; run(x: string): void; }\nexport interface Shape { f: () => void; (): void; new(): Shape; opt?(): void; generic<T>(): T; }\nexport interface Opaque { plain(): void; ['plain'](): void; }\nexport interface Mixed { first(): void; }\nexport interface Mixed { second(): void; }\nexport interface Generic<T> { get(): T; }\nexport interface Base {}\nexport interface Child extends Base { own(): void; }\nnamespace Nested { export interface Hidden { call(): void; } }\n";
    assert!(admitted(&cg_extract::extract("negative.ts", no, "typescript").unwrap()).is_empty());
    // Two global-script interfaces can merge outside a single AST. Neither
    // receives this deliberately module-local declaration projection.
    for (path, source) in [("global-a.ts", "interface Global { run(): void; }"), ("global-b.ts", "interface Global { run(x: number): void; }")] {
        assert!(admitted(&cg_extract::extract(path, source, "typescript").unwrap()).is_empty());
    }
    let source = "export interface Unused { contractOnly(): void; }\nexport function launch() { register(contractOnly); }\n";
    let raw = cg_extract::extract_raw("unused.ts", source, "typescript").unwrap();
    let f = cg_extract::extract("unused.ts", source, "typescript").unwrap();
    assert_eq!(admitted(&f).len(), 1);
    assert_eq!(f.references, raw.references, "declaration must not advertise a new executable fnRef");
}

#[test]
fn interface_name_census_caps_abstain_without_partial_declarations() {
    // At most 512 program children and 256 interface-body children can be
    // inspected by this bounded native profile.
    for extra in [511,512] {
        let mut source=String::from("export interface Limited { run(): void; }\n");
        for i in 0..extra {
            source.push_str(&format!("const item{i} = {i};\n"));
        }
        let graph=cg_extract::extract("root-cap.ts",&source,"typescript").unwrap();
        assert_eq!(admitted(&graph).len(),usize::from(extra==511));
    }
    for count in [256,257] {
        let mut source=String::from("export interface Limited {\n");
        for i in 0..count {
            source.push_str(&format!("method{i}(): void;\n"));
        }
        source.push_str("}\n");
        let graph=cg_extract::extract("body-cap.ts",&source,"typescript").unwrap();
        assert_eq!(admitted(&graph).len(),if count==256 {256} else {0});
    }
}

#[test]
fn publication_retracts_restores_and_never_targets_declaration_with_calls() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("nodes.ts");
    fs::write(&file,SOURCE).unwrap();
    let mut store = Store::memory().unwrap();
    let opts = IndexOptions::default();
    let publish = |st: &mut Store| -> Snapshot {
        index(st,d.path(),"r",&opts).unwrap();
        st.snapshot("r").unwrap().unwrap()
    };
    let initial = publish(&mut store);
    let f = &initial.files[0];
    let declarations = admitted(f);
    assert_eq!(declarations.len(),2);
    let ids: std::collections::BTreeSet<_> = declarations.iter().map(|n| n.id.as_str()).collect();
    assert!(f.edges.iter().filter(|e| ids.contains(e.source.as_str()) || ids.contains(e.target.as_str())).all(|e| e.kind=="contains"));
    assert_eq!(f.edges.iter().filter(|e| e.kind=="implements").count(),2);
    let result=store.query(Some("r"),"node",&json!({"symbol":"INodeType::execute","file":"nodes.ts"})).unwrap();
    let node=&result["nodes"][0];
    assert_eq!(node["qualifiedName"],"INodeType::execute");
    assert_eq!(node["declarationOnly"],true);
    assert_eq!(node["runtimeVerified"],false);
    assert!(node["callers"]["edges"].as_array().unwrap().is_empty());
    fs::write(&file,SOURCE.replace("execute(): unknown;","execute: () => unknown;")).unwrap();
    let edited=publish(&mut store);
    assert_eq!(admitted(&edited.files[0]).len(),1);
    assert_eq!(edited.files[0].edges.iter().filter(|e| e.kind=="implements").count(),2);
    let mut fresh = Store::memory().unwrap();
    assert_eq!(publish(&mut fresh).files,edited.files);
    fs::write(&file,SOURCE).unwrap();
    assert_eq!(publish(&mut store),initial);
    assert!(!index(&mut store,d.path(),"r",&opts).unwrap().published);
}
