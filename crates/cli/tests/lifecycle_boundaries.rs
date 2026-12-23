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

#[test]
fn discovery_prefers_the_unified_antigravity_profile_and_never_prints_unrelated_fields() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let db = root.join("graph-never-created");
    let inspect = |id| {
        go(
            &db,
            &[
                "client-profile",
                "--client",
                id,
                "--profile-root",
                root.to_str().unwrap(),
            ],
        )
    };
    let legacy = root.join(".gemini/antigravity/mcp_config.json");
    let unified = root.join(".gemini/config/mcp_config.json");
    assert_eq!(inspect("agy")["target"], legacy.to_str().unwrap());
    assert!(!root.join(".gemini").exists());
    fs::create_dir_all(unified.parent().unwrap()).unwrap();
    let sentinel = "outside-secret-995";
    let blank = json!({"irrelevant":sentinel,"mcpServers":{"sibling":{"disabled":true}}});
    fs::write(&unified, blank.to_string()).unwrap();
    let before = fs::read(&unified).unwrap();
    let preview = inspect("agy");
    assert_eq!(preview["target"], unified.to_str().unwrap());
    assert_eq!(preview["entryState"], "absent");
    assert_eq!(preview["writes"], false);
    assert!(!preview.to_string().contains(sentinel));
    assert_eq!(fs::read(&unified).unwrap(), before);
    assert!(!db.exists());
    fs::write(
        &unified,
        r#"{"mcpServers":{"codeweave":{"command":"not-ours"}}}"#,
    )
    .unwrap();
    assert_eq!(inspect("agy")["entryState"], "conflict-or-invalid");
    fs::write(&unified, "{ invalid + outside-secret-995").unwrap();
    let bad = inspect("agy");
    assert_eq!(bad["entryState"], "conflict-or-invalid");
    assert!(!bad.to_string().contains(sentinel));
    fs::remove_file(&unified).unwrap();
    fs::write(unified.parent().unwrap().join(".migrated"), "").unwrap();
    assert_eq!(inspect("agy")["target"], unified.to_str().unwrap());
    for (id, rel) in [
        ("pi", ".pi/agent/mcp.json"),
        ("codex", ".codex/config.toml"),
    ] {
        let v = inspect(id);
        let file = root.join(rel);
        assert_eq!(v["target"], file.to_str().unwrap());
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let target = file.to_str().unwrap();
        assert_eq!(
            go(
                &db,
                &["install", "--client", id, "--target", target, "--apply"]
            )["written"],
            true
        );
        assert_eq!(inspect(id)["entryState"], "matching");
        assert_eq!(
            go(
                &db,
                &["install", "--client", id, "--target", target, "--apply"]
            )["written"],
            false
        );
        assert_eq!(
            go(
                &db,
                &["uninstall", "--client", id, "--target", target, "--apply"]
            )["written"],
            true
        );
        assert_eq!(inspect(id)["entryState"], "absent");
    }
}
#[test]
fn discovery_does_not_follow_root_prefixes_children_and_unsafe_files() {
    let t = tempdir().unwrap();
    let root = t.path().canonicalize().unwrap();
    let db = root.join("never");
    let profile = root.join("actual/home");
    fs::create_dir_all(&profile).unwrap();
    let child = profile.join(".codex");
    let outside = root.join("foreign");
    fs::create_dir(&outside).unwrap();
    symlink(root.join("actual"), root.join("alias")).unwrap();
    let check = |p: &Path| {
        let a = cli(
            &db,
            &[
                "client-profile",
                "--client",
                "codex",
                "--profile-root",
                p.to_str().unwrap(),
            ],
        );
        assert!(!a.status.success());
        assert!(a.stdout.is_empty());
    };
    check(&root.join("alias/home"));
    check(&profile.join("../home"));
    symlink(&outside, &child).unwrap();
    check(&profile);
    fs::remove_file(&child).unwrap();
    fs::create_dir(&child).unwrap();
    let ext = outside.join("config.toml");
    fs::write(&ext, "external-marker").unwrap();
    let target = child.join("config.toml");
    symlink(&ext, &target).unwrap();
    check(&profile);
    fs::remove_file(&target).unwrap();
    fs::hard_link(&ext, &target).unwrap();
    check(&profile);
    fs::remove_file(&target).unwrap();
    fs::create_dir(&target).unwrap();
    check(&profile);
    fs::remove_dir(&target).unwrap();
    fs::write(&target, vec![b'a'; 1024 * 1024 + 1]).unwrap();
    check(&profile);
    assert!(!db.exists());
    assert_eq!(fs::read_to_string(ext).unwrap(), "external-marker");
}
#[test]
fn registry_is_discovery_only_and_old_client_config_remains_available() {
    let t = tempdir().unwrap();
    let db = t.path().join("untouched");
    let list = go(&db, &["client-list"]);
    assert_eq!(list["clients"].as_array().unwrap().len(), 8);
    assert_eq!(
        go(&db, &["client-list", "--select", "pi,codex"])["clients"],
        json!(["pi", "codex"])
    );
    assert_eq!(
        go(&db, &["client-list", "--select", "none"])["clients"],
        json!([])
    );
    denied(
        &db,
        &["client-list", "--select", "codex,nonesuch"],
        "Unknown --select",
    );
    let p = t.path().canonicalize().unwrap();
    denied(
        &db,
        &[
            "client-profile",
            "--client",
            "claude",
            "--profile-root",
            p.to_str().unwrap(),
        ],
        "discovery supports",
    );
    assert!(
        cli(&db, &["client-config", "--client", "codex", "--all-tools"])
            .status
            .success()
    );
    assert!(!db.exists());
}

