use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use tempfile::tempdir;
fn run(db: &Path, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_spannercg"))
        .arg("--db")
        .arg(db)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
fn init() -> Value {
    json!({"jsonrpc":"2.0","id":11,"method":"initialize","params":{"clientInfo":{"name":"fixture","version":"1"},"capabilities":{},"protocolVersion":"2025-06-18"}})
}
fn rpc(db: &Path, extra: &[&str], input: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_spannercg"))
        .arg("--db")
        .arg(db)
        .arg("serve")
        .arg("--mcp")
        .args(extra)
        .env_remove("SPANNERCG_MCP_TOOLS")
        .env_remove("SPANNERCG_REPO")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for v in input {
        writeln!(stdin, "{v}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}
fn call(id: i64, name: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":format!("spannercg_{name}"),"arguments":args}})
}
fn value(reply: &Value) -> Value {
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}
#[test]
fn cli_index_read_mcp_and_sync_cleanup() {
    let d = tempdir().unwrap();
    let db = d.path().join("store.sqlite");
    let repo = d.path().join("checkout");
    fs::create_dir(&repo).unwrap();
    fs::write(repo.join("app.py"),"def shared_helper():\n    return 'fixture marker'\n\ndef checkout():\n    return shared_helper()\n").unwrap();
    let root = repo.to_str().unwrap();
    let indexed = run(&db, &["--repo", "sample", "index", root, "--store-source"]);
    assert_eq!(indexed["files"], 1);
    let results = run(&db, &["query", "shared_helper"]);
    assert!(results["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "shared_helper"));
    let replies = rpc(
        &db,
        &[],
        &[
            init(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":12,"method":"tools/list"}),
            call(13, "explore", json!({"query":"shared_helper"})),
            call(14, "node", json!({"file":"app.py"})),
        ],
    );
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "spannercg_explore");
    assert_eq!(tools[0]["annotations"]["readOnlyHint"], true);
    assert!(value(&replies[2]).to_string().contains("fixture marker"));
    assert_eq!(replies[3]["error"]["code"], -32602);
    fs::remove_file(repo.join("app.py")).unwrap();
    fs::write(
        repo.join("replacement.py"),
        "def replacement():\n    pass\n",
    )
    .unwrap();
    let update = run(&db, &["--repo", "sample", "sync", root, "--store-source"]);
    assert_eq!(update["deleted"], 1);
    assert!(run(&db, &["query", "shared_helper"])["nodes"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(!run(&db, &["query", "replacement"])["nodes"]
        .as_array()
        .unwrap()
        .is_empty());
}
#[test]
fn read_only_stdio_never_creates_a_db_and_rejects_bad_requests() {
    let d = tempdir().unwrap();
    let db = d.path().join("missing.db");
    let msgs = rpc(
        &db,
        &["--tools", "all"],
        &[
            json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
            init(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}),
            call(
                4,
                "explore",
                json!({"query":"x","projectPath":"/not-bound"}),
            ),
            call(5, "node", json!({})),
            call(6, "impact", json!({"symbol":"x","depth":1000})),
            call(7, "status", json!({})),
            json!({"jsonrpc":"2.0","id":null,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","method":"notifications/unknown"}),
        ],
    );
    assert_eq!(msgs.len(), 8);
    assert_eq!(msgs[0]["error"]["code"], -32002);
    assert_eq!(msgs[2]["result"]["tools"].as_array().unwrap().len(), 9);
    assert_eq!(msgs[3]["result"]["isError"], true);
    assert_eq!(msgs[4]["error"]["code"], -32602);
    assert_eq!(msgs[5]["error"]["code"], -32602);
    assert_eq!(msgs[6]["result"]["isError"], true);
    assert_eq!(msgs[7]["error"]["code"], -32600);
    assert!(!db.exists());
}
#[test]
fn multi_repo_selector_and_explicit_deletion() {
    let d = tempdir().unwrap();
    let db = d.path().join("db");
    for (repo, name) in [("org/one", "alpha"), ("org/two", "beta")] {
        let root = d.path().join(name);
        fs::create_dir(&root).unwrap();
        fs::write(
            root.join("spannercg.json"),
            json!({"repoId":repo}).to_string(),
        )
        .unwrap();
        fs::write(root.join("entry.py"), format!("def {name}():\n    pass\n")).unwrap();
        run(&db, &["index", root.to_str().unwrap()]);
    }
    assert_eq!(run(&db, &["repos"])["repos"].as_array().unwrap().len(), 2);
    let replies = rpc(
        &db,
        &["--tools", "status,spannercg_search"],
        &[
            init(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            call(1, "status", json!({})),
            call(2, "search", json!({"repo":"org/two","query":"beta"})),
            call(3, "explore", json!({"query":"alpha"})),
        ],
    );
    assert_eq!(replies[1]["result"]["isError"], true);
    assert_eq!(value(&replies[2])["repo"], "org/two");
    assert_eq!(replies[3]["error"]["code"], -32602);
    let rejected = Command::new(env!("CARGO_BIN_EXE_spannercg"))
        .arg("--db")
        .arg(&db)
        .args(["drop-repo", "org/one"])
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    assert_eq!(
        run(&db, &["drop-repo", "org/one", "--yes"])["removed"],
        true
    );
    assert_eq!(run(&db, &["repos"])["repos"].as_array().unwrap().len(), 1);
}
#[test]
fn affected_is_a_static_hint_with_a_missing_file_signal() {
    let d = tempdir().unwrap();
    let db = d.path().join("db");
    let root = d.path().join("fixture");
    fs::create_dir_all(root.join("tests")).unwrap();
    fs::write(
        root.join("service.py"),
        "def process_order():\n    return 7\n",
    )
    .unwrap();
    fs::write(root.join("tests/test_service.py"),"from service import process_order\n\ndef test_process():\n    assert process_order() == 7\n").unwrap();
    run(&db, &["--repo", "sample", "index", root.to_str().unwrap()]);
    let result = run(&db, &["affected", "service.py", "not-in-tree.py"]);
    assert!(
        result["affectedTests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "tests/test_service.py"),
        "{result}"
    );
    assert!(result["missingFiles"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "not-in-tree.py"));
    assert!(result["scope"].is_string());
}
#[cfg(unix)]
#[test]
fn automatic_repo_id_rejects_symlinked_config() {
    let d = tempdir().unwrap();
    let db = d.path().join("db");
    let checkout = d.path().join("checkout");
    fs::create_dir(&checkout).unwrap();
    fs::write(
        d.path().join("outside"),
        r#"{"repoId":"not-authorized-to-read"}"#,
    )
    .unwrap();
    std::os::unix::fs::symlink(d.path().join("outside"), checkout.join("spannercg.json")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_spannercg"))
        .arg("--db")
        .arg(&db)
        .arg("index")
        .arg(checkout)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!db.exists());
}

#[test]
fn codeweave_literal_search_respects_publication_and_keeps_mcp_contract() {
    let d = tempdir().unwrap();
    let db = d.path().join("graph.db");
    let root = d.path().join("source");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("app.py"),
        "def calculate():\n    # needle::PAYMENT[V1] never in the symbol name\n    return 17\n",
    )
    .unwrap();
    let checkout = root.to_str().unwrap();
    run(&db, &["--repo", "sample", "index", checkout]);
    let name = "needle::payment[v1]";
    let get = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_codeweave"))
            .arg("--db")
            .arg(&db)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    assert_eq!(get(&["code-search", name])["indexedSourceFiles"], 0);
    run(
        &db,
        &["--repo", "sample", "sync", checkout, "--store-source"],
    );
    let result = get(&["code-search", name, "--path", "app.py", "--limit", "1"]);
    let hits = result["matches"].as_array().unwrap();
    assert_eq!(hits.len(), 1, "{result}");
    assert_eq!(hits[0]["file"], "app.py");
    assert_eq!(hits[0]["line"], 2);
    assert_eq!(hits[0]["kind"], "literal");
    let alias = run(&db, &["text-search", name]);
    assert_eq!(alias["matches"], result["matches"]);
    let rec = rpc(
        &db,
        &["--tools", "all"],
        &[
            init(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":9,"method":"tools/list"}),
            call(10, "text_search", json!({"query":name})),
        ],
    );
    assert_eq!(rec[1]["result"]["tools"].as_array().unwrap().len(), 9);
    assert_eq!(rec[2]["error"]["code"], -32602);
    run(&db, &["--repo", "sample", "sync", checkout]);
    assert_eq!(get(&["code-search", name])["matches"], json!([]));
}
