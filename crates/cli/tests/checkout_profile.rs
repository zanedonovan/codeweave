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
fn affected_local_filter_matches_original_without_changing_native_archive_matching() {
    let f = F::new(false);
    let paths = [
        "e2e/root.spec.ts",
        "packages/web/e2e/a+b.spec.ts",
        "packages/web/e2e/cart.spec.ts",
        "packages/web/e2e/cart.spec.ts.extra.ts",
        "packages/web/e2e/cart.ts",
        "packages/web/e2e/nested/deep.spec.ts",
        "packages/web/e2e/x.spec.ts",
        "packages/web/e2e/xA.spec.ts",
        "packages/web/not_e2e/faux.spec.ts",
        "packages/web/unit/cart.spec.ts",
    ];
    for (i, path) in paths.iter().enumerate() {
        let file = f.root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let prefix = "../".repeat(path.matches('/').count());
        fs::write(
            file,
            format!(
                "import {{ unique }} from '{prefix}src/util';\nexport function caller{i}() {{ return unique(); }}\n"
            ),
        )
        .unwrap();
    }
    let orphan = "packages/web/e2e/orphan.spec.ts";
    fs::write(
        f.root.join(orphan),
        "export function orphan() { return 0; }\n",
    )
    .unwrap();
    f.ok(&["sync", f.path()]);
    let query = |local: bool, pattern: Option<&str>| -> Value {
        let mut args = vec!["affected", "src/util.ts", "--json"];
        if local {
            args.extend(["-p", f.path()]);
        }
        if let Some(pattern) = pattern {
            args.extend(["--filter", pattern]);
        }
        let v: Value = serde_json::from_str(&f.ok(&args)).unwrap();
        assert_eq!(v["totalDependentsTraversed"], paths.len() + 1);
        assert_eq!(v["missingFiles"], json!([]));
        assert_eq!(v["truncated"], false);
        assert_eq!(v["repo"], "sample");
        assert_eq!(v["revisions"]["sample"], v["revision"]);
        assert!(!v["affectedTests"].as_array().unwrap().contains(&json!(orphan)));
        v
    };
    let default = query(true, None);
    assert_eq!(default, query(false, None));
    assert_eq!(default, query(true, Some("")));
    assert_eq!(query(false, Some(""))["affectedTests"], json!([]));

    // Expected paths observed on the pinned original and main201's native CLI.
    let cases = [
        (
            "e2e/*.spec.ts",
            json!([
                "e2e/root.spec.ts",
                "packages/web/e2e/a+b.spec.ts",
                "packages/web/e2e/cart.spec.ts",
                "packages/web/e2e/cart.spec.ts.extra.ts",
                "packages/web/e2e/x.spec.ts",
                "packages/web/e2e/xA.spec.ts",
                "packages/web/not_e2e/faux.spec.ts"
            ]),
            json!(["e2e/root.spec.ts"]),
        ),
        (
            "cart.spec.ts",
            json!([
                "packages/web/e2e/cart.spec.ts",
                "packages/web/e2e/cart.spec.ts.extra.ts",
                "packages/web/unit/cart.spec.ts"
            ]),
            json!([]),
        ),
        (
            "**/e2e/*.spec.ts",
            json!([
                "packages/web/e2e/a+b.spec.ts",
                "packages/web/e2e/cart.spec.ts",
                "packages/web/e2e/cart.spec.ts.extra.ts",
                "packages/web/e2e/x.spec.ts",
                "packages/web/e2e/xA.spec.ts"
            ]),
            json!([
                "e2e/root.spec.ts",
                "packages/web/e2e/a+b.spec.ts",
                "packages/web/e2e/cart.spec.ts",
                "packages/web/e2e/nested/deep.spec.ts",
                "packages/web/e2e/x.spec.ts",
                "packages/web/e2e/xA.spec.ts"
            ]),
        ),
        ("e2e/root.spec.ts", json!(["e2e/root.spec.ts"]), json!(["e2e/root.spec.ts"])),
        (
            "e2e/x?.spec.ts",
            json!(["packages/web/e2e/x.spec.ts"]),
            json!([]),
        ),
        (
            "e2e/a+b.spec.ts",
            json!(["packages/web/e2e/a+b.spec.ts"]),
            json!([]),
        ),
        ("missingDir/*.spec.ts", json!([]), json!([])),
    ];
    let store = cg_core::Store::open_read_only(&f.db).unwrap();
    for (pattern, compat, archive) in cases {
        let local = query(true, Some(pattern));
        assert_eq!(local["affectedTests"], compat, "local {pattern}");
        let native = query(false, Some(pattern));
        assert_eq!(native["affectedTests"], archive, "native {pattern}");
        assert_eq!(local["revision"], native["revision"]);
        assert_eq!(
            store
                .query(
                    Some("sample"),
                    "affected",
                    &json!({"files":["src/util.ts"], "filter":pattern})
                )
                .unwrap(),
            native,
            "native library query {pattern}"
        );
    }

    // An indexed matching file is excluded when unreachable, included if it is
    // itself the explicit changed identifier (the existing BFS seed behavior).
    assert_eq!(
        f.ok(&["affected", orphan, "-p", f.path(), "--filter", "e2e/*.spec.ts", "--quiet"]),
        format!("{orphan}\n")
    );
    let mut child = f.cmd()
        .args(["affected", "-p", f.path(), "--stdin", "--filter", "cart.spec.ts", "--quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"./src/util.ts\n").unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        concat!(
            "packages/web/e2e/cart.spec.ts\n",
            "packages/web/e2e/cart.spec.ts.extra.ts\n",
            "packages/web/unit/cart.spec.ts\n"
        )
    );
    let before = query(true, Some("e2e/*.spec.ts"));
    fs::remove_file(f.root.join("src/util.ts")).unwrap();
    fs::remove_file(f.root.join("e2e/root.spec.ts")).unwrap();
    assert_eq!(query(true, Some("e2e/*.spec.ts")), before);
    let foreign = f.root.with_file_name("foreign");
    fs::create_dir_all(&foreign).unwrap();
    f.err(&["affected", "src/util.ts", "-p", foreign.to_str().unwrap(), "--filter", "*"]);
    f.err(&["affected", "../foreign/util.ts", "-p", f.path(), "--filter", "*"]);
    f.err(&["affected", foreign.join("util.ts").to_str().unwrap(), "-p", f.path(), "--filter", "*"]);
    for invalid in [
        "?",
        "a???",
        "*??",
        "**??",
        "😀?",
        "e2e/\n*",
        &"a".repeat(4097),
    ] {
        f.err(&["affected", "src/util.ts", "-p", f.path(), "--filter", invalid]);
    }
}

