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

#[cfg(unix)]
mod worktree_controls {
    use super::*;
    use std::{
        io::{Read, Seek, SeekFrom},
        path::PathBuf,
        process::{Child, ChildStdin, Output},
        sync::mpsc::{self, Receiver},
        thread::{self, JoinHandle},
        time::{Duration, Instant},
    };

    const MAIN: &str = "export function branchMainOnly(){return 1}\n";
    const FEATURE: &str = "export function branchFeatureOnly(){return 2}\n";
    // No unattended Git activity belongs to this tiny synthetic corpus.
    const NO_AUTO_GIT: &[(&str, &str)] = &[
        ("maintenance.auto", "false"),
        ("maintenance.autoDetach", "false"),
        ("gc.auto", "0"),
        ("gc.autoDetach", "false"),
    ];

    // Capture ordinary command output in private files so waiting for a child
    // cannot deadlock on a full pipe. All commands are explicit local fixture
    // operations, with no inherited Git hooks, credentials, or configuration.
    fn bounded(mut command: Command) -> Output {
        let mut stdout = tempfile::tempfile().unwrap();
        let mut stderr = tempfile::tempfile().unwrap();
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout.try_clone().unwrap()))
            .stderr(Stdio::from(stderr.try_clone().unwrap()))
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                // A successfully polled live, owned direct child only.
                let _ = child.kill();
                let _ = child.wait();
                panic!("fixture command exceeded deadline: {command:?}");
            }
            thread::sleep(Duration::from_millis(10));
        };
        let collect = |file: &mut fs::File| {
            file.seek(SeekFrom::Start(0)).unwrap();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            bytes
        };
        Output {
            status,
            stdout: collect(&mut stdout),
            stderr: collect(&mut stderr),
        }
    }
    fn checked(command: Command) -> Vec<u8> {
        let output = bounded(command);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }
    struct Fixture {
        _dir: tempfile::TempDir,
        base: PathBuf,
        home: PathBuf,
        hooks: PathBuf,
        main: PathBuf,
        feature: PathBuf,
        db: PathBuf,
    }
    impl Fixture {
        fn command(&self, program: &str) -> Command {
            let mut c = Command::new(program);
            c.current_dir(&self.base)
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap_or_default())
                .env("HOME", &self.home)
                .env("XDG_CONFIG_HOME", self.home.join("config"))
                .env("XDG_CACHE_HOME", self.home.join("cache"))
                .env("LC_ALL", "C")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env("GIT_TERMINAL_PROMPT", "0")
                .env("GIT_ATTR_NOSYSTEM", "1")
                .env("DO_NOT_TRACK", "1")
                .env("SPANNERCG_NO_DAEMON", "1")
                .env("SPANNERCG_TELEMETRY", "0");
            c
        }
        fn git(&self, root: &Path) -> Command {
            let mut c = self.command("git");
            for (key, value) in NO_AUTO_GIT {
                c.arg("-c").arg(format!("{key}={value}"));
            }
            c.args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@localhost",
                "-c",
                "commit.gpgsign=false",
                "-c",
            ])
            .arg(format!("core.hooksPath={}", self.hooks.display()))
            .arg("-C")
            .arg(root);
            c
        }
        fn cli(&self, db: &Path) -> Command {
            let mut c = self.command(env!("CARGO_BIN_EXE_codeweave"));
            // Instrumented child processes must use the collector's existing
            // profile naming pattern. Do not invent one in ordinary tests or
            // pass it to unrelated Git commands.
            if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
                c.env("LLVM_PROFILE_FILE", profile);
            }
            c.arg("--db").arg(db);
            c
        }
        fn publish(&self, repo: &str, path: &Path) -> Value {
            let mut c = self.cli(&self.db);
            c.args(["--repo", repo, "index"])
                .arg(path)
                .arg("--store-source");
            serde_json::from_slice(&checked(c)).unwrap()
        }
        fn new() -> Self {
            let dir = tempdir().unwrap();
            let base = dir.path().canonicalize().unwrap();
            let f = Self {
                _dir: dir,
                main: base.join("main"),
                feature: base.join("feature"),
                home: base.join("home"),
                hooks: base.join("hooks"),
                db: base.join("graph.sqlite"),
                base,
            };
            for d in [&f.main, &f.home, &f.hooks] {
                fs::create_dir(d).unwrap();
            }
            let template = f.base.join("empty-template");
            fs::create_dir(&template).unwrap();
            let mut init = f.git(&f.main);
            init.args(["init", "-q", "--template"]).arg(&template);
            checked(init);
            // Codeweave invokes Git with a clean environment and its own
            // command-line settings, so keep the same fixture-local policy
            // in the repository shared by both linked working trees.
            for (key, value) in NO_AUTO_GIT {
                let mut config = f.git(&f.main);
                config.args(["config", "--local", key, value]);
                checked(config);
            }
            fs::write(f.main.join("entry.ts"), MAIN).unwrap();
            let mut add = f.git(&f.main);
            add.args(["add", "entry.ts"]);
            checked(add);
            let mut commit = f.git(&f.main);
            commit.args(["commit", "-qm", "fixture"]);
            checked(commit);
            // Publish before the linked checkout is introduced; both roots
            // are siblings rather than a nested directory inside the corpus.
            assert_eq!(f.publish("alpha", &f.main)["files"], 1);
            let mut link = f.git(&f.main);
            link.args(["worktree", "add", "-qb", "fixture-feature"])
                .arg(&f.feature);
            checked(link);
            fs::write(f.feature.join("entry.ts"), FEATURE).unwrap();
            let head = |root: &Path| {
                let mut c = f.git(root);
                c.args(["rev-parse", "HEAD"]);
                checked(c)
            };
            assert_eq!(head(&f.main), head(&f.feature));
            assert_eq!(f.publish("beta", &f.feature)["files"], 1);
            f
        }
    }

    struct Session {
        child: Child,
        input: Option<ChildStdin>,
        replies: Receiver<Result<Value, String>>,
        reader: Option<JoinHandle<()>>,
    }
    impl Session {
        fn start(f: &Fixture, index: &Path, working: &Path) -> Self {
            let mut c = f.cli(&f.db);
            c.args([
                "--repo",
                "alpha",
                "serve",
                "--mcp",
                "--tools",
                "all",
                "--project-root",
            ])
            .arg(index)
            .arg("--worktree-start")
            .arg(working)
            // Metadata attribution must not depend on executing Git.
            .env("PATH", "")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
            let mut child = c.spawn().unwrap();
            let input = child.stdin.take().unwrap();
            let stdout = child.stdout.take().unwrap();
            let (send, replies) = mpsc::channel();
            let reader = thread::spawn(move || {
                for line in BufReader::new(stdout).lines() {
                    let parsed = line
                        .map_err(|e| e.to_string())
                        .and_then(|line| serde_json::from_str(&line).map_err(|e| e.to_string()));
                    if send.send(parsed).is_err() {
                        break;
                    }
                }
            });
            let mut s = Self {
                child,
                input: Some(input),
                replies,
                reader: Some(reader),
            };
            assert!(s.request(init())["result"]["protocolVersion"].is_string());
            s.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
            s
        }
        fn send(&mut self, req: Value) {
            let tx = self.input.as_mut().unwrap();
            writeln!(tx, "{req}").unwrap();
            tx.flush().unwrap();
        }
        fn request(&mut self, req: Value) -> Value {
            let id = req["id"].clone();
            self.send(req);
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                let reply = self
                    .replies
                    .recv_timeout(left)
                    .expect("fixture MCP response deadline or EOF")
                    .expect("valid SDK JSON frame");
                if reply["id"] == id {
                    return reply;
                }
                assert!(reply.get("id").is_none(), "unexpected response {reply}");
            }
        }
        fn finish(mut self) {
            self.input.take();
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(status) = self.child.try_wait().unwrap() {
                    assert!(status.success(), "{status}");
                    break;
                }
                assert!(Instant::now() < deadline, "fixture MCP did not drain");
                thread::sleep(Duration::from_millis(10));
            }
            if let Some(reader) = self.reader.take() {
                reader.join().unwrap();
            }
        }
    }
    impl Drop for Session {
        fn drop(&mut self) {
            self.input.take();
            // Always drain on assertion/timeout. Never signal an already
            // reaped PID, and don't wait indefinitely on a failed ownership check.
            let drained = match self.child.try_wait() {
                Ok(Some(_)) => true,
                Ok(None) => {
                    let _ = self.child.kill();
                    self.child.wait().is_ok()
                }
                Err(_) => false,
            };
            if drained {
                if let Some(reader) = self.reader.take() {
                    let _ = reader.join();
                }
            }
        }
    }
    fn names(v: &Value) -> Vec<&str> {
        v["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|n| n["name"].as_str())
            .collect()
    }
    fn refused(reply: &Value, secret: &str) {
        assert_eq!(reply["result"]["isError"], true, "{reply}");
        assert!(!reply.to_string().contains(secret), "{reply}");
    }

    #[test]
    fn actual_worktree_wrapper_scopes_notices_and_refuses_live_binding_replacement() {
        let f = Fixture::new();
        // Keep the exact optional inherited profiling pattern only on real
        // Codeweave child processes, including live MCP.
        let configured_profile = |command: Command| {
            command
                .get_envs()
                .find(|(key, _)| *key == "LLVM_PROFILE_FILE")
                .and_then(|(_, value)| value)
                .map(ToOwned::to_owned)
        };
        assert_eq!(
            configured_profile(f.cli(&f.db)),
            std::env::var_os("LLVM_PROFILE_FILE")
        );
        assert_eq!(configured_profile(f.git(&f.main)), None);
        // Pure metadata wrapper: even the nonexistent database parent must not
        // be created by worktree-check.
        let missing = f.base.join("never-created/graph.sqlite");
        let mut check = f.cli(&missing);
        check
            .arg("worktree-check")
            .arg("--start")
            .arg(&f.feature)
            .arg("--index-root")
            .arg(&f.main);
        let topology: Value = serde_json::from_slice(&checked(check)).unwrap();
        assert_eq!(
            topology["mismatch"],
            json!({"indexRoot":f.main,"worktreeRoot":f.feature})
        );
        assert_eq!(
            topology["working"]["commonDir"],
            topology["indexed"]["commonDir"]
        );
        assert!(topology["warning"]
            .as_str()
            .unwrap()
            .contains("different git working tree"));
        assert!(!missing.parent().unwrap().exists());
        let mut same = f.cli(&missing);
        same.arg("worktree-check")
            .arg("--start")
            .arg(&f.main)
            .arg("--index-root")
            .arg(&f.main);
        let topology: Value = serde_json::from_slice(&checked(same)).unwrap();
        assert!(topology["mismatch"].is_null() && topology["warning"].is_null());
        assert!(!missing.parent().unwrap().exists());

        let mut s = Session::start(&f, &f.main, &f.feature);
        let main = value(&s.request(call(21, "search", json!({"query":"branchMainOnly"}))));
        assert!(names(&main).contains(&"branchMainOnly"));
        let compact = main["worktreeNotice"].as_str().unwrap();
        assert!(
            compact.contains("different git worktree")
                && !compact.contains("different git working tree")
        );
        for root in [&f.main, &f.feature] {
            assert!(compact.contains(root.to_str().unwrap()));
        }
        let status = value(&s.request(call(22, "status", json!({}))));
        assert!(status["worktreeNotice"]
            .as_str()
            .unwrap()
            .contains("different git working tree"));
        let missing = value(&s.request(call(23, "search", json!({"query":"branchFeatureOnly"}))));
        assert!(!names(&missing).contains(&"branchFeatureOnly"));
        let peer = value(&s.request(call(
            24,
            "search",
            json!({"repo":"beta","query":"branchFeatureOnly"}),
        )));
        assert!(
            names(&peer).contains(&"branchFeatureOnly") && peer.get("worktreeNotice").is_none()
        );
        let list = value(&s.request(call(25, "list_repos", json!({}))));
        assert!(list.get("worktreeNotice").is_none());

        // Re-publication does not silently rebind an already negotiated session.
        f.publish("alpha", &f.feature);
        refused(
            &s.request(call(26, "search", json!({"query":"branchFeatureOnly"}))),
            "branchFeatureOnly",
        );
        let peer = value(&s.request(call(
            27,
            "search",
            json!({"repo":"beta","query":"branchFeatureOnly"}),
        )));
        assert!(
            names(&peer).contains(&"branchFeatureOnly") && peer.get("worktreeNotice").is_none()
        );
        s.finish();

        let mut reopened = Session::start(&f, &f.feature, &f.feature);
        let current =
            value(&reopened.request(call(31, "search", json!({"query":"branchFeatureOnly"}))));
        assert!(
            names(&current).contains(&"branchFeatureOnly")
                && current.get("worktreeNotice").is_none()
        );
        assert_ne!(current["revision"], main["revision"]);
        // Keep the original held directory and its inode alive; byte-identical
        // source and Git marker at the same path do not grant its old identity.
        let moved = f.base.join("held-feature");
        let marker = fs::read(f.feature.join(".git")).unwrap();
        fs::rename(&f.feature, &moved).unwrap();
        fs::create_dir(&f.feature).unwrap();
        fs::write(f.feature.join("entry.ts"), FEATURE).unwrap();
        fs::write(f.feature.join(".git"), marker).unwrap();
        let rejected = reopened.request(call(32, "search", json!({"query":"branchFeatureOnly"})));
        refused(&rejected, "branchFeatureOnly");
        assert!(rejected
            .to_string()
            .contains("configured checkout replaced"));
        reopened.finish();
        fs::remove_dir_all(&f.feature).unwrap();
        fs::rename(moved, &f.feature).unwrap();
    }
}

