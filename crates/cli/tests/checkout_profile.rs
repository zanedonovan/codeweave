//! Advancing the local CLI surface must not enable an ambient filesystem reader.
#![cfg(unix)]
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::symlink,
    path::PathBuf,
    process::{Command, Output, Stdio},
};
use tempfile::{tempdir, TempDir};
struct F {
    _t: TempDir,
    root: PathBuf,
    db: PathBuf,
}
const SRC: &str = "export function unique(){ return 'source-only-marker'; }\n";
impl F {
    fn new(store: bool) -> Self {
        let t = tempdir().unwrap();
        let root = t.path().join("repo");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/util.ts"), SRC).unwrap();
        fs::write(
            root.join("src/util.test.ts"),
            "import { unique } from './util';\ntest('it',()=>unique());\n",
        )
        .unwrap();
        // Keep root canonical even where the platform's /var or /tmp is an alias.
        let root = root.canonicalize().unwrap();
        let db = t.path().join("graph.sqlite");
        let f = Self { _t: t, root, db };
        let mut a = vec!["index", f.path()];
        if store {
            a.push("--store-source");
        }
        f.ok(&a);
        f
    }
    fn path(&self) -> &str {
        self.root.to_str().unwrap()
    }
    fn cmd(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeweave"));
        cmd.arg("--db")
            .arg(&self.db)
            .args(["--repo", "sample"])
            .env_remove("SPANNERCG_REPO");
        cmd
    }
    fn call(&self, args: &[&str]) -> Output {
        self.cmd().args(args).output().unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.call(args);
        assert!(
            o.status.success(),
            "{:?}: {}",
            args,
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8(o.stdout).unwrap()
    }
    fn err(&self, args: &[&str]) {
        let o = self.call(args);
        assert!(!o.status.success(), "{args:?}");
        assert!(
            o.stdout.is_empty(),
            "failure must not partially disclose source"
        );
        assert!(!String::from_utf8_lossy(&o.stderr).contains("source-only-marker"));
    }
}
#[test]
fn retained_snapshot_is_labeled_and_source_less_native_result_cannot_read_the_checkout() {
    let f = F::new(false);
    let path = f.path();
    let result = f.ok(&["node", "unique", "-f", "src/util.ts", "-p", path]);
    assert!(
        result.contains("Location: src/util.ts:1")
            && result.contains("Source: verified checkout")
            && result.contains("1\texport function unique()")
    );
    let native: Value =
        serde_json::from_str(&f.ok(&["node", "unique", "--include-code", "--json"])).unwrap();
    assert_eq!(native["nodes"][0]["code"]["available"], false);
    assert!(!f.ok(&["status"]).contains("_localCliRoot"));
    let st = f.ok(&["sync", path, "--store-source"]);
    assert!(!st.contains("_localCliRoot"));
    fs::remove_file(f.root.join("src/util.ts")).unwrap();
    let retained = f.ok(&["node", "src/util.ts", "-p", path]);
    assert!(
        retained.contains("Source: indexed snapshot") && retained.contains("source-only-marker")
    );
}
#[test]
fn checkout_requires_bound_root_revision_and_confines_an_absolute_affected_identifier() {
    let f = F::new(false);
    let sibling = f.root.with_file_name("repo-other");
    fs::create_dir_all(sibling.join("src")).unwrap();
    fs::write(sibling.join("src/util.ts"), SRC).unwrap();
    f.err(&["node", "-p", sibling.to_str().unwrap(), "src/util.ts"]);
    let absolute = f.root.join("src/util.ts");
    for id in [
        "src/util.ts",
        "./src/util.ts",
        "src\\util.ts",
        absolute.to_str().unwrap(),
    ] {
        assert_eq!(
            f.ok(&["affected", "-p", f.path(), "--quiet", id]).trim(),
            "src/util.test.ts"
        );
    }
    fs::remove_file(&absolute).unwrap(); // affected normalizes identifiers, does not read the file.
    assert_eq!(
        f.ok(&[
            "affected",
            "-p",
            f.path(),
            "--quiet",
            absolute.to_str().unwrap()
        ])
        .trim(),
        "src/util.test.ts"
    );
    let other = sibling.join("src/util.ts");
    for id in [
        other.to_str().unwrap(),
        "src/../src/util.ts",
        "../repo/src/util.ts",
        "C:\\src\\util.ts",
        "//host/share/util.ts",
        "./",
    ] {
        f.err(&["affected", "-p", f.path(), id]);
        f.err(&["node", "-p", f.path(), "-f", id]);
    }
    let alias = f.root.with_file_name("root-link");
    symlink(&f.root, &alias).unwrap();
    f.err(&["query", "unique", "-p", alias.to_str().unwrap()]);
    f.ok(&["index", sibling.to_str().unwrap()]);
    f.err(&["query", "unique", "-p", f.path()]);
}
#[test]
fn local_source_fails_closed_for_stale_unindexed_and_linked_files_even_if_bytes_match() {
    let f = F::new(false);
    let path = f.path();
    let source = f.root.join("src/util.ts");
    let args = ["node", "src/util.ts", "-p", path];
    fs::write(&source, SRC.replace("source-only", "secret-leak")).unwrap();
    f.err(&args);
    let map = f.ok(&["node", "src/util.ts", "-p", path, "--symbols-only"]);
    assert!(map.contains("unique") && !map.contains("secret-leak"));
    let extra = f.root.join("ignored.ts");
    fs::write(extra, SRC).unwrap();
    f.err(&["node", "-p", path, "-f", "ignored.ts"]);
    fs::remove_file(&source).unwrap();
    let outside = f.root.with_file_name("outside.ts");
    fs::write(&outside, SRC).unwrap();
    symlink(&outside, &source).unwrap();
    f.err(&args);
    fs::remove_file(&source).unwrap();
    fs::write(&source, SRC).unwrap();
    let moved = f.root.with_file_name("foreign");
    fs::rename(f.root.join("src"), &moved).unwrap();
    symlink(moved, f.root.join("src")).unwrap();
    f.err(&args);
}
#[test]
fn scored_json_is_local_only_real_ordered_evidence_and_native_query_remains_an_envelope() {
    let f = F::new(false);
    let p = f.path();
    let call = |q: &str| -> Value {
        serde_json::from_str(&f.ok(&["query", q, "--json", "-p", p])).unwrap()
    };
    let exact = call("unique");
    assert_eq!(exact[0]["node"]["name"], "unique");
    assert_eq!(exact[0]["score"], 1.0);
    let ft = call("uni");
    let n = ft
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["node"]["name"] == "unique")
        .unwrap();
    assert!(n["score"].as_f64().unwrap() > 0.0 && n["score"] != 1.0);
    let fallback = call("niqu");
    assert_eq!(fallback[0]["score"], 0.8);
    assert_eq!(call("zzzznomatch"), json!([]));
    let native: Value = serde_json::from_str(&f.ok(&["query", "unique", "--json"])).unwrap();
    assert!(native["revision"].is_string() && native["nodes"].is_array());
    assert!(!f.ok(&["query", "unique", "-p", p]).contains('%'));
}
#[test]
fn actual_stdio_remains_snapshot_only_even_with_explicit_project_path() {
    let f = F::new(false);
    let mut child = f
        .cmd()
        .args([
            "serve",
            "--mcp",
            "--tools",
            "all",
            "--project-root",
            f.path(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Complete request/response handshake; do not close stdin before the node call.
    let mut tx = child.stdin.take().unwrap();
    let mut rx = std::io::BufReader::new(child.stdout.take().unwrap());
    fn send(tx: &mut impl Write, v: Value) {
        writeln!(tx, "{v}").unwrap();
        tx.flush().unwrap()
    }
    fn get(rx: &mut impl std::io::BufRead) -> Value {
        let mut line = String::new();
        rx.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }
    send(
        &mut tx,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"checkout-test","version":"1"}}}),
    );
    assert!(get(&mut rx)["result"].is_object());
    send(
        &mut tx,
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    );
    send(
        &mut tx,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"spannercg_node","arguments":{"repo":"sample","file":"src/util.ts","projectPath":f.path()}}}),
    );
    let v = get(&mut rx);
    let payload: Value =
        serde_json::from_str(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(payload["code"]["available"], false);
    assert!(!v.to_string().contains("source-only-marker"));
    drop(tx);
    let mut drain = String::new();
    rx.read_to_string(&mut drain).unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn special_files_never_block_and_excess_input_does_not_read_through() {
    let f = F::new(false);
    let path = f.root.join("src/util.ts");
    fs::remove_file(&path).unwrap();
    assert!(Command::new("mkfifo")
        .arg(&path)
        .status()
        .unwrap()
        .success());
    let mut child = f
        .cmd()
        .args(["node", "src/util.ts", "-p", f.path()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("an indexed FIFO blocked a local reader");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success() && out.stdout.is_empty());
    fs::remove_file(&path).unwrap();
    fs::File::create(path)
        .unwrap()
        .set_len(4 * 1024 * 1024 + 1)
        .unwrap();
    f.err(&["node", "src/util.ts", "-p", f.path()]);
}

#[test]
fn replacing_checkout_at_same_absolute_name_requires_rebinding_even_when_source_is_identical() {
    let f = F::new(false);
    // Keep the old directory alive so the filesystem cannot immediately recycle its inode.
    fs::rename(&f.root, f.root.with_file_name("original-root")).unwrap();
    fs::create_dir_all(f.root.join("src")).unwrap();
    fs::write(f.root.join("src/util.ts"), SRC).unwrap();
    f.err(&["node", "-p", f.path(), "src/util.ts"]);
    f.ok(&["sync", f.path()]);
    assert!(f
        .ok(&["node", "-p", f.path(), "src/util.ts"])
        .contains("source-only-marker"));
}
