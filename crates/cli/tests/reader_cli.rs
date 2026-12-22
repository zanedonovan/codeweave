//! Exercise the real read-only CLI contract separately from the MCP dispatcher.
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};
use tempfile::tempdir;
fn cmd(db: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_codeweave"));
    c.arg("--db")
        .arg(db)
        .env_remove("SPANNERCG_REPO")
        .env_remove("SPANNERCG_TOKEN_FILE");
    c
}
fn checked(o: Output) -> Vec<u8> {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    o.stdout
}
fn read(db: &Path, args: &[&str]) -> Value {
    serde_json::from_slice(&checked(cmd(db).args(args).output().unwrap())).unwrap()
}
fn stdin(db: &Path, args: &[&str], bytes: &[u8]) -> Output {
    let mut c = cmd(db)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(bytes).unwrap();
    c.wait_with_output().unwrap()
}
#[test]
fn cli_queries_name_the_snapshot_and_output_formats_obey_flags() {
    let d = tempdir().unwrap();
    let db = d.path().join("db");
    let root = d.path().join("src");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("app.py"),
        "def shared():\n    return 'CLI marker'\n\ndef outer():\n    return shared()\n",
    )
    .unwrap();
    fs::write(
        root.join("test_app.py"),
        "from app import shared\n\ndef test_shared():\n    assert shared()\n",
    )
    .unwrap();
    read(&db, &["setup"]);
    read(
        &db,
        &[
            "--repo",
            "sample",
            "index",
            root.to_str().unwrap(),
            "--store-source",
        ],
    );
    let status = read(&db, &["status"]);
    let rev = status["revision"].as_str().unwrap();
    assert!(!rev.is_empty());
    assert_eq!(read(&db, &["repos"])["repos"][0]["repo"], "sample");
    let results = read(
        &db,
        &["query", "shared", "--kind", "function", "--limit", "1"],
    );
    assert_eq!(results["nodes"].as_array().unwrap().len(), 1);
    let node = read(
        &db,
        &["node", "shared", "--file", "app.py", "--include-code"],
    );
    assert!(node.to_string().contains("CLI marker"));
    for args in [
        vec!["callers", "shared", "--file", "app.py", "--limit", "1"],
        vec!["callees", "outer", "--file", "app.py", "--limit", "1"],
        vec!["impact", "shared", "--file", "app.py", "--depth", "2"],
        vec!["explore", "shared", "--max-files", "1"],
        vec![
            "node",
            "--file",
            "app.py",
            "--line",
            "2",
            "--offset",
            "1",
            "--limit",
            "3",
            "--symbols-only",
        ],
    ] {
        let v = read(&db, &args);
        assert_eq!(v["revision"], rev, "{args:?}");
        assert_eq!(v["repo"], "sample");
        assert!(v.to_string().contains("app.py"));
    }
    let v = read(
        &db,
        &[
            "files",
            "--pattern",
            "*.py",
            "--format",
            "flat",
            "--no-metadata",
            "--max-depth",
            "2",
        ],
    );
    assert_eq!(v["format"], "flat");
    assert!(v["files"].as_array().unwrap().iter().all(Value::is_string));
    let s = read(
        &db,
        &[
            "code-search",
            "CLI marker",
            "--path",
            "app.py",
            "--limit",
            "1",
        ],
    );
    assert_eq!(s["matches"][0]["file"], "app.py");
    assert_eq!(s["matches"][0]["line"], 2);
    let o = stdin(
        &db,
        &["affected", "--stdin", "--quiet", "--filter", "test*.py"],
        b"test_app.py\n\napp.py\n",
    );
    assert_eq!(String::from_utf8(checked(o)).unwrap(), "test_app.py\n");
    let v = read(&db, &["affected", "test_app.py", "--depth", "3"]);
    assert_eq!(v["changedFiles"], json!(["test_app.py"]));
    for args in [
        vec!["affected", "app.py", "--depth", "0"],
        vec!["affected", "app.py", "--depth", "11"],
        vec!["drop-repo", "sample"],
        vec!["serve", "--project-root", root.to_str().unwrap()],
        vec!["status", "--dashboard"],
    ] {
        assert!(!cmd(&db).args(args).output().unwrap().status.success());
    }
    assert!(!stdin(&db, &["affected", "--stdin"], &vec![b'a'; 262145])
        .status
        .success());
    assert!(
        !stdin(&db, &["affected", "--stdin"], "a\n".repeat(1025).as_bytes())
            .status
            .success()
    );
    assert_eq!(read(&db, &["status"])["revision"], rev);
}

#[test]
fn examples_print_client_specific_syntax_without_installing_or_creating_a_graph() {
    let d = tempdir().unwrap();
    let home = d.path().join("home");
    fs::create_dir(&home).unwrap();
    let db = d.path().join("path with space");
    for client in ["claude", "antigravity", "codex"] {
        let output = checked(
            cmd(&db)
                .env("HOME", &home)
                .args([
                    "--repo",
                    "team/app",
                    "client-config",
                    "--client",
                    client,
                    "--all-tools",
                ])
                .output()
                .unwrap(),
        );
        let expected =
            json!(["--db", db, "--repo", "team/app", "serve", "--mcp", "--tools", "all"]);
        if client == "codex" {
            let text = String::from_utf8(output).unwrap();
            let t = text.parse::<toml_edit::DocumentMut>().unwrap();
            assert_eq!(
                t["mcp_servers"]["spannercg"]["args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect::<Vec<_>>(),
                expected
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect::<Vec<_>>()
            );
        } else {
            let v: Value = serde_json::from_slice(&output).unwrap();
            assert_eq!(v["mcpServers"]["spannercg"]["args"], expected);
            assert!(
                Path::new(v["mcpServers"]["spannercg"]["command"].as_str().unwrap()).is_absolute()
            );
        }
    }
    let v = read(&db, &["client-config", "--client", "claude"]);
    assert_eq!(
        v["mcpServers"]["spannercg"]["args"],
        json!(["--db", db, "serve", "--mcp"])
    );
    assert!(!db.exists());
    assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
}
