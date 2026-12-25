#![cfg(unix)]
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};
use tempfile::tempdir;
const BIN: &str = env!("CARGO_BIN_EXE_codeweave");
fn run(db: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .arg("--db")
        .arg(db)
        .args(args)
        .env_remove("SPANNERCG_REPO")
        .output()
        .unwrap()
}
fn go(db: &Path, args: &[&str]) -> Value {
    let o = run(db, args);
    assert!(
        o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout).unwrap()
}
fn fail(db: &Path, args: &[&str]) {
    let o = run(db, args);
    assert!(
        !o.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&o.stdout)
    );
}
#[test]
fn config_dry_run_atomic_idempotent_roundtrip_and_collisions() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempdir().unwrap();
    let db = d.path().join("graph");
    let target = d.path().canonicalize().unwrap().join("mcp.json");
    let p = target.to_str().unwrap();
    let original =
        r#"{"mcpServers":{"other":{"x":true}},"untouched":[123456789012345678901234567890]}"#;
    fs::write(&target, original).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(
        go(&db, &["install", "--client", "pi", "--target", p])["written"],
        false
    );
    assert_eq!(fs::read_to_string(&target).unwrap(), original);
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
    let add = ["install", "--client", "pi", "--target", p, "--apply"];
    let del = ["uninstall", "--client", "pi", "--target", p, "--apply"];
    assert_eq!(go(&db, &add)["written"], true);
    assert_eq!(go(&db, &add)["written"], false);
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    let after = fs::read_to_string(&target).unwrap();
    assert!(after.contains("123456789012345678901234567890"));
    let v: Value = serde_json::from_str(&after).unwrap();
    assert_eq!(
        v["mcpServers"]["codeweave"]["args"],
        json!(["--db", db, "serve", "--mcp"])
    );
    assert_eq!(v["mcpServers"]["other"]["x"], true);
    assert_eq!(go(&db, &del)["written"], true);
    assert_eq!(go(&db, &del)["written"], false);
    assert!(!fs::read_to_string(&target).unwrap().contains("codeweave"));
    for bad in [
        r#"{"mcpServers":{"codeweave":{"command":"other","args":[]}}}"#,
        r#"{"mcpServers":{},"mcpServers":{}}"#,
        r#"{"mcpServers":3}"#,
        "not json",
    ] {
        fs::write(&target, bad).unwrap();
        fail(&db, &add);
        fail(&db, &del);
        assert_eq!(fs::read_to_string(&target).unwrap(), bad);
    }
    fs::remove_file(&target).unwrap();
    let unrelated = d.path().join("real.json");
    fs::write(&unrelated, "{}").unwrap();
    std::os::unix::fs::symlink(&unrelated, &target).unwrap();
    fail(&db, &add);
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "{}");
}
#[test]
fn codex_toml_comments_survive_and_modified_entries_not_removed() {
    let d = tempdir().unwrap();
    let db = d.path().join("graph");
    let target = d.path().canonicalize().unwrap().join("config.toml");
    let p = target.to_str().unwrap();
    let original = "# retain top comment\n[model]\nname = 'other'  # retain inline comment\n";
    fs::write(&target, original).unwrap();
    let add = ["install", "--client", "codex", "--target", p, "--apply"];
    let del = ["uninstall", "--client", "codex", "--target", p, "--apply"];
    go(&db, &add);
    let good = fs::read_to_string(&target).unwrap();
    assert!(good.contains("retain inline comment"));
    fs::write(&target, format!("{good}\nentitlement=true\n")).unwrap();
    fail(&db, &del);
    fs::write(&target, good).unwrap();
    go(&db, &del);
    assert_eq!(fs::read_to_string(target).unwrap(), original);
}
fn git(root: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=CodeweaveFixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
            // These disposable fixtures exercise Git object/worktree semantics,
            // not repository maintenance. Keep fixture subprocesses synchronous.
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.autoDetach=false",
            "-c",
            "gc.autoDetach=false",
        ])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap().trim().into()
}
#[test]
fn immutable_commit_uses_git_object_bytes_dirty_is_never_an_immutable_pin() {
    let d = tempdir().unwrap();
    let root = d.path().join("git");
    fs::create_dir(&root).unwrap();
    let p = root.to_str().unwrap();
    let db = d.path().join("graph");
    git(&root, &["init", "-q"]);
    fs::write(root.join("a.py"), "def committed(): pass\n").unwrap();
    std::os::unix::fs::symlink("/not/a/source", root.join("link.py")).unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "fixture"]);
    let commit = git(&root, &["rev-parse", "HEAD"]);
    let clean = go(&db, &["--repo", "sample", "index", p]);
    assert_eq!(clean["provenance"]["gitState"], "observedClean");
    assert_eq!(clean["provenance"]["immutable"], false);
    fs::write(root.join("a.py"), "def dirty_only(): pass\n").unwrap();
    let dirty = go(&db, &["--repo", "sample", "sync", p]);
    assert_eq!(dirty["provenance"]["gitState"], "observedDirty");
    let r = go(
        &db,
        &[
            "--repo",
            "sample",
            "index-commit",
            p,
            "--commit",
            &commit,
            "--store-source",
        ],
    );
    assert_eq!(r["files"], 1);
    assert_eq!(r["provenance"]["immutable"], true);
    assert_eq!(go(&db, &["status"])["provenance"]["commit"], commit);
    assert_eq!(go(&db, &["query", "dirty_only"])["nodes"], json!([]));
    assert_eq!(
        go(&db, &["query", "committed"])["nodes"][0]["name"],
        "committed"
    );
    fail(
        &db,
        &["--repo", "sample", "index-commit", p, "--commit", "HEAD"],
    );
    let blob = git(&root, &["rev-parse", "HEAD:a.py"]);
    fail(
        &db,
        &["--repo", "sample", "index-commit", p, "--commit", &blob],
    );
    assert_eq!(go(&db, &["status"])["revision"], r["revision"]);
    git(&root, &["config", "filter.skip.clean", "not-invoked"]);
    assert_eq!(
        go(&db, &["--repo", "sample", "sync", p])["provenance"]["gitState"],
        "unavailable"
    );
}
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn condition(mut f: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(12);
    while Instant::now() < until {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(40))
    }
    panic!("timed out waiting for observed state")
}
fn start(db: &Path, cmd: &[&str]) -> Process {
    Process(
        Command::new(BIN)
            .arg("--db")
            .arg(db)
            .args(cmd)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}
fn contains(db: &Path, name: &str) -> bool {
    let o = run(db, &["query", name]);
    o.status.success()
        && serde_json::from_slice::<Value>(&o.stdout).unwrap()["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["name"] == name)
}
fn term(p: &mut Process) {
    let kill = Command::new("kill")
        .args(["-TERM", &p.0.id().to_string()])
        .status()
        .unwrap();
    assert!(kill.success());
    let mut done = false;
    condition(|| {
        if let Some(s) = p.0.try_wait().unwrap() {
            assert!(s.success());
            done = true;
        }
        done
    });
}
#[test]
fn daemon_single_writer_real_events_failure_graceful_stop_and_restart() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempdir().unwrap();
    let root = d.path().join("checkout");
    fs::create_dir(&root).unwrap();
    let db = d.path().join("graph");
    let token = d.path().join("token");
    fs::write(&token, "12345678901234567890123456789012").unwrap();
    fs::set_permissions(&token, fs::Permissions::from_mode(0o600)).unwrap();
    let f = root.join("a.py");
    fs::write(&f, "def first(): pass\n").unwrap();
    let p = root.to_str().unwrap();
    let args = [
        "--repo",
        "sample",
        "daemon",
        p,
        "--debounce-ms",
        "25",
        "--reconcile-secs",
        "30",
        "--listen",
        "127.0.0.1:0",
        "--token-file",
        token.to_str().unwrap(),
    ];
    let mut child = start(&db, &args);
    condition(|| contains(&db, "first"));
    assert_eq!(go(&db, &["writer-status"])["writerActive"], true);
    fail(&db, &args);
    fail(&db, &["--repo", "sample", "sync", p]);
    fail(&db, &["setup"]);
    fail(&db, &["drop-repo", "sample", "--yes"]);
    let b = root.join("b.py");
    fs::write(&b, "def added(): pass\n").unwrap();
    condition(|| contains(&db, "added"));
    fs::write(&f, "def renamed(): pass\n").unwrap();
    condition(|| contains(&db, "renamed") && !contains(&db, "first"));
    let prev = go(&db, &["status"])["revision"].clone();
    fs::write(root.join("spannercg.json"), "{broken").unwrap();
    fs::remove_file(&b).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(go(&db, &["status"])["revision"], prev);
    assert!(contains(&db, "added"));
    fs::remove_file(root.join("spannercg.json")).unwrap();
    condition(|| !contains(&db, "added"));
    let saved = d.path().join("original-checkout");
    fs::rename(&root, &saved).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(root.join("stranger.py"), "def outside_identity(): pass\n").unwrap();
    // Renaming the watched root itself emits a native event on Linux; the periodic tick
    // provides the same protection on backends that don't deliver this event.
    std::thread::sleep(Duration::from_millis(250));
    assert!(contains(&db, "renamed"));
    assert!(!contains(&db, "outside_identity"));
    fs::remove_dir_all(&root).unwrap();
    fs::rename(saved, &root).unwrap();
    term(&mut child);
    assert_eq!(go(&db, &["writer-status"])["writerActive"], false);
    fs::write(&f, "def offline(): pass\n").unwrap();
    assert!(!contains(&db, "offline"));
    let mut recovery = start(&db, &args);
    condition(|| contains(&db, "offline"));
    recovery.0.kill().unwrap();
    recovery.0.wait().unwrap();
    assert_eq!(go(&db, &["writer-status"])["writerActive"], false);
    go(&db, &["--repo", "sample", "sync", p]);
}

#[test]
fn linked_worktree_git_commit_works_but_an_unverified_gitdir_pointer_is_rejected() {
    let d = tempdir().unwrap();
    let src = d.path().join("original");
    fs::create_dir(&src).unwrap();
    git(&src, &["init", "-q"]);
    fs::write(src.join("a.py"), "def shared(): pass\n").unwrap();
    git(&src, &["add", "."]);
    git(&src, &["commit", "-qm", "fixture"]);
    let head = git(&src, &["rev-parse", "HEAD"]);
    let linked = d.path().join("linked");
    git(&src, &["worktree", "add", "-q", linked.to_str().unwrap()]);
    let db = d.path().join("db");
    let v = go(
        &db,
        &[
            "--repo",
            "sample",
            "index-commit",
            linked.to_str().unwrap(),
            "--commit",
            &head,
        ],
    );
    assert_eq!(v["provenance"]["immutable"], true);
    let bogus = d.path().join("bogus");
    fs::create_dir(&bogus).unwrap();
    fs::copy(linked.join(".git"), bogus.join(".git")).unwrap();
    fail(
        &db,
        &[
            "--repo",
            "sample",
            "index-commit",
            bogus.to_str().unwrap(),
            "--commit",
            &head,
        ],
    );
}

#[test]
fn watcher_restarts_with_bad_config_preserves_snapshot_then_recovers_and_honors_sigint() {
    let t = tempdir().unwrap();
    let p = t.path().join("checkout");
    fs::create_dir(&p).unwrap();
    let db = t.path().join("graph");
    let src = p.join("main.py");
    let cfg = p.join("spannercg.json");
    let log = t.path().join("watch.log");
    fs::write(&src, "def previous(): pass\n").unwrap();
    go(&db, &["--repo", "sample", "index", p.to_str().unwrap()]);
    fs::write(&cfg, "{not-json").unwrap();
    fs::write(&src, "def recovered(): pass\n").unwrap();
    let mut child = Process(
        Command::new(BIN)
            .arg("--db")
            .arg(&db)
            .args([
                "--repo",
                "sample",
                "watch",
                p.to_str().unwrap(),
                "--debounce-ms",
                "25",
                "--reconcile-secs",
                "1",
            ])
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
    );
    condition(|| {
        fs::read_to_string(&log)
            .is_ok_and(|s| s.contains("initial sync failed; retaining last snapshot"))
    });
    assert!(contains(&db, "previous"));
    assert!(!contains(&db, "recovered"));
    assert_eq!(go(&db, &["writer-status"])["writerActive"], true);
    fs::write(&cfg, "{}").unwrap();
    condition(|| contains(&db, "recovered"));
    assert!(!contains(&db, "previous"));
    let ok = Command::new("kill")
        .args(["-INT", &child.0.id().to_string()])
        .status()
        .unwrap();
    assert!(ok.success());
    condition(|| child.0.try_wait().unwrap().is_some_and(|s| s.success()));
    assert_eq!(go(&db, &["writer-status"])["writerActive"], false);
    assert!(fs::read_to_string(log).unwrap().contains("watch stopped"));
}

#[test]
fn project_config_refuses_bad_types_alias_and_private_values_without_opening_archive() {
    use std::os::unix::fs::symlink;
    let d = tempdir().unwrap();
    let root = d.path().canonicalize().unwrap().join("repo");
    fs::create_dir(&root).unwrap();
    let db = d.path().join("must-not-exist");
    let path = root.join("spannercg.json");
    let r = root.to_str().unwrap();
    for raw in [
        r#""DO-NOT-PRINT""#,
        r#"{"includeIgnored":"DO-NOT-PRINT"}"#,
        r#"{"includeIgnored":[],"includeIgnored":["DO-NOT-PRINT"]}"#,
        r#"{"extensions":{".x":"DO-NOT-PRINT",".x":"other"}}"#,
    ] {
        fs::write(&path, raw).unwrap();
        let out = run(
            &db,
            &["project-config", r, "--add", "packages/child", "--apply"],
        );
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("DO-NOT-PRINT"));
        assert!(out.stdout.is_empty());
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        assert!(!db.exists() && !root.join("spannercg.json.codeweave.lock").exists());
    }
    fs::remove_file(&path).unwrap();
    let link = root.with_file_name("link");
    symlink(&root, &link).unwrap();
    fail(
        &db,
        &[
            "project-config",
            link.to_str().unwrap(),
            "--add",
            "packages/app",
            "--apply",
        ],
    );
    assert!(!path.exists());
    let preview = go(
        &db,
        &[
            "project-config",
            r,
            "--add",
            "packages/app",
            "--add",
            "packages/app/",
        ],
    );
    assert_eq!(preview["includeIgnored"], json!(["packages/app/"]));
    assert_eq!(preview["added"], 1);
    assert_eq!(preview["written"], false);
    assert!(!path.exists());
}

#[path = "lifecycle/git_hook_binding.rs"]
mod git_hook_binding;