#[test]
fn stdio_success_field_profile_omits_only_optional_false_flag() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("graph.sqlite");
    let root = dir.path().join("fixture");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("auth.ts"),
        "export function validateToken(): string { return 'ARCHIVED_ONLY'; }\n",
    )
    .unwrap();
    run(
        &db,
        &[
            "--repo",
            "r",
            "index",
            root.to_str().unwrap(),
            "--store-source",
        ],
    );
    fs::remove_dir_all(&root).unwrap();
    let requests = [
        init(),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":12,"method":"tools/list"}),
        call(
            13,
            "node",
            json!({"symbol":"validateToken","includeCode":true}),
        ),
        call(
            14,
            "node",
            json!({"symbol":"validateToken","repo":"missing"}),
        ),
        call(15, "node", json!({"symbol":42})),
        call(16, "search", json!({"query":"validateToken"})),
    ];
    for validation in [false, true] {
        let mut flags = vec!["--tools", "node", "--repo", "r"];
        if validation {
            flags.push("--tool-validation-result");
        }
        let before = rpc(&db, &flags, &requests);
        flags.push("--omit-success-is-error");
        let after = rpc(&db, &flags, &requests);
        assert_eq!(before.len(), 6);
        assert_eq!(after.len(), before.len());
        assert_eq!(before[2]["result"]["isError"], false);
        assert!(before[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ARCHIVED_ONLY"));
        let mut expected = before[2].clone();
        expected["result"]
            .as_object_mut()
            .unwrap()
            .remove("isError");
        assert!(after[2]["result"].get("isError").is_none());
        assert_eq!(after[2], expected);
        assert_eq!(before[3]["result"]["isError"], true);
        if validation {
            assert_eq!(before[4]["result"]["isError"], true);
        } else {
            assert_eq!(before[4]["error"]["code"], -32602);
        }
        assert_eq!(before[5]["error"]["code"], -32602);
        assert_eq!(after[1], before[1]);
        assert_eq!(after[3..], before[3..]);
    }
    #[cfg(unix)]
    {
        let alias = format!("{}=r", root.display());
        let requests = [
            init(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            call(
                17,
                "node",
                json!({"symbol":"validateToken","projectPath":root,"includeCode":true}),
            ),
            call(
                18,
                "node",
                json!({"symbol":"validateToken","projectPath":root.join("foreign")}),
            ),
        ];
        let flags = ["--tools", "node", "--project-alias", alias.as_str()];
        let before = rpc(&db, &flags, &requests);
        let after = rpc(
            &db,
            &[flags.as_slice(), &["--omit-success-is-error"]].concat(),
            &requests,
        );
        assert_eq!(before[1]["result"]["isError"], false);
        assert!(before[1]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("ARCHIVED_ONLY"));
        let mut expected = before[1].clone();
        expected["result"]
            .as_object_mut()
            .unwrap()
            .remove("isError");
        assert!(after[1]["result"].get("isError").is_none());
        assert_eq!(after[1], expected);
        assert_eq!(before[2]["result"]["isError"], true);
        assert_eq!(after[2], before[2]);
    }
    for command in ["http", "daemon", "connect"] {
        let out = Command::new(env!("CARGO_BIN_EXE_codeweave"))
            .args([command, "--omit-success-is-error"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr)
            .contains("unexpected argument '--omit-success-is-error'"));
    }
}