// This separate depth/frontier test was planned in the last execution call,
// but that call was disconnected before confirmed execution. It is not tested.
#[test]
fn affected_local_filter_respects_transitive_depth_and_stops_at_matching_tests() {
    let f = F::new(false);
    for (path, body) in [
        (
            "packages/web/helper.ts",
            "import { unique } from '../../src/util';\nexport function helper(){ return unique(); }\n",
        ),
        (
            "packages/web/e2e/flow.spec.ts",
            "import { helper } from '../helper';\nexport function flow(){ return helper(); }\n",
        ),
        (
            "packages/web/e2e/downstream.spec.ts",
            "import { flow } from './flow.spec';\nexport function downstream(){ return flow(); }\n",
        ),
    ] {
        let file = f.root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
    f.ok(&["sync", f.path()]);
    let query = |depth: &str, filter: &str| -> Value {
        serde_json::from_str(&f.ok(&[
            "affected",
            "src/util.ts",
            "-p",
            f.path(),
            "--depth",
            depth,
            "--filter",
            filter,
            "--json",
        ]))
        .unwrap()
    };
    assert_eq!(query("1", "e2e/*.spec.ts")["affectedTests"], json!([]));
    let depth_two = query("2", "e2e/*.spec.ts");
    assert_eq!(
        depth_two["affectedTests"],
        json!(["packages/web/e2e/flow.spec.ts"])
    );
    assert_eq!(query("5", "e2e/*.spec.ts"), depth_two);
    // Prove the downstream edge exists when flow.spec is not itself matched.
    assert_eq!(query("2", "downstream.spec.ts")["affectedTests"], json!([]));
    assert_eq!(
        query("3", "downstream.spec.ts")["affectedTests"],
        json!(["packages/web/e2e/downstream.spec.ts"])
    );
    assert_eq!(
        query("5", "helper.ts")["affectedTests"],
        json!(["packages/web/helper.ts"])
    );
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
fn stdio_call(f: &F, options: &[&str], name: &str, arguments: Value) -> Value {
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
        .args(options)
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
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":arguments}}),
    );
    let v = get(&mut rx);
    drop(tx);
    let mut drain = String::new();
    rx.read_to_string(&mut drain).unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(v["id"], 2);
    assert!(v["result"].is_object(), "{v}");
    v
}

#[test]
fn actual_stdio_remains_snapshot_only_even_with_explicit_project_path() {
    let f = F::new(false);
    let v = stdio_call(
        &f,
        &[],
        "spannercg_node",
        json!({"repo":"sample","file":"src/util.ts","projectPath":f.path()}),
    );
    let payload: Value =
        serde_json::from_str(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(payload["code"]["available"], false);
    assert!(!v.to_string().contains("source-only-marker"));
}

#[test]
fn actual_combined_local_agent_profile_defaults_to_markdown_and_respects_json() {
    let f = F::new(false);
    let call = |options: &[&str]| {
        let v = stdio_call(&f, options, "spannercg_explore", json!({"query":"unique"}));
        assert_ne!(v["result"]["isError"], true, "{v}");
        v["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let default = call(&["--checkout-source", "--upstream-surface"]);
    assert!(
        default.contains("Snapshot:")
            && default.contains("source-only-marker")
            && default.contains("verified checkout sample"),
        "{default}"
    );
    assert_eq!(
        default,
        call(&[
            "--checkout-source",
            "--upstream-surface",
            "--response-format",
            "markdown"
        ])
    );
    let explicit = call(&[
        "--checkout-source",
        "--upstream-surface",
        "--response-format",
        "json",
    ]);
    let json: Value = serde_json::from_str(&explicit).unwrap();
    assert!(
        json.get("verifiedCheckoutSource").is_some() && explicit.contains("source-only-marker")
    );
    assert_eq!(
        explicit,
        call(&["--checkout-source", "--upstream-surface", "--json"])
    );
    assert_eq!(explicit, call(&["--checkout-source"]));
    let ordinary = call(&["--upstream-surface"]);
    let snapshot: Value = serde_json::from_str(&ordinary).unwrap();
    assert!(
        snapshot.get("verifiedCheckoutSource").is_none()
            && !ordinary.contains("source-only-marker")
    );

    fs::write(
        f.root.join("src/util.ts"),
        SRC.replace("source-only-marker", "unindexed-marker"),
    )
    .unwrap();
    let drifted = call(&["--checkout-source", "--upstream-surface"]);
    assert!(
        drifted.contains("checkout source differs from indexed digest; sync first")
            && !drifted.contains("source-only-marker")
            && !drifted.contains("unindexed-marker"),
        "{drifted}"
    );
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

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod selected_first {
    use super::*;
    fn cmd(db: &std::path::Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_codeweave"))
            .arg("--db")
            .arg(db)
            .args(args)
            .env_remove("SPANNERCG_REPO")
            .env_remove("SPANNERCG_DB")
            .output()
            .unwrap()
    }
    fn ok(db: &std::path::Path, args: &[&str]) -> Value {
        let o = cmd(db, args);
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn fail(db: &std::path::Path, args: &[&str]) {
        let o = cmd(db, args);
        assert!(
            !o.status.success(),
            "unexpected selected publication {args:?}"
        );
    }
    fn setup() -> (TempDir, PathBuf, PathBuf) {
        let t = tempdir().unwrap();
        let root = t.path().join("checkout");
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let db = t.path().canonicalize().unwrap().join("graph.sqlite");
        fs::write(root.join("app.yaml"), "name: test\n").unwrap();
        fs::write(root.join("view.twig"), "{{ title }}\n").unwrap();
        fs::write(root.join("application.properties"), "server.port=8080\n").unwrap();
        fs::write(root.join("unselected.yaml"), "other: true\n").unwrap();
        (t, root, db)
    }
    #[test]
    fn selected_file_local_is_already_strict() {
        let (_t, root, db) = setup();
        let root=root.to_str().unwrap();
        let published=ok(&db,&["--repo","r","sync",root,"--path","app.yaml","--strict"]);
        assert_eq!(published["published"],true);
        let before=ok(&db,&["--repo","r","--json","status"]);
        let unchanged=ok(&db,&["--repo","r","sync",root,"--path","app.yaml"]);
        assert_eq!(unchanged["published"],false);
        assert_eq!(unchanged["revision"],published["revision"]);
        let strict=ok(&db,&["--repo","r","sync",root,"--path","app.yaml","--strict"]);
        assert_eq!(strict,unchanged);
        // Neither spelling broadens the established selected roster.
        fail(&db,&["--repo","r","sync",root,"--path","view.twig"]);
        fail(&db,&["--repo","r","sync",root,"--path","view.twig","--strict"]);
        let after=ok(&db,&["--repo","r","--json","status"]);
        assert_eq!(before["revision"],after["revision"]);
        assert_eq!(before["counts"],after["counts"]);
    }
    #[test]
    fn selected_dispatch_preserves_lexical_causes_before_writer() {
        let (t, root, db) = setup();
        fs::write(root.join("ordinary.ts"), "export function ordinary(){return 1;}\n").unwrap();
        let outside = t.path().join("external.ts");
        fs::write(&outside, "UNREAD_EXTERNAL_MARKER_9284").unwrap();
        let root = root.to_str().unwrap();
        let cases: &[(&[&str], &str)] = &[
            (&["../external.ts"], "noncanonical"),
            (&["src//x.ts"], "noncanonical"),
            (&[".hidden.ts"], "noncanonical"),
            (&["node_modules/x.ts"], "excluded"),
            (&["src/x.tsx"], "plain .ts"),
            (&["types.d.ts"], "plain .ts"),
            (&["ordinary.ts", "app.yaml"], "plain .ts"),
            (&["app.yaml", "ordinary.ts"], "plain .ts"),
        ];
        let reject = |paths: &[&str], cause: &str| {
            let mut args = vec!["--repo", "r", "sync", root];
            for path in paths {
                args.extend(["--path", *path]);
            }
            let o = cmd(&db, &args);
            let stderr = String::from_utf8_lossy(&o.stderr);
            assert!(!o.status.success(), "{args:?}");
            assert!(
                stderr.contains("full sync required") && stderr.contains(cause),
                "{args:?}: {stderr}"
            );
            assert!(o.stdout.is_empty(), "{args:?}");
            assert_eq!(fs::read_to_string(&outside).unwrap(), "UNREAD_EXTERNAL_MARKER_9284");
        };
        for &(paths, cause) in cases {
            reject(paths, cause);
            assert!(!db.exists());
            for suffix in ["graph.sqlite.writer.lock", "graph.sqlite-wal", "graph.sqlite-shm", "graph.sqlite-journal"] {
                assert!(!db.with_file_name(suffix).exists(), "{suffix}");
            }
        }
        let first = ok(&db, &["--repo", "r", "--json", "index", root]);
        let old = first["revision"].as_str().unwrap().to_owned();
        let main = fs::read(&db).unwrap();
        for &(paths, cause) in cases {
            reject(paths, cause);
            assert_eq!(fs::read(&db).unwrap(), main);
            assert_eq!(cg_core::Store::open_read_only(&db).unwrap().revision("r").unwrap().unwrap(), old);
        }
    }

    #[test]
    fn actual_selected_first_warm_and_explicit_full_transition() {
        let (_t, root, db) = setup();
        let root = root.to_str().unwrap();
        let args = [
            "--repo",
            "r",
            "sync",
            root,
            "--path",
            "app.yaml",
            "--path",
            "view.twig",
            "--path",
            "application.properties",
        ];
        let first = ok(&db, &args);
        assert_eq!(first["published"], true);
        assert_eq!(first["files"], 3);
        assert_eq!(first["nodes"], 1);
        assert_eq!(first["skippedUnsupported"], 0);
        assert_eq!(first["selectedScope"]["kind"], "fileLocalSelected");
        assert!(first.get("publicationScan").is_none());
        let store = cg_core::Store::open_read_only(&db).unwrap();
        let snap = store.snapshot("r").unwrap().unwrap();
        assert_eq!(
            snap.files
                .iter()
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            ["app.yaml", "application.properties", "view.twig"]
        );
        assert!(snap.files.iter().all(|f| f.source.is_none()));
        let status = ok(&db, &["--repo", "r", "--json", "status"]);
        assert_eq!(status["index"]["state"], "publishedUnqualified");
        assert!(status["index"]["scan"].is_null());
        assert_eq!(status["index"]["scope"]["files"], 3);
        let pin = store.read_view().unwrap();
        let noop = ok(&db, &args);
        assert_eq!(noop["published"], false);
        assert_eq!(noop["revision"], first["revision"]);
        fs::write(std::path::Path::new(root).join("app.yaml"), "name: rest\n").unwrap();
        let warm = ok(&db, &args);
        assert_eq!(warm["published"], true);
        assert_ne!(warm["revision"], first["revision"]);
        assert_eq!(
            pin.snapshot_revision("r").unwrap(),
            first["revision"].as_str().unwrap()
        );
        fail(&db, &["--repo", "r", "sync", root, "--path", "app.yaml"]);
        fail(
            &db,
            &[
                "--repo",
                "r",
                "repair-derived",
                root,
                "--at-revision",
                warm["revision"].as_str().unwrap(),
                "--yes",
            ],
        );
        let full = ok(&db, &["--repo", "r", "index", root]);
        assert_eq!(full["files"], 4);
        assert_ne!(full["revision"], warm["revision"]);
        let fresh = db.with_file_name("fresh.sqlite");
        let independent = ok(&fresh, &["--repo", "r", "index", root]);
        assert_eq!(full["revision"], independent["revision"]);
        assert_eq!(
            cg_core::Store::open_read_only(&db)
                .unwrap()
                .snapshot("r")
                .unwrap()
                .unwrap()
                .files,
            cg_core::Store::open_read_only(&fresh)
                .unwrap()
                .snapshot("r")
                .unwrap()
                .unwrap()
                .files
        );
        assert_eq!(
            pin.snapshot_revision("r").unwrap(),
            first["revision"].as_str().unwrap()
        );
    }
    #[test]
    fn invalid_fresh_selected_has_no_db_or_lease_and_cannot_erase_existing_scope() {
        let (_t, root, db) = setup();
        let p = root.to_str().unwrap();
        let lease = db.with_file_name("graph.sqlite.writer.lock");
        let args = [
            "--repo",
            "r",
            "sync",
            p,
            "--path",
            "app.yaml",
            "--path",
            "view.twig",
        ];
        fs::write(root.join("view.twig"), "{% include 'other.twig' %}").unwrap();
        fail(&db, &args);
        assert!(!db.exists() && !lease.exists());
        fs::write(root.join("view.twig"), "{{ title }}\n").unwrap();
        let side = db.with_file_name("graph.sqlite-wal");
        fs::write(&side, b"stale").unwrap();
        fail(&db, &args);
        assert!(!db.exists() && !lease.exists());
        assert_eq!(fs::read(&side).unwrap(), b"stale");
        fs::remove_file(side).unwrap();
        fail(&db, &["sync", p, "--path", "app.yaml"]);
        assert!(!db.exists() && !lease.exists());
        let initial = ok(&db, &["setup", "--create-repo", "r"]);
        let other = ok(&db, &["setup", "--create-repo", "peer"]);
        fail(&db, &["--repo", "unknown", "sync", p, "--path", "app.yaml"]);
        let reader = cg_core::Store::open_read_only(&db).unwrap();
        let pin = reader.read_view().unwrap();
        let first = ok(&db, &args);
        assert_eq!(first["files"], 2);
        assert_eq!(
            pin.snapshot_revision("r").unwrap(),
            initial["revision"].as_str().unwrap()
        );
        assert_eq!(
            pin.snapshot_revision("peer").unwrap(),
            other["revision"].as_str().unwrap()
        );
        fs::remove_file(root.join("view.twig")).unwrap();
        fail(&db, &args);
        let fresh = cg_core::Store::open_read_only(&db).unwrap();
        assert_eq!(
            fresh.revision("r").unwrap().as_deref(),
            first["revision"].as_str()
        );
        assert_eq!(
            fresh.revision("peer").unwrap().as_deref(),
            other["revision"].as_str()
        );
    }
}
