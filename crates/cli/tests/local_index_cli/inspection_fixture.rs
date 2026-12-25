// Authored inert valid TypeScript; no original test-runtime or compiler claim.
use anyhow::Result;
use cg_core::{Edge, GraphFile, LocalGraph, Node, Snapshot};
use serde_json::{json, Value};
use std::{fs, path::Path};
pub(super) fn put(root: &Path, peer: bool) -> Result<()> {
    fs::create_dir_all(root.join("src"))?;
    if peer {
        fs::write(
            root.join("src/peer.ts"),
            "export class PeerOnly { read(): number { return 99; } }\n",
        )?;
    } else {
        fs::write(root.join("src/a.ts"), "import { b } from './b';\nexport function a(): number { return b(1); }\nfunction unusedHelper(): number { return 7; }\nexport class Box {\n  read(): number { return a(); }\n}\n")?;
        fs::write(root.join("src/b.ts"), "import { a } from './a';\nexport function b(x: number): number { return x === 0 ? a() : x; }\n")?;
    }
    Ok(())
}
pub(super) fn id(g: &LocalGraph, name: &str, kind: &str, file: &str) -> String {
    let matches: Vec<_> = g
        .nodes()
        .values()
        .filter(|n| n.name == name && n.kind == kind && n.file_path == file)
        .collect();
    assert_eq!(matches.len(), 1, "exact authored declaration {file}:{name}");
    matches[0].id.clone()
}
pub(super) fn requests(g: &LocalGraph) -> Vec<Value> {
    let a = id(g, "a", "function", "src/a.ts");
    let read = id(g, "read", "method", "src/a.ts");
    let owner = id(g, "Box", "class", "src/a.ts");
    vec![
        json!({"operation":"context","id":a}),
        json!({"operation":"ancestors","id":read}),
        json!({"operation":"children","id":owner}),
        json!({"operation":"metrics","id":a}),
        json!({"operation":"dependencies","path":"src/a.ts"}),
        json!({"operation":"dependents","path":"src/a.ts"}),
        json!({"operation":"cycles"}),
        json!({"operation":"unreferenced"}),
        json!({"operation":"unreferenced","kinds":[]}),
        json!({"operation":"unreferenced","kinds":["function"]}),
    ]
}
pub(super) fn expected(g: &LocalGraph, q: &Value) -> Result<Value> {
    let mut fields = q.as_object().unwrap().clone();
    let operation = fields.remove("operation").unwrap();
    // Intentionally the independent existing inspection path, not navigate.
    let result = g.inspect(operation.as_str().unwrap(), &Value::Object(fields))?;
    Ok(json!({"repo":g.repo,"revision":g.revision,"partial":g.partial(),"result":result}))
}
pub(super) fn check(g: &LocalGraph, q: &Value, actual: &Value) -> Result<()> {
    assert_eq!(
        actual,
        &expected(g, q)?,
        "independent inspection SDK mismatch: {q}"
    );
    let r = &actual["result"];
    let a = id(g, "a", "function", "src/a.ts");
    let b = id(g, "b", "function", "src/b.ts");
    let owner = id(g, "Box", "class", "src/a.ts");
    let read = id(g, "read", "method", "src/a.ts");
    let unused = id(g, "unusedHelper", "function", "src/a.ts");
    let has = |rows: &Value, wanted: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .any(|n| n["id"].as_str() == Some(wanted))
    };
    match q["operation"].as_str().unwrap() {
        "context" => {
            assert_eq!(r["focal"]["id"], a);
            assert!(r["outgoingRefs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["node"]["id"].as_str() == Some(b.as_str())
                    && x["edge"]["kind"] == "calls"));
            assert!(r["incomingRefs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["node"]["id"].as_str() == Some(b.as_str())
                    && x["edge"]["kind"] == "calls"));
        }
        "ancestors" => assert!(has(&r["nodes"], &owner)),
        "children" => assert!(has(&r["nodes"], &read)),
        "metrics" => {
            assert!(r["callCount"].as_u64().unwrap() > 0);
            assert!(r["callerCount"].as_u64().unwrap() > 0);
            assert!(r["depth"].as_u64().unwrap() > 0);
        }
        "dependencies" | "dependents" => assert_eq!(r["files"], json!(["src/b.ts"])),
        "cycles" => {
            assert_eq!(r["cycles"], json!([["src/a.ts", "src/b.ts"]]));
            assert_eq!(r["truncated"], false);
        }
        "unreferenced" => {
            if q.get("kinds").is_some_and(|k| *k == json!([])) {
                assert_eq!(r["nodes"], json!([]));
            } else {
                assert!(has(&r["nodes"], &unused));
                assert!(!has(&r["nodes"], &a) && !has(&r["nodes"], &b));
            }
            assert!(r["meaning"]
                .as_str()
                .unwrap()
                .contains("Not proof of dead code"));
        }
        _ => panic!("unexpected authored operation"),
    }
    let encoded = serde_json::to_string(actual)?;
    assert!(!encoded.contains("return 7;") && !encoded.contains("PeerOnly"));
    Ok(())
}
pub(super) fn invalid() -> Vec<Value> {
    let mut bad = vec![
        json!({"operation":"context","id":"bad\nID"}),
        json!({"operation":"context","id":"é".repeat(2049)}),
        json!({"operation":"metrics","id":"n","repo":"peer"}),
        json!({"operation":"ancestors"}),
        json!({"operation":"children","id":null}),
        json!({"operation":"cycles","id":"n"}),
        json!({"operation":"cycles","projectPath":"/elsewhere"}),
        json!({"operation":"unreferenced","kinds":null}),
        json!({"operation":"unreferenced","kinds":"function"}),
        json!({"operation":"unreferenced","kinds":[""]}),
        json!({"operation":"unreferenced","kinds":["bad\n"]}),
        json!({"operation":"unreferenced","kinds":vec!["function";65]}),
        json!({"operation":"unreferenced","kinds":["é".repeat(65)]}),
    ];
    for path in [
        "",
        " ",
        "/src/a.ts",
        "src//a.ts",
        "src/./a.ts",
        "src/../a.ts",
        "src\\a.ts",
        "C:src/a.ts",
        "src/a.ts\n",
    ] {
        bad.push(json!({"operation":"dependencies","path":path}));
        bad.push(json!({"operation":"dependents","path":path}));
    }
    bad.push(json!({"operation":"dependencies","path":"é".repeat(2049)}));
    bad
}
// Deliberately authored graph-boundary data, never a normal-source positive.
pub(super) fn many_cycles() -> Snapshot {
    let mut files = vec![];
    for i in 0..129 {
        for (from, to) in [("a", "b"), ("b", "a")] {
            let path = format!("cycle/{i:03}-{from}.ts");
            let node = format!("n:{path}");
            let target = format!("n:cycle/{i:03}-{to}.ts");
            files.push(GraphFile {
                path: path.clone(),
                language: "typescript".into(),
                content_hash: format!("{i:064x}"),
                nodes: vec![Node {
                    id: node.clone(),
                    name: node.clone(),
                    qualified_name: node.clone(),
                    kind: "function".into(),
                    file_path: path,
                    language: "typescript".into(),
                    start_line: 1,
                    end_line: 1,
                    ..Default::default()
                }],
                edges: vec![Edge {
                    source: node,
                    target,
                    kind: "calls".into(),
                    line: Some(1),
                    column: Some(0),
                    provenance: "tree-sitter".into(),
                    ..Default::default()
                }],
                ..Default::default()
            });
        }
    }
    Snapshot {
        repo: "many-cycles".into(),
        revision: "authored-cycles".into(),
        files,
    }
}