#[test]
fn explicit_watch_refusal_precedes_database_and_endpoint_side_effects() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("repo");
    fs::create_dir(&root).unwrap();
    let missing = dir.path().join("data");
    let archive = missing.join("graph");
    for mode in ["watch", "daemon"] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeweave"));
        cmd.args(["--db"])
            .arg(&archive)
            .args(["--repo", "sample", mode])
            .arg(&root);
        if mode == "daemon" {
            cmd.args(["--listen", "0.0.0.0:0", "--token-file"])
                .arg(dir.path().join("missing-token"));
        }
        let r = cmd
            .env("SPANNERCG_NO_WATCH", "1")
            .env("SPANNERCG_FORCE_WATCH", "1")
            .output()
            .unwrap();
        assert!(!r.status.success());
        assert!(String::from_utf8_lossy(&r.stderr).contains("SPANNERCG_NO_WATCH=1"));
        assert!(!missing.exists());
    }
    let r = Command::new(env!("CARGO_BIN_EXE_codeweave"))
        .arg("--db")
        .arg(&archive)
        .arg("archive-info")
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(!missing.exists());
}

#[test]
fn explicit_preparation_creates_only_selected_private_directories_and_never_config() {
    let dir = tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let db = root.join("never");
    let cmd = |apply: bool| {
        let mut a = vec![
            "prepare-client-dir",
            "--client",
            "pi",
            "--profile-root",
            root.to_str().unwrap(),
        ];
        if apply {
            a.push("--apply");
        }
        go(&db, &a)
    };
    let p = cmd(false);
    assert_eq!(p["needed"], true);
    assert_eq!(p["created"], json!([]));
    assert!(!root.join(".pi").exists());
    let actual = cmd(true);
    assert_eq!(actual["created"].as_array().unwrap().len(), 2);
    assert_eq!(actual["configWritten"], false);
    for part in [".pi", ".pi/agent"] {
        assert_eq!(
            fs::metadata(root.join(part)).unwrap().permissions().mode() & 0o077,
            0
        );
    }
    assert_eq!(cmd(true)["needed"], false);
    assert!(!root.join(".pi/agent/mcp.json").exists());
    let foreign = root.join("foreign");
    fs::create_dir(&foreign).unwrap();
    fs::remove_dir(root.join(".pi/agent")).unwrap();
    symlink(&foreign, root.join(".pi/agent")).unwrap();
    let bad = cli(
        &db,
        &[
            "prepare-client-dir",
            "--client",
            "pi",
            "--profile-root",
            root.to_str().unwrap(),
            "--apply",
        ],
    );
    assert!(!bad.status.success());
    assert_eq!(fs::read_dir(foreign).unwrap().count(), 0);
    assert!(!db.exists());
}

