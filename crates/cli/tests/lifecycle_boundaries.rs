#![cfg(unix)]
use serde_json::{json, Value};
use std::{
    fs,
    net::TcpListener,
    os::unix::{
        ffi::OsStrExt,
        fs::{symlink, MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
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
    let root = t.path().canonicalize().unwrap();
    for client in [
        "codex", "pi", "agy", "claude", "cursor", "gemini", "kiro", "opencode",
    ] {
        let suffix = if client == "codex" { "toml" } else { "json" };
        let target = root.join(format!("{client}.{suffix}"));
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
    let target = t.path().canonicalize().unwrap().join("config.toml");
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

const AGY_PROFILE_SECRET: &str = "PRIVATE_AGY_PROFILE_SENTINEL_NOT_ECHOED";
const AGY_LEGACY: &str = ".gemini/antigravity/mcp_config.json";
const AGY_UNIFIED: &str = ".gemini/config/mcp_config.json";
const AGY_MARKER: &str = ".gemini/config/.migrated";

// Metadata and bytes, without following a symlink or comparing read atime.
#[derive(Debug, PartialEq, Eq)]
struct ProfileLeaf {
    relative: PathBuf,
    dev: u64,
    inode: u64,
    mode: u32,
    modified: (i64, i64),
    bytes: Vec<u8>,
}

fn profile_tree(root: &Path) -> Vec<ProfileLeaf> {
    fn walk(root: &Path, path: &Path, rows: &mut Vec<ProfileLeaf>) {
        let md = fs::symlink_metadata(path).unwrap();
        let bytes = if md.file_type().is_symlink() {
            fs::read_link(path).unwrap().as_os_str().as_bytes().to_vec()
        } else if md.is_file() {
            fs::read(path).unwrap()
        } else {
            Vec::new()
        };
        rows.push(ProfileLeaf {
            relative: path.strip_prefix(root).unwrap().to_path_buf(),
            dev: md.dev(),
            inode: md.ino(),
            mode: md.mode(),
            modified: (md.mtime(), md.mtime_nsec()),
            bytes,
        });
        if md.is_dir() {
            let mut children = fs::read_dir(path)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect::<Vec<_>>();
            children.sort();
            for child in children {
                walk(root, &child, rows);
            }
        }
    }
    let mut rows = Vec::new();
    walk(root, root, &mut rows);
    rows
}

struct AgyProfileFixture {
    _temp: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
    fake_home: PathBuf,
    db: PathBuf,
}

impl AgyProfileFixture {
    fn new() -> Self {
        let temp = tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let root = base.join("explicit-profile");
        let fake_home = base.join("fake-home");
        fs::create_dir(&root).unwrap();
        for rel in [AGY_LEGACY, AGY_UNIFIED] {
            let file = fake_home.join(rel);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, json!({"private":AGY_PROFILE_SECRET}).to_string()).unwrap();
        }
        fs::write(fake_home.join(AGY_MARKER), "").unwrap();
        let db = base.join("graph-never-created");
        Self {
            _temp: temp,
            base,
            root,
            fake_home,
            db,
        }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeweave"));
        command
            .arg("--db")
            .arg(&self.db)
            .args(["--repo", "profile-scope"])
            .env_remove("SPANNERCG_REPO")
            .env_remove("SPANNERCG_TOKEN_FILE")
            .env("HOME", &self.fake_home)
            .env("XDG_CONFIG_HOME", self.fake_home.join("xdg-config"))
            .env("XDG_DATA_HOME", self.fake_home.join("xdg-data"))
            .env("XDG_CACHE_HOME", self.fake_home.join("xdg-cache"))
            .env("XDG_STATE_HOME", self.fake_home.join("xdg-state"));
        command
    }

    // Learn the exact ownership descriptor through the preexisting actual
    // single-target installer in a separate synthetic file.
    fn exact_entry(&self) -> Value {
        let seed = self.base.join("seed.json");
        let home_before = profile_tree(&self.fake_home);
        let o = self
            .command()
            .args(["install", "--client", "antigravity", "--target"])
            .arg(&seed)
            .arg("--apply")
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(profile_tree(&self.fake_home), home_before);
        assert!(!self.db.exists());
        let entry = read_config(&seed)["mcpServers"]["codeweave"].clone();
        assert!(entry["command"].is_string());
        assert!(entry["args"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "profile-scope"));
        entry
    }

    fn report(&self, operation: &str, apply: bool, expected: &str) -> Value {
        self.report_at(&self.root, operation, apply, expected)
    }

    fn report_at(&self, root: &Path, operation: &str, apply: bool, expected: &str) -> Value {
        let home_before = profile_tree(&self.fake_home);
        let mut command = self.command();
        command
            .arg(format!("{operation}-profile"))
            .args([
                "--client",
                if operation == "install" {
                    "agy"
                } else {
                    "antigravity"
                },
            ])
            .arg("--profile-root")
            .arg(root);
        if apply {
            command.arg("--apply");
        }
        let o = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&o.stdout);
        let stderr = String::from_utf8_lossy(&o.stderr);
        assert_eq!(
            o.status.success(),
            expected == "complete",
            "{stdout}\n{stderr}"
        );
        for text in [&stdout, &stderr] {
            assert!(!text.contains(AGY_PROFILE_SECRET));
            assert!(!text.contains("profile-scope"));
            assert!(!text.contains(self.db.to_str().unwrap()));
            assert!(!text.contains(root.to_str().unwrap()));
            assert!(!text.contains(self.fake_home.to_str().unwrap()));
        }
        assert_eq!(profile_tree(&self.fake_home), home_before);
        assert!(!self.db.exists());
        let report: Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(report["entry"], "codeweave");
        assert_eq!(report["operation"], operation);
        assert_eq!(report["mode"], if apply { "apply" } else { "dryRun" });
        assert_eq!(report["status"], expected);
        let locations = report["locations"].as_array().unwrap();
        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0]["location"], "legacy");
        assert_eq!(locations[1]["location"], "unified");
        if !apply {
            assert!(locations.iter().all(|l| l["written"] == false));
        }
        report
    }
}

