//! Local-only compatibility: real CLI + regular files + retained SQLite state.
#![cfg(unix)]
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use tempfile::{tempdir, TempDir};
struct Local {
    t: TempDir,
    root: PathBuf,
    db: PathBuf,
}
impl Local {
    fn new() -> Self {
        let t = tempdir().unwrap();
        let root = t.path().join("repo");
        fs::create_dir(&root).unwrap();
        let db = t.path().join("db");
        fs::write(
            root.join("lib.rs"),
            "pub fn loadHTTPConnection() { /* private body stays out of hook */ }\n",
        )
        .unwrap();
        Self { t, root, db }
    }
    fn root(&self) -> &str {
        self.root.to_str().unwrap()
    }
    fn cmd(&self, a: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeweave"));
        cmd.arg("--db")
            .arg(&self.db)
            .args(a)
            .current_dir(self.t.path())
            .env_remove("SPANNERCG_REPO");
        cmd
    }
    fn checked(&self, a: &[&str]) -> Value {
        let o = self.cmd(a).output().unwrap();
        assert!(
            o.status.success(),
            "{a:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn fails(&self, a: &[&str], why: &str) {
        let o = self.cmd(a).output().unwrap();
        assert!(!o.status.success(), "{a:?}");
        assert!(
            String::from_utf8_lossy(&o.stderr).contains(why),
            "{a:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
    fn hook(&self, repo: Option<&str>, bytes: &[u8]) -> Output {
        let a = repo.map_or(vec!["prompt-hook"], |r| vec!["--repo", r, "prompt-hook"]);
        let mut p = self
            .cmd(&a)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = p.stdin.take().unwrap().write_all(bytes);
        let o = p.wait_with_output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        o
    }
    fn config(&self) -> PathBuf {
        self.root.join("spannercg.json")
    }
}
fn read(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
#[test]
fn writing_census_changes_only_recommended_excludes_and_never_opens_database() {
    let f = Local::new();
    fs::create_dir(f.root.join("fixtures")).unwrap();
    fs::write(f.root.join("fixtures/case.rs"), "fn sample(){}").unwrap();
    let config = f.config();
    let initial = r#"{"repoId":"app","exclude":["assets/"],"unknown":{"number":123456789012345678901234567890}}"#;
    fs::write(&config, initial).unwrap();
    let preview = f.checked(&["census", f.root()]);
    assert_eq!(preview["newExcludes"], json!(["**/fixtures/"]));
    assert_eq!(preview["mode"], "dryRun");
    assert_eq!(fs::read_to_string(&config).unwrap(), initial);
    let r = f.checked(&["census", f.root(), "--write"]);
    assert_eq!(r["written"], true);
    let v = read(&config);
    assert_eq!(v["exclude"], json!(["assets/", "**/fixtures/"]));
    assert!(fs::read_to_string(&config)
        .unwrap()
        .contains("123456789012345678901234567890"));
    assert_eq!(v["repoId"], "app");
    let r = f.checked(&["census", f.root(), "--yes"]);
    assert_eq!(r["written"], false);
    assert_eq!(r["totalFixture"], 0);
    assert!(!f.db.exists());
    let other = f.t.path().join("untouched.json");
    fs::write(&other, initial).unwrap();
    fs::remove_file(&config).unwrap();
    symlink(&other, &config).unwrap();
    assert!(!f
        .cmd(&["census", f.root(), "--yes"])
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read_to_string(other).unwrap(), initial);
}
#[test]
fn uninit_requires_exact_mapping_while_database_config_and_hooks_survive() {
    let f = Local::new();
    let c = f.config();
    fs::write(&c, r#"{"repoId":"app","exclude":["keep"],"owner":"team"}"#).unwrap();
    f.checked(&["index", f.root()]);
    let h = f.root.join(".git/hooks");
    fs::create_dir_all(&h).unwrap();
    fs::write(h.join("custom"), "keep").unwrap();
    f.fails(&["uninit", f.root(), "--force"], "requires --repo");
    f.fails(
        &["--repo", "wrong", "uninit", f.root(), "--apply"],
        "repoId differs",
    );
    let v = f.checked(&["--repo", "app", "uninit", f.root()]);
    assert_eq!(v["changeNeeded"], true);
    assert_eq!(v["written"], false);
    assert_eq!(read(&c)["repoId"], "app");
    f.checked(&["--repo", "app", "uninit", f.root(), "--force"]);
    assert_eq!(read(&c), json!({"exclude":["keep"],"owner":"team"}));
    assert_eq!(
        f.checked(&["--repo", "app", "status"])["counts"]["files"],
        1
    );
    assert_eq!(fs::read_to_string(h.join("custom")).unwrap(), "keep");
    assert_eq!(
        f.checked(&["--repo", "app", "uninit", f.root(), "--apply"])["changeNeeded"],
        false
    );
    f.fails(&["index", f.root()], "requires --repo");
}
#[test]
fn explicit_no_store_source_revokes_retention_but_preserves_names() {
    let f = Local::new();
    f.checked(&["--repo", "app", "index", f.root(), "--store-source"]);
    let matches = || {
        f.checked(&["--repo", "app", "code-search", "private body"])["matches"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(matches(), 1);
    f.fails(
        &[
            "--repo",
            "app",
            "sync",
            f.root(),
            "--store-source",
            "--no-store-source",
        ],
        "cannot be used with",
    );
    assert_eq!(matches(), 1);
    f.checked(&["--repo", "app", "sync", f.root(), "--no-store-source"]);
    assert_eq!(matches(), 0);
    assert_eq!(
        f.checked(&["--repo", "app", "query", "loadHTTPConnection"])["nodes"][0]["name"],
        "loadHTTPConnection"
    );
}
#[test]
fn hook_injects_only_verified_indexed_names_and_never_stores_or_exports_prompt_or_source() {
    let f = Local::new();
    let words=serde_json::to_vec(&json!({"prompt":"where does loadHTTPConnection enter? sensitive prompt words","cwd":"/etc"})).unwrap();
    assert!(f.hook(None, &words).stdout.is_empty());
    assert!(!f.db.exists());
    f.checked(&["--repo", "app", "index", f.root(), "--store-source"]);
    let o = f.hook(None, &words);
    let payload: Value = serde_json::from_slice(&o.stdout).unwrap();
    let h = &payload["hookSpecificOutput"];
    assert_eq!(h["hookEventName"], "UserPromptSubmit");
    let m = h["additionalContext"].as_str().unwrap();
    assert!(m.contains("loadHTTPConnection") && m.contains("lib.rs"));
    assert!(!m.contains("private body"));
    assert!(!m.contains("sensitive prompt"));
    assert!(!m.contains("/etc"));
    assert!(o.stderr.is_empty());
    assert!(!f
        .hook(Some("app"), br#"{"prompt":"HTTP"}"#)
        .stdout
        .is_empty());
    for bytes in [
        b"bad json".as_slice(),
        br#"{"prompt":"fix this typo"}"#,
        br#"{"prompt":false}"#,
        br#"{"prompt":"loadHTTPConnection","hook_event_name":"SessionStart"}"#,
    ] {
        assert!(f.hook(None, bytes).stdout.is_empty());
    }
    let huge = serde_json::to_vec(&json!({"prompt":"loadHTTPConnection ".repeat(6000)})).unwrap();
    assert!(f.hook(None, &huge).stdout.is_empty());
    f.checked(&["--repo", "another", "index", f.root()]);
    assert!(f.hook(None, &words).stdout.is_empty());
    assert!(!f.hook(Some("app"), &words).stdout.is_empty());
    assert!(f.hook(Some("unknown"), &words).stdout.is_empty());
}
