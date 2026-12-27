use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use serde_json::{json, Value};
use std::fs;

const QUERY: &str = "processRunExecutionData executeNode execute";
const ENGINE: &str = "import { registry } from './registry';\nexport class WorkflowExecute {\n  processRunExecutionData() { return this.runNode(); }\n  runNode() { return this.executeNode(); }\n  executeNode() {\n    const nodeType = registry.get('http');\n    return nodeType.execute();\n  }\n}";
const REGISTRY: &str = "import type { INodeType } from './nodes';\nclass Registry {\n  private m: Record<string, INodeType> = {};\n  get(k: string): INodeType { return this.m[k]!; }\n}\nexport const registry = new Registry();";

fn family_source(count: usize) -> String {
    let names = [
        "Http", "Set", "If", "Merge", "Code", "Webhook", "Cron", "Func", "NoOp",
    ];
    let mut source = String::from("export interface INodeType { execute(): unknown; }");
    for (i, name) in names.iter().take(count).enumerate() {
        source.push_str(&format!(
            "\nexport class {name}Node implements INodeType {{ execute() {{ return {i}; }} }}"
        ));
    }
    source
}

fn publish(store: &mut Store, dir: &std::path::Path, repo: &str) -> Snapshot {
    index(
        store,
        dir,
        repo,
        &IndexOptions {
            store_source: false,
            ..Default::default()
        },
    )
    .unwrap();
    let graph = store.snapshot(repo).unwrap().unwrap();
    assert!(graph.files.iter().all(|f| f.source.is_none()));
    graph
}
fn explore(store: &Store, repo: &str, query: &str) -> Value {
    store
        .query(Some(repo), "explore", &json!({"query":query}))
        .unwrap()
}
fn no_hint(answer: &Value) {
    assert!(answer.get("interfaceFamily").is_none(), "{answer}");
}

fn write_base(dir: &std::path::Path, count: usize) {
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("nodes.ts"), family_source(count)).unwrap();
    fs::write(src.join("engine.ts"), ENGINE).unwrap();
    fs::write(src.join("registry.ts"), REGISTRY).unwrap();
    fs::write(
        dir.join("spannercg.json"),
        r#"{"include":["**/*.ts"],"exclude":[]}"#,
    )
    .unwrap();
}
fn verify_family(store: &Store, graph: &Snapshot, count: u64) {
    let result = explore(store, &graph.repo, QUERY);
    let hint = &result["interfaceFamily"];
    assert_eq!(hint["repo"], graph.repo);
    assert_eq!(hint["revision"], graph.revision);
    assert_eq!(hint["runtimeVerified"], false);
    assert_eq!(hint["declaredClassCount"], count);
    assert_eq!(hint["uniqueIndexedDirectMethodCount"], count);
    assert_eq!(hint["samples"].as_array().unwrap().len(), 8);
    assert_eq!(hint["samplesTruncated"], count > 8);
    let signature = graph
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .find(|n| n.is_ts_interface_signature() && n.qualified_name == "INodeType::execute")
        .unwrap();
    assert_eq!(hint["signatureId"], signature.id);
    let exact = store
        .navigate_local_cancellable(
            &graph.repo,
            &graph.revision,
            "interfaceFamily",
            &json!({"id":signature.id}),
            || false,
        )
        .unwrap();
    assert_eq!(hint["interface"], exact["result"]["interface"]);
    assert_eq!(
        hint["declaredClassCount"],
        exact["result"]["declaredClassCount"]
    );
    for (sample, certified) in hint["samples"]
        .as_array()
        .unwrap()
        .iter()
        .zip(exact["result"]["samples"].as_array().unwrap())
    {
        assert_eq!(sample["id"], certified["member"]["id"]);
        assert_eq!(
            sample["qualifiedName"],
            certified["member"]["qualifiedName"]
        );
        assert_eq!(sample["filePath"], "src/nodes.ts");
        assert_eq!(sample["startLine"], certified["member"]["startLine"]);
        assert_eq!(sample["startColumn"], certified["member"]["startColumn"]);
        assert!(result["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"] == sample["id"]));
    }
    let ids: Vec<_> = hint["samples"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["id"])
        .collect();
    for edge in result["edges"].as_array().unwrap() {
        assert!(
            !ids.contains(&&edge["to"]["id"]),
            "no invented dispatch edge: {edge}"
        );
    }
    assert!(result["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|n| n["code"]["available"] != true));
    assert_eq!(&store.snapshot(&graph.repo).unwrap().unwrap(), graph);
}

#[test]
fn ordinary_explore_threshold_decoys_and_exact_authority() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("src/nodes.ts");
    let mut store = Store::memory().unwrap();
    write_base(root, 9);
    let nine = publish(&mut store, root, "r");
    verify_family(&store, &nine, 9);
    let original = explore(&store, "r", QUERY);
    assert!(
        !index(
            &mut store,
            root,
            "r",
            &IndexOptions {
                store_source: false,
                ..Default::default()
            }
        )
        .unwrap()
        .published
    );
    verify_family(&store, &nine, 9);
    no_hint(&explore(&store, "r", "processRunExecutionData executeNode"));
    no_hint(&explore(
        &store,
        "r",
        "processRunExecutionData executeNode EXECUTE",
    ));

    // Actual threshold and warm/fresh convergence on compiler-valid source.
    for count in [3, 7, 8] {
        fs::write(&file, family_source(count)).unwrap();
        let snapshot = publish(&mut store, root, "r");
        if count == 8 {
            verify_family(&store, &snapshot, 8);
        } else {
            no_hint(&explore(&store, "r", QUERY));
        }
    }
    fs::write(&file, family_source(9)).unwrap();
    let restored = publish(&mut store, root, "r");
    assert_eq!(restored, nine);
    let mut fresh = Store::memory().unwrap();
    let cold = publish(&mut fresh, root, "r");
    assert_eq!(cold, nine);
    assert_eq!(explore(&fresh, "r", QUERY), original);

    let cross = root.join("src/cross.ts");
    fs::write(&cross,"import type { INodeType } from './nodes';\nexport class Cross implements INodeType { execute() { return 42; } }").unwrap();
    publish(&mut store, root, "r");
    no_hint(&explore(&store, "r", QUERY));
    fs::remove_file(cross).unwrap();
    let duplicate = root.join("src/other.ts");
    fs::write(&duplicate,"export interface OtherType { execute(): unknown; }\nexport class OtherNode implements OtherType { execute() { return 1; } }").unwrap();
    publish(&mut store, root, "r");
    no_hint(&explore(&store, "r", QUERY));
    fs::remove_file(duplicate).unwrap();
    let decoy = root.join("src/decoy.ts");
    fs::write(&decoy,"export function execute(): number { return 1; }\nexport class Unrelated { execute() { return 2; } }").unwrap();
    let isolated = publish(&mut store, root, "r");
    verify_family(&store, &isolated, 9);
    fs::remove_file(decoy).unwrap();

    // Oversized identity or oversized file roster cannot be sampled as a complete family.
    fs::write(
        &file,
        family_source(9).replace(
            "Node implements",
            &format!("{}Node implements", "Long".repeat(180)),
        ),
    )
    .unwrap();
    publish(&mut store, root, "r");
    no_hint(&explore(&store, "r", QUERY));
    let mut many = family_source(9);
    for i in 0..128 {
        many.push_str(&format!("\nexport const unrelated{i} = {i};"));
    }
    fs::write(&file, many).unwrap();
    publish(&mut store, root, "r");
    no_hint(&explore(&store, "r", QUERY));

    let peer = tempfile::tempdir().unwrap();
    fs::create_dir(peer.path().join("src")).unwrap();
    fs::write(
        peer.path().join("src/decoy.ts"),
        "export function unrelated(): number { return 1; }",
    )
    .unwrap();
    publish(&mut store, peer.path(), "peer");
    no_hint(&explore(&store, "peer", QUERY));
    let pipeline = tempfile::tempdir().unwrap();
    fs::write(pipeline.path().join("pipeline.ts"),"export function stepOne() { return stepTwo(); }\nexport function stepTwo() { return stepThree(); }\nexport function stepThree() { return 3; }").unwrap();
    publish(&mut store, pipeline.path(), "pipeline");
    no_hint(&explore(&store, "pipeline", "stepOne stepThree"));
}

