#![cfg(unix)]
use serde_json::{json, Value};
use std::{
    fs,
    net::TcpListener,
    os::unix::fs::{symlink, PermissionsExt},
    path::Path,
    process::{Command, Output},
};
use tempfile::tempdir;

fn cli(db: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codeweave"))
        .arg("--db")
        .arg(db)
        .args(args)
        .env_remove("SPANNERCG_REPO")
        .env_remove("SPANNERCG_TOKEN_FILE")
        .output()
        .unwrap()
}
fn go(db: &Path, args: &[&str]) -> Value {
    let o = cli(db, args);
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout).unwrap()
}
fn denied(db: &Path, args: &[&str], why: &str) {
    let o = cli(db, args);
    assert!(!o.status.success(), "{args:?}");
    assert!(
        String::from_utf8_lossy(&o.stderr).contains(why),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn config_clients_use_their_own_sections_preserve_others_and_match_repo_before_remove() {
    let t = tempdir().unwrap();
    let db = t.path().join("graph");
    for client in [
        "codex", "pi", "agy", "claude", "cursor", "gemini", "kiro", "opencode",
    ] {
        let suffix = if client == "codex" { "toml" } else { "json" };
        let target = t.path().join(format!("{client}.{suffix}"));
        let p = target.to_str().unwrap();
        let add = [
            "--repo", "scope", "install", "--client", client, "--target", p, "--apply",
        ];
        let del = [
            "--repo",
            "scope",
            "uninstall",
            "--client",
            client,
            "--target",
            p,
            "--apply",
        ];
        // Preview of a missing target creates neither file nor sidecar.
        assert_eq!(
            go(&db, &["uninstall", "--client", client, "--target", p])["written"],
            false
        );
        assert!(!target.exists());
        assert_eq!(go(&db, &add)["written"], true);
        let before = fs::read_to_string(&target).unwrap();
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o077,
            0
        );
        if client == "opencode" {
            let v: Value = serde_json::from_str(&before).unwrap();
            assert_eq!(v["mcp"]["codeweave"]["type"], "local");
            assert_eq!(v["mcp"]["codeweave"]["enabled"], true);
            assert!(v["mcp"]["codeweave"]["command"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "scope"));
            assert!(v.get("mcpServers").is_none());
        } else if client != "codex" {
            let v: Value = serde_json::from_str(&before).unwrap();
            assert!(v["mcpServers"]["codeweave"]["args"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a == "scope"));
        }
        assert_eq!(go(&db, &add)["written"], false);
        denied(
            &db,
            &[
                "--repo",
                "another",
                "uninstall",
                "--client",
                client,
                "--target",
                p,
                "--apply",
            ],
            "differs",
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), before);
        assert_eq!(go(&db, &del)["written"], true);
        assert_eq!(go(&db, &del)["written"], false);
    }
    assert!(!db.exists());
}

#[test]
fn nonregular_oversized_foreign_or_concurrently_locked_config_is_never_rewritten() {
    let t = tempdir().unwrap();
    let db = t.path().join("graph");
    let target = t.path().join("config.toml");
    let p = target.to_str().unwrap();
    let add = ["install", "--target", p, "--client", "codex", "--apply"];
    for (body, reason) in [
        ("[broken", "invalid TOML"),
        ("mcp_servers=3", "not a table"),
        ("[mcp_servers]\ncodeweave=123", "not a table"),
        ("[mcp_servers.codeweave]\ncommand=7\nargs=[1]", "differs"),
    ] {
        fs::write(&target, body).unwrap();
        denied(&db, &add, reason);
        assert_eq!(fs::read_to_string(&target).unwrap(), body);
    }
    let valid = "[mcp_servers.other]\ncommand='peer'\nargs=[]\n";
    fs::write(&target, valid).unwrap();
    let shadow = t.path().join("hardlink");
    fs::hard_link(&target, &shadow).unwrap();
    denied(&db, &add, "multiply-linked");
    assert_eq!(fs::read_to_string(&shadow).unwrap(), valid);
    fs::remove_file(shadow).unwrap();
    go(&db, &add);
    go(
        &db,
        &["uninstall", "--target", p, "--client", "codex", "--apply"],
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), valid);
    let lock = fs::File::open(t.path().join("config.toml.codeweave.lock")).unwrap();
    lock.try_lock().unwrap();
    denied(&db, &add, "config edit already active");
    drop(lock);
    let oversized = " ".repeat(1024 * 1024 + 1);
    fs::write(&target, &oversized).unwrap();
    denied(&db, &add, "1 MiB");
    assert_eq!(fs::metadata(&target).unwrap().len(), oversized.len() as u64);
    fs::remove_file(&target).unwrap();
    fs::create_dir(&target).unwrap();
    denied(&db, &add, "regular file");
    denied(
        &db,
        &["install", "--target", p, "--client", "pi", "--apply"],
        "extension",
    );
    denied(
        &db,
        &[
            "install",
            "--target",
            p,
            "--client",
            "codex",
            "--apply",
            "--dry-run",
        ],
        "cannot be used",
    );
}

