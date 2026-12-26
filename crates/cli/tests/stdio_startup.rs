//! Real child-process controls for initial stdio admission on supported hosts.
#![cfg(unix)]

use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: &str = "SPANNERCG_STARTUP_HANDSHAKE_TIMEOUT_MS";
const EXIT_LIMIT: Duration = Duration::from_secs(8);

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
impl Process {
    fn spawn(command: &mut Command) -> Self {
        Self(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        )
    }

    fn wait(&mut self) -> ExitStatus {
        let deadline = Instant::now() + EXIT_LIMIT;
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "stdio child did not exit");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn output(&mut self) -> (String, String) {
        let mut stdout = String::new();
        let mut stderr = String::new();
        self.0
            .stdout
            .take()
            .unwrap()
            .read_to_string(&mut stdout)
            .unwrap();
        self.0
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        (stdout, stderr)
    }
}

fn command_at(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codeweave"));
    for (key, _) in std::env::vars_os() {
        if ["SPANNERCG_", "CODEWEAVE_", "GOOGLE_", "CLOUDSDK_", "GIT_"]
            .iter()
            .any(|prefix| key.to_string_lossy().starts_with(prefix))
        {
            command.env_remove(key);
        }
    }
    command
        .current_dir(root)
        .env("HOME", root)
        .env("XDG_CONFIG_HOME", root)
        .env("XDG_CACHE_HOME", root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    command
}

fn command(db: &Path) -> Command {
    let mut command = command_at(db.parent().unwrap());
    command.arg("--db").arg(db);
    command
}

#[test]
fn explicit_checkout_source_refuses_missing_selection_or_conflicting_profiles_before_stdio() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("absent.sqlite");
    let root = d.path().to_str().unwrap();
    let cases: &[(&[&str], bool, bool, &str)] = &[
        (&["--project-root", root], true, true, "--mcp"),
        (&["--mcp"], true, true, "--project-root"),
        (&["--project-root", root, "--mcp"], false, true, "requires explicit --db and --repo"),
        (&["--project-root", root, "--mcp"], true, false, "requires explicit --db and --repo"),
        (&["--project-root", root, "--mcp", "--source-freshness"], true, true, "cannot be used with"),
        (&["--project-root", root, "--mcp", "--local-navigation"], true, true, "cannot be used with"),
        (&["--project-root", root, "--mcp", "--worktree-start", root], true, true, "cannot be used with"),
        (&["--project-root", root, "--mcp"], true, true, "requires an existing archive"),
    ];
    for &(flags, explicit_db, explicit_repo, expected) in cases {
        let mut cmd = command_at(d.path());
        if explicit_db {
            cmd.arg("--db").arg(&db);
        }
        if explicit_repo {
            cmd.args(["--repo", "fresh"]);
        }
        let mut child = Process::spawn(
            cmd.args(["serve", "--checkout-source"]).args(flags).env(TIMEOUT, "60")
        );
        let _writer = child.0.stdin.take().unwrap();
        assert!(!child.wait().success(), "{flags:?}");
        let (stdout, stderr) = child.output();
        assert!(stdout.is_empty() && stderr.contains(expected), "{flags:?}: {stderr}");
        assert!(!stderr.contains("No MCP traffic since startup"));
        assert!(!db.exists() && !d.path().join(".spannercg/index.sqlite3").exists());
    }
}

#[test]
fn checkout_task_context_grant_requires_fixed_local_selection_before_stdio() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("absent.sqlite");
    let root = d.path().to_str().unwrap();
    let cases: &[(&[&str], bool, bool, &str)] = &[
        (&["--project-root", root], true, true, "--mcp"),
        (&["--mcp"], true, true, "--project-root"),
        (&["--project-root", root, "--mcp"], false, true, "requires explicit --db and --repo"),
        (&["--project-root", root, "--mcp"], true, false, "requires explicit --db and --repo"),
        (&["--project-root", root, "--mcp", "--local-navigation"], true, true, "cannot be used with"),
        (&["--project-root", root, "--mcp", "--worktree-start", root], true, true, "cannot be used with"),
        (&["--project-root", root, "--mcp"], true, true, "requires an existing archive"),
    ];
    for &(flags, explicit_db, explicit_repo, expected) in cases {
        let mut cmd = command_at(d.path());
        if explicit_db { cmd.arg("--db").arg(&db); }
        if explicit_repo { cmd.args(["--repo", "fresh"]); }
        let mut child = Process::spawn(cmd.args(["serve", "--checkout-task-context"]).args(flags).env(TIMEOUT, "60"));
        let _writer = child.0.stdin.take().unwrap();
        assert!(!child.wait().success(), "{flags:?}");
        let (stdout, stderr) = child.output();
        assert!(stdout.is_empty() && stderr.contains(expected), "{flags:?}: {stderr}");
        assert!(!stderr.contains("No MCP traffic since startup"));
        assert!(!db.exists() && !d.path().join(".spannercg/index.sqlite3").exists());
    }
}