fn read_config(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn write_config(path: &Path, config: &Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(config).unwrap()).unwrap();
}

fn without_managed_entry(mut config: Value) -> Value {
    let servers = config["mcpServers"].as_object_mut().unwrap();
    servers.remove("codeweave");
    if servers.is_empty() {
        config.as_object_mut().unwrap().remove("mcpServers");
    }
    config
}

#[test]
fn agy_profile_legacy_install_preview_is_read_only_and_apply_is_idempotent() {
    let f = AgyProfileFixture::new();
    let exact = f.exact_entry();
    let legacy = f.root.join(AGY_LEGACY);
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    let before = profile_tree(&f.root);
    let preview = f.report("install", false, "complete");
    assert_eq!(preview["locations"][0]["preferred"], true);
    assert_eq!(preview["locations"][1]["preferred"], false);
    assert_eq!(preview["locations"][0]["status"], "wouldInstall");
    assert_eq!(preview["changeNeeded"], true);
    assert_eq!(profile_tree(&f.root), before);

    let applied = f.report("install", true, "complete");
    assert_eq!(applied["locations"][0]["status"], "succeeded");
    assert_eq!(applied["locations"][0]["written"], true);
    assert_eq!(
        read_config(&legacy),
        json!({"mcpServers":{"codeweave":exact}})
    );
    assert_eq!(
        fs::metadata(&legacy).unwrap().permissions().mode() & 0o077,
        0
    );
    assert!(!f.root.join(AGY_UNIFIED).exists());

    let after = profile_tree(&f.root);
    let again = f.report("install", true, "complete");
    assert_eq!(again["changeNeeded"], false);
    assert!(again["locations"]
        .as_array()
        .unwrap()
        .iter()
        .all(|l| l["written"] == false));
    assert_eq!(profile_tree(&f.root), after);
}