#[test]
fn invalid_daemon_endpoint_and_new_invalid_checkout_do_not_publish_or_take_a_lease() {
    let t = tempdir().unwrap();
    let root = t.path().join("checkout");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("a.py"), "def fixture(): pass\n").unwrap();
    let db = t.path().join("graph");
    let p = root.to_str().unwrap();
    let token = t.path().join("token");
    fs::write(&token, "0123456789abcdef0123456789abcdef").unwrap();
    let path = token.to_str().unwrap();
    for (addr, mode, reason) in [
        ("0.0.0.0:0", 0o600, "loopback"),
        ("127.0.0.1:0", 0o644, "private"),
    ] {
        fs::set_permissions(&token, fs::Permissions::from_mode(mode)).unwrap();
        denied(
            &db,
            &[
                "--repo",
                "a",
                "daemon",
                p,
                "--listen",
                addr,
                "--token-file",
                path,
            ],
            reason,
        );
        assert!(!db.exists());
    }
    fs::set_permissions(&token, fs::Permissions::from_mode(0o600)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    assert!(!cli(
        &db,
        &[
            "--repo",
            "a",
            "daemon",
            p,
            "--listen",
            &listener.local_addr().unwrap().to_string(),
            "--token-file",
            path
        ]
    )
    .status
    .success());
    assert!(!db.exists());
    drop(listener);
    fs::write(root.join("spannercg.json"), "{broken").unwrap();
    denied(&db, &["--repo", "a", "watch", p], "invalid spannercg");
    assert_eq!(go(&db, &["repos"])["repos"], json!([]));
    assert_eq!(go(&db, &["writer-status"])["writerActive"], false);
}

#[test]
fn immutable_index_rejects_unpinned_overlays_and_unknown_git_pointers_without_replacing_live_snapshot(
) {
    let t = tempdir().unwrap();
    let root = t.path().join("checkout");
    fs::create_dir(&root).unwrap();
    let db = t.path().join("db");
    let p = root.to_str().unwrap();
    fs::write(root.join("a.py"), "def first(): pass\n").unwrap();
    let current = go(&db, &["--repo", "safe", "index", p]);
    denied(
        &db,
        &[
            "--repo",
            "safe",
            "index-commit",
            p,
            "--commit",
            "abc",
            "--scip",
            "not-opened",
        ],
        "not pinned",
    );
    let sha = "abcdef".repeat(7);
    let fake = &sha[..40];
    for marker in [
        "not a pointer",
        "gitdir: nonexistent",
        "gitdir: .",
        "gitdir: /",
    ] {
        fs::write(root.join(".git"), marker).unwrap();
        denied(
            &db,
            &["--repo", "safe", "index-commit", p, "--commit", fake],
            "verified linked Git worktree",
        );
    }
    fs::write(root.join(".git"), "a".repeat(8193)).unwrap();
    denied(
        &db,
        &["--repo", "safe", "index-commit", p, "--commit", fake],
        "verified linked Git worktree",
    );
    assert_eq!(go(&db, &["status"])["revision"], current["revision"]);
    let alias = t.path().join("alias");
    fs::hard_link(&db, &alias).unwrap();
    denied(&alias, &["setup"], "hard-linked");
    fs::remove_file(&alias).unwrap();
    symlink(&db, &alias).unwrap();
    denied(&alias, &["setup"], "symlink");
}