#[test]
fn idle_stdio_exits_cleanly_without_a_database() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("absent.sqlite");
    let started = Instant::now();
    let mut child = Process::spawn(command(&db).arg("serve").env(TIMEOUT, "60"));
    // Keep the write end open until after exit: this is not an EOF test.
    let _writer = child.0.stdin.take().unwrap();
    assert!(child.wait().success());
    assert!(started.elapsed() >= Duration::from_millis(60));
    let (stdout, stderr) = child.output();
    assert!(stdout.is_empty());
    assert!(stderr.contains("No MCP traffic since startup"));
    assert!(!db.exists());
    for invalid in ["1e3", "86400001", ""] {
        let mut child = Process::spawn(command(&db).arg("serve").env(TIMEOUT, invalid));
        let _writer = child.0.stdin.take().unwrap();
        assert!(!child.wait().success());
        let (stdout, stderr) = child.output();
        assert!(stdout.is_empty() && stderr.contains("stdio startup timeout"));
        assert!(!db.exists());
    }
}

#[test]
fn one_byte_admits_without_consuming_or_enforcing_handshake_deadline() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("absent.sqlite");
    let mut child = Process::spawn(command(&db).arg("serve").env(TIMEOUT, "500"));
    let mut input = child.0.stdin.take().unwrap();
    let stdout = child.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let output = thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let init = json!({"jsonrpc":"2.0","id":11,"method":"initialize","params":{"clientInfo":{"name":"fixture","version":"1"},"capabilities":{},"protocolVersion":"2025-06-18"}}).to_string();
    input.write_all(&init.as_bytes()[..1]).unwrap();
    input.flush().unwrap();
    thread::sleep(Duration::from_millis(750));
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "one byte is readiness, not a handshake deadline"
    );
    input.write_all(&init.as_bytes()[1..]).unwrap();
    input.write_all(b"\n").unwrap();
    input.flush().unwrap();
    let response: Value =
        serde_json::from_str(&rx.recv_timeout(EXIT_LIMIT).unwrap().unwrap()).unwrap();
    assert_eq!(response["id"], 11);
    assert!(response["result"].is_object());
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","method":"notifications/initialized"})
    )
    .unwrap();
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":12,"method":"tools/list"})
    )
    .unwrap();
    input.flush().unwrap();
    let response: Value =
        serde_json::from_str(&rx.recv_timeout(EXIT_LIMIT).unwrap().unwrap()).unwrap();
    assert_eq!(response["id"], 12);
    assert_eq!(response["result"]["tools"].as_array().unwrap().len(), 1);
    drop(input);
    assert!(child.wait().success());
    output.join().unwrap();
    assert!(!db.exists());
}

#[test]
fn zero_disables_idle_guard_and_eof_reaches_the_sdk() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("absent.sqlite");
    let mut child = Process::spawn(command(&db).arg("serve").env(TIMEOUT, "0"));
    let input = child.0.stdin.take().unwrap();
    thread::sleep(Duration::from_millis(100));
    assert!(child.0.try_wait().unwrap().is_none());
    drop(input);
    let disabled = child.wait();
    let (_, disabled_stderr) = child.output();
    let mut child = Process::spawn(command(&db).arg("serve").env(TIMEOUT, "1000"));
    drop(child.0.stdin.take().unwrap());
    let enabled = child.wait();
    let (_, enabled_stderr) = child.output();
    assert_eq!(enabled.code(), disabled.code());
    assert_eq!(enabled_stderr, disabled_stderr);
    assert!(!enabled_stderr.contains("No MCP traffic since startup"));
    assert!(!db.exists());
}

#[test]
fn bridge_validates_then_waits_without_contacting_remote() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("absent.sqlite");
    let token = d.path().join("token");
    fs::write(&token, "a".repeat(32)).unwrap();
    fs::set_permissions(&token, fs::Permissions::from_mode(0o600)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let mut child = Process::spawn(
        command(&db)
            .args(["connect", "--url", &url, "--token-file"])
            .arg(&token)
            .env(TIMEOUT, "60"),
    );
    let _writer = child.0.stdin.take().unwrap();
    assert!(child.wait().success());
    let (stdout, stderr) = child.output();
    assert!(stdout.is_empty() && stderr.contains("No MCP traffic since startup"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let mut child = Process::spawn(
        command(&db)
            .args(["connect", "--url", &url, "--token-file"])
            .arg(d.path().join("missing"))
            .env(TIMEOUT, "60"),
    );
    let _writer = child.0.stdin.take().unwrap();
    assert!(!child.wait().success());
    let (stdout, stderr) = child.output();
    assert!(stdout.is_empty() && !stderr.contains("No MCP traffic since startup"));
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(!db.exists());
}