#[test]
fn agy_profile_migration_uses_marker_or_unified_file_and_preserves_siblings() {
    for marker_only in [true, false] {
        let f = AgyProfileFixture::new();
        let exact = f.exact_entry();
        let legacy = f.root.join(AGY_LEGACY);
        let unified = f.root.join(AGY_UNIFIED);
        let old = json!({"gemini":{"opaque":AGY_PROFILE_SECRET},"mcpServers":{
            "codeweave":exact.clone(),"spannercg":{"command":"foreign","args":[]},
            "other":{"command":"peer","args":[AGY_PROFILE_SECRET],"disabled":true}}});
        write_config(&legacy, &old);
        let mut next = if marker_only {
            fs::create_dir_all(unified.parent().unwrap()).unwrap();
            fs::write(f.root.join(AGY_MARKER), "").unwrap();
            json!({"mcpServers":{}})
        } else {
            let v = json!({"unrelated":AGY_PROFILE_SECRET,"mcpServers":{
                "disabled-peer":{"command":"peer","args":[],"disabled":true}}});
            write_config(&unified, &v);
            v
        };
        next["mcpServers"]["codeweave"] = exact;
        let before = profile_tree(&f.root);
        let preview = f.report("install", false, "complete");
        assert_eq!(preview["locations"][1]["preferred"], true);
        assert_eq!(preview["locations"][1]["status"], "wouldInstall");
        assert_eq!(preview["locations"][0]["status"], "wouldRemove");
        assert_eq!(profile_tree(&f.root), before);

        let applied = f.report("install", true, "complete");
        assert!(applied["locations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["written"] == true));
        assert_eq!(read_config(&legacy), without_managed_entry(old));
        assert_eq!(read_config(&unified), next);
        let after = profile_tree(&f.root);
        let again = f.report("install", true, "complete");
        assert_eq!(again["changeNeeded"], false);
        assert_eq!(profile_tree(&f.root), after);
    }
}

#[test]
fn agy_profile_uninstall_removes_both_exact_owned_entries_only() {
    let f = AgyProfileFixture::new();
    let exact = f.exact_entry();
    let legacy = f.root.join(AGY_LEGACY);
    let unified = f.root.join(AGY_UNIFIED);
    let original = json!({"gemini":{"private":AGY_PROFILE_SECRET},"mcpServers":{
        "codeweave":exact,"spannercg":{"command":"foreign","args":["serve","--mcp"]},
        "peer":{"command":"peer","args":[],"disabled":true,"unknown":AGY_PROFILE_SECRET}}});
    write_config(&legacy, &original);
    write_config(&unified, &original);
    fs::write(f.root.join(AGY_MARKER), "").unwrap();

    let before = profile_tree(&f.root);
    let preview = f.report("uninstall", false, "complete");
    assert!(preview["locations"]
        .as_array()
        .unwrap()
        .iter()
        .all(|l| l["status"] == "wouldRemove"));
    assert_eq!(profile_tree(&f.root), before);
    let applied = f.report("uninstall", true, "complete");
    assert!(applied["locations"]
        .as_array()
        .unwrap()
        .iter()
        .all(|l| l["written"] == true));
    let expected = without_managed_entry(original);
    assert_eq!(read_config(&legacy), expected);
    assert_eq!(read_config(&unified), expected);
    let after = profile_tree(&f.root);
    let again = f.report("uninstall", true, "complete");
    assert_eq!(again["changeNeeded"], false);
    assert_eq!(profile_tree(&f.root), after);
}

#[test]
fn agy_profile_conflicts_and_prepare_requirement_do_not_write_configs() {
    let f = AgyProfileFixture::new();
    let before = profile_tree(&f.root);
    for apply in [false, true] {
        f.report("install", apply, "needsPrepare");
        assert_eq!(profile_tree(&f.root), before);
    }
    let absent = f.report("uninstall", true, "complete");
    assert_eq!(absent["changeNeeded"], false);
    assert_eq!(profile_tree(&f.root), before);

    // The nonpreferred legacy file has a conflicting managed key. The
    // otherwise valid preferred file must not be changed before detecting it.
    let legacy = f.root.join(AGY_LEGACY);
    let unified = f.root.join(AGY_UNIFIED);
    write_config(
        &legacy,
        &json!({"mcpServers":{"codeweave":{
        "command":"not-owned","args":[AGY_PROFILE_SECRET]}}}),
    );
    write_config(&unified, &json!({"mcpServers":{"peer":{"disabled":true}}}));
    let before = profile_tree(&f.root);
    for operation in ["install", "uninstall"] {
        for apply in [false, true] {
            let denied = f.report(operation, apply, "blocked");
            assert!(denied["locations"]
                .as_array()
                .unwrap()
                .iter()
                .all(|l| l["written"] == false));
            assert_eq!(profile_tree(&f.root), before);
        }
    }
}

#[test]
fn agy_profile_refuses_linked_or_invalid_config_and_keeps_foreign_settings() {
    for kind in [
        "malformed",
        "duplicate",
        "symlink",
        "hardlink",
        "parent-link",
        "marker-link",
        "root-link",
        "root-group-writable",
        "intermediate-group-writable",
        "legacy-leaf-world-writable",
        "unified-leaf-group-writable",
        "legacy-config-group-writable",
        "unified-config-world-writable",
        "marker-group-writable",
        "marker-world-writable",
    ] {
        let f = AgyProfileFixture::new();
        let legacy = f.root.join(AGY_LEGACY);
        let unified = f.root.join(AGY_UNIFIED);
        let foreign = json!({"mcpServers":{"spannercg":{
            "command":"foreign","args":[AGY_PROFILE_SECRET],"disabled":true}}});
        write_config(&unified, &foreign);
        fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        let outside = f.base.join("outside");
        fs::create_dir(&outside).unwrap();
        let outside_file = outside.join("mcp_config.json");
        write_config(&outside_file, &foreign);
        let mut root = f.root.clone();
        let mut restore_permissions = None;
        match kind {
            "malformed" => fs::write(&legacy, format!("{{ invalid {AGY_PROFILE_SECRET}")).unwrap(),
            "duplicate" => fs::write(
                &legacy,
                format!(
                    r#"{{"mcpServers":{{}},"mcpServers":{{"private":"{AGY_PROFILE_SECRET}"}}}}"#
                ),
            )
            .unwrap(),
            "symlink" => symlink(&outside_file, &legacy).unwrap(),
            "hardlink" => fs::hard_link(&outside_file, &legacy).unwrap(),
            "parent-link" => {
                let parent = legacy.parent().unwrap();
                fs::remove_dir(parent).unwrap();
                symlink(&outside, parent).unwrap();
            }
            "marker-link" => symlink(&outside_file, f.root.join(AGY_MARKER)).unwrap(),
            "root-link" => {
                root = f.base.join("profile-alias");
                symlink(&f.root, &root).unwrap();
            }
            "root-group-writable"
            | "intermediate-group-writable"
            | "legacy-leaf-world-writable"
            | "unified-leaf-group-writable"
            | "legacy-config-group-writable"
            | "unified-config-world-writable"
            | "marker-group-writable"
            | "marker-world-writable" => {
                let path = match kind {
                    "root-group-writable" => f.root.clone(),
                    "intermediate-group-writable" => f.root.join(".gemini"),
                    "legacy-leaf-world-writable" => legacy.parent().unwrap().to_path_buf(),
                    "unified-leaf-group-writable" => unified.parent().unwrap().to_path_buf(),
                    "legacy-config-group-writable" => {
                        write_config(&legacy, &foreign);
                        legacy.clone()
                    }
                    "unified-config-world-writable" => unified.clone(),
                    "marker-group-writable" | "marker-world-writable" => {
                        let marker = f.root.join(AGY_MARKER);
                        fs::write(&marker, AGY_PROFILE_SECRET).unwrap();
                        marker
                    }
                    _ => unreachable!(),
                };
                let original = fs::metadata(&path).unwrap().permissions();
                let writable = if matches!(
                    kind,
                    "legacy-leaf-world-writable"
                        | "unified-config-world-writable"
                        | "marker-world-writable"
                ) {
                    0o002
                } else {
                    0o020
                };
                fs::set_permissions(&path, fs::Permissions::from_mode(original.mode() | writable))
                    .unwrap();
                restore_permissions = Some((path, original));
            }
            _ => unreachable!(),
        }
        let before = profile_tree(&f.root);
        let outside_before = profile_tree(&outside);
        for operation in ["install", "uninstall"] {
            let applies: &[bool] = if restore_permissions.is_some() {
                &[false, true]
            } else {
                &[true]
            };
            for &apply in applies {
                let denied = f.report_at(&root, operation, apply, "blocked");
                assert!(denied["locations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|l| l["written"] == false));
                assert_eq!(profile_tree(&f.root), before, "{kind}");
                assert_eq!(profile_tree(&outside), outside_before, "{kind}");
                assert_eq!(read_config(&unified), foreign, "{kind}");
            }
        }
        if let Some((path, original)) = restore_permissions {
            fs::set_permissions(path, original).unwrap();
        }
    }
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
