use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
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
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut replies = Vec::new();
    for req in input {
        writeln!(stdin, "{req}").unwrap();
        stdin.flush().unwrap();
        if req.get("id").is_some_and(|id| !id.is_null()) {
            let mut line = String::new();
            assert!(
                stdout.read_line(&mut line).unwrap() > 0,
                "EOF awaiting {req}"
            );
            let reply: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(reply["id"], req["id"]);
            replies.push(reply);
        }
    }
    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success(), "{status}");
    replies
}
#[test]
fn sdk_recovers_from_unparseable_and_overlong_stdio_frames() {
    let dir = tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_codeweave"))
        .arg("--db")
        .arg(dir.path().join("unused.db"))
        .arg("serve")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let read = |r: &mut BufReader<std::process::ChildStdout>| {
        let mut line = String::new();
        assert!(r.read_line(&mut line).unwrap() > 0);
        serde_json::from_str::<Value>(&line).unwrap()
    };
    writeln!(input, "{}", init()).unwrap();
    assert_eq!(read(&mut output)["id"], 11);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","method":"notifications/initialized"})
    )
    .unwrap();
    input.write_all(b"\xff\xfb\n{bad-json\n").unwrap();
    // ID and method precede the large property so the SDK can correlate this rejection.
    write!(input,"{{\"jsonrpc\":\"2.0\",\"id\":17,\"method\":\"tools/list\",\"params\":{{\"padding\":\"{}\"}}}}\n","x".repeat(65536)).unwrap();
    let over = read(&mut output);
    assert_eq!(over["id"], 17);
    assert_eq!(over["error"]["code"], -32600);
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":18,"method":"tools/list"})
    )
    .unwrap();
    let healthy = read(&mut output);
    assert_eq!(healthy["result"]["tools"].as_array().unwrap().len(), 1);
    drop(input);
    assert!(child.wait().unwrap().success());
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
            json!({"jsonrpc":"2.0","method":"notifications/unknown"}),
        ],
    );
    assert_eq!(msgs.len(), 7);
    assert_eq!(msgs[0]["error"]["code"], -32602);
    assert_eq!(msgs[2]["result"]["tools"].as_array().unwrap().len(), 9);
    assert_eq!(msgs[3]["result"]["isError"], true);
    assert_eq!(msgs[4]["error"]["code"], -32602);
    assert_eq!(msgs[5]["error"]["code"], -32602);
    assert_eq!(msgs[6]["result"]["isError"], true);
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

#[test]
fn explicit_upstream_discovery_hides_small_repo_tools_without_widening_access() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("graph");
    let src = dir.path().join("r");
    fs::create_dir(&src).unwrap();
    fs::write(src.join("one.py"), "def find_me(): pass").unwrap();
    run(&db, &["--repo", "sample", "index", src.to_str().unwrap()]);
    let inputs = [
        init(),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":9,"method":"tools/list"}),
        call(10, "status", json!({})),
    ];
    let actual = rpc(&db, &["--tools", "all", "--upstream-surface"], &inputs);
    let list = actual[1]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        list,
        [
            "spannercg_explore",
            "spannercg_node",
            "spannercg_search",
            "spannercg_list_repos"
        ]
    );
    assert_eq!(actual[2]["result"]["isError"], false);
    let denied = rpc(&db, &["--tools", "explore", "--upstream-surface"], &inputs);
    assert_eq!(denied[1]["result"]["tools"].as_array().unwrap().len(), 1);
    assert_eq!(denied[2]["error"]["code"], -32602);
}

#[test]
fn configured_project_path_selects_only_its_named_repo_and_never_opens_client_path() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("graph");
    let root = dir.path().join("root");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.py"), "def refmarker(): pass\n").unwrap();
    let root = root.canonicalize().unwrap();
    run(&db, &["--repo", "sample", "index", root.to_str().unwrap()]);
    let mut inputs = vec![
        init(),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    ];
    for (i, p, repo) in [
        (1, root.clone(), "sample"),
        (2, root.join("virtual-subfolder"), "sample"),
        (3, root.join("../elsewhere"), "sample"),
        (4, dir.path().join("elsewhere"), "sample"),
        (5, std::path::PathBuf::from("relative"), "sample"),
        (6, root.clone(), "wrong"),
    ] {
        inputs.push(call(
            i,
            "search",
            json!({"query":"refmarker","repo":repo,"projectPath":p}),
        ))
    }
    inputs
        .push(json!({"jsonrpc":"2.0","id":9,"method":"tools/list","params":{"cursor":"unknown"}}));
    inputs.push(call(
        10,
        "search",
        json!({"projectPath":root,"query":"refmarker"}),
    ));
    let out = rpc(
        &db,
        &[
            "--tools",
            "search",
            "--repo",
            "sample",
            "--project-root",
            root.to_str().unwrap(),
        ],
        &inputs,
    );
    for resp in &out[1..3] {
        assert!(value(resp).to_string().contains("refmarker"));
    }
    for resp in &out[3..7] {
        assert_eq!(resp["result"]["isError"], true, "{resp}");
        assert!(!resp.to_string().contains("refmarker"));
    }
    assert_eq!(out[7]["error"]["code"], -32602);
    assert!(value(&out[8]).to_string().contains("refmarker"));
    assert!(!root.join("virtual-subfolder").exists());
}

#[test]
fn eof_before_negotiation_is_a_failed_start_not_an_empty_success() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("no-db");
    let r = Command::new(env!("CARGO_BIN_EXE_codeweave"))
        .arg("--db")
        .arg(&db)
        .arg("serve")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(r.stdout.is_empty());
    assert!(String::from_utf8_lossy(&r.stderr).contains("MCP startup failed"));
    assert!(!db.exists());
}