#[test]
fn explicit_removal_is_side_effect_free_when_absent_and_never_uses_symlink_ancestors() {
    let tmp = tempdir().unwrap();
    let t = tmp.path().canonicalize().unwrap();
    let db = t.join("graph");
    let file = t.join("missing.json");
    for target in [&file, &t.join("absent-dir/mcp.json")] {
        assert_eq!(
            go(
                &db,
                &[
                    "uninstall",
                    "--client",
                    "pi",
                    "--target",
                    target.to_str().unwrap(),
                    "--apply"
                ]
            )["written"],
            false
        );
    }
    assert_eq!(fs::read_dir(&t).unwrap().count(), 0);
    let home = t.join("real");
    fs::create_dir(&home).unwrap();
    symlink(&home, t.join("alias")).unwrap();
    let alias = t.join("alias/test.json");
    for op in ["install", "uninstall"] {
        let o = cli(
            &db,
            &[
                op,
                "--client",
                "pi",
                "--target",
                alias.to_str().unwrap(),
                "--apply",
            ],
        );
        assert!(!o.status.success());
        assert_eq!(fs::read_dir(&home).unwrap().count(), 0);
    }
    let file = home.join("test.json");
    fs::write(&file, "{}").unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o4600)).unwrap();
    for op in ["install", "uninstall"] {
        assert!(!cli(
            &db,
            &[
                op,
                "--client",
                "pi",
                "--target",
                file.to_str().unwrap(),
                "--apply"
            ]
        )
        .status
        .success());
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}");
    }
}
#[test]
fn agy_lists_both_fixed_profiles_without_migrating_or_reporting_private_settings() {
    let tmp = tempdir().unwrap();
    let t = tmp.path().canonicalize().unwrap();
    let db = t.join("db");
    let legacy = t.join(".gemini/antigravity/mcp_config.json");
    let unified = t.join(".gemini/config/mcp_config.json");
    for file in [&legacy, &unified] {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
    }
    let arg = [
        "client-profile",
        "--client",
        "agy",
        "--profile-root",
        t.to_str().unwrap(),
    ];
    assert_eq!(go(&db, &arg)["target"], legacy.to_str().unwrap());
    go(
        &db,
        &[
            "install",
            "--client",
            "agy",
            "--target",
            legacy.to_str().unwrap(),
            "--apply",
        ],
    );
    let b = fs::read(&legacy).unwrap();
    fs::write(
        &unified,
        r#"{"mcpServers":{"codeweave":{"env":{"secret":"PRIVATE_SENTINEL_NOT_ECHOED"}}}}"#,
    )
    .unwrap();
    let result = go(&db, &arg);
    assert_eq!(result["target"], unified.to_str().unwrap());
    assert_eq!(result["locations"][0]["entryState"], "matching");
    assert_eq!(result["locations"][1]["entryState"], "conflict-or-invalid");
    assert!(!result.to_string().contains("PRIVATE_SENTINEL"));
    assert_eq!(fs::read(&legacy).unwrap(), b);
    go(
        &db,
        &[
            "uninstall",
            "--client",
            "agy",
            "--target",
            legacy.to_str().unwrap(),
            "--apply",
        ],
    );
    let result = go(&db, &arg);
    assert_eq!(result["locations"][0]["entryState"], "absent");
    assert_eq!(result["locations"][1]["entryState"], "conflict-or-invalid");
    assert!(fs::read_to_string(&unified)
        .unwrap()
        .contains("PRIVATE_SENTINEL"));
    assert!(!db.exists());
}

#[test]
fn scoped_root_preflight_is_metadata_only_and_rejected_checkout_does_not_create_an_archive() {
    let dir = tempdir().unwrap();
    let account = dir.path().join("accounts/person");
    let private = account.join(".ssh/sub");
    let project = account.join("src");
    let sibling = dir.path().join("accounts-ordinary");
    let alias = dir.path().join("selected");
    for p in [&private, &project, &sibling] {
        fs::create_dir_all(p).unwrap();
    }
    symlink(&private, &alias).unwrap();
    let relocated = dir.path().join("mounted-private");
    fs::create_dir_all(relocated.join("nested")).unwrap();
    let private_link = account.join(".aws");
    symlink(&relocated, &private_link).unwrap();
    let db = dir.path().join("never-created");
    let invoke = |command: &str, path: &Path| {
        Command::new(env!("CARGO_BIN_EXE_codeweave"))
            .arg("--db")
            .arg(&db)
            .args(["--repo", "fixture", command])
            .arg(path)
            .env("HOME", &account)
            .output()
            .unwrap()
    };
    for p in [
        &account,
        account.parent().unwrap(),
        &private,
        &alias,
        &private_link,
        &relocated.join("nested"),
    ] {
        let v: Value = serde_json::from_slice(&invoke("check-root", p).stdout).unwrap();
        assert_eq!(v["allowed"], false);
        assert!(v["reason"].as_str().unwrap().contains("home"));
        assert!(!invoke("index", p).status.success());
        assert!(!db.exists());
    }
    for p in [&project, &sibling] {
        let v: Value = serde_json::from_slice(&invoke("check-root", p).stdout).unwrap();
        assert_eq!(v, json!({"allowed":true,"reason":null}));
    }
    // Real system roots are only submitted to the metadata-only decision.
    for p in [Path::new("/"), Path::new("/etc")] {
        let v: Value = serde_json::from_slice(&invoke("check-root", p).stdout).unwrap();
        assert_eq!(v["allowed"], false);
        assert!(v["reason"]
            .as_str()
            .unwrap()
            .contains("sensitive system directory"));
    }
    assert!(!db.exists());
    fs::write(sibling.join("visible.ts"), "export const sibling = 1;\n").unwrap();
    assert!(invoke("index", &sibling).status.success());
    assert!(db.exists());
}