#[test]
fn ordinary_explore_refuses_raw_omission_compiler_ownership_and_incomplete_file() {
    let dir = tempfile::tempdir().unwrap();
    write_base(dir.path(), 9);
    let mut native = Store::memory().unwrap();
    let graph = publish(&mut native, dir.path(), "r");
    for mode in [
        "missing-proof",
        "compiler-owned",
        "diagnostic",
        "missing-edge",
        "foreign-tagged-proof",
    ] {
        let mut authored = graph.clone();
        authored.revision = mode.into();
        let file = authored
            .files
            .iter_mut()
            .find(|f| f.path == "src/nodes.ts")
            .unwrap();
        match mode {
            "missing-proof" => {
                let i = file
                    .references
                    .iter()
                    .position(|r| r.reference_kind == "implements")
                    .unwrap();
                file.references.remove(i);
            }
            "compiler-owned" => {
                file.nodes
                    .iter_mut()
                    .find(|n| n.is_ts_interface_signature())
                    .unwrap()
                    .metadata["scipDocumentHash"] = json!("compiler-owned");
            }
            "diagnostic" => file
                .diagnostics
                .push("authored incomplete source facts".into()),
            "missing-edge" => {
                let i = file
                    .edges
                    .iter()
                    .position(|e| e.kind == "implements")
                    .unwrap();
                file.edges.remove(i);
            }
            "foreign-tagged-proof" => {
                let mut extra = file
                    .references
                    .iter()
                    .find(|r| r.reference_kind == "implements")
                    .unwrap()
                    .clone();
                extra.source_file_path = Some("foreign/nodes.ts".into());
                file.references.push(extra);
            }
            _ => unreachable!(),
        }
        let mut store = Store::memory().unwrap();
        store.replace(&authored).unwrap();
        if mode == "foreign-tagged-proof" {
            // The legitimate raw source site and all nine exact graph relations
            // remain: only ordinary Explore's stricter zero-omission profile refuses.
            let id = graph
                .files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.is_ts_interface_signature())
                .unwrap()
                .id
                .clone();
            let explicit = store
                .navigate_local_cancellable("r", mode, "interfaceFamily", &json!({"id":id}), || {
                    false
                })
                .unwrap();
            assert_eq!(explicit["result"]["declaredClassCount"], 9);
        }
        no_hint(&explore(&store, "r", QUERY));
    }
}
