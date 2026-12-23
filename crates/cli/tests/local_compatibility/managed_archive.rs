//! Only writer processes in an explicitly disposable checkout are run here.
use super::{fs, symlink, Command, Output, Path};
use std::os::unix::fs::MetadataExt;

fn cli(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codeweave"))
        .current_dir(cwd)
        .env_remove("SPANNERCG_DB")
        .env_remove("SPANNERCG_REPO")
        .args(args)
        .output()
        .unwrap()
}
fn good(cwd: &Path, args: &[&str]) {
    let output = cli(cwd, args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn git(cwd: &Path, args: &[&str]) -> i32 {
    Command::new("git")
        .current_dir(cwd)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .output()
        .unwrap()
        .status
        .code()
        .unwrap()
}

#[test]
fn managed_ignore_tracks_only_owned_runtime_names_and_never_heals_on_read() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("checkout");
    fs::create_dir(&root).unwrap();
    assert_eq!(git(&root, &["init", "-q"]), 0);
    good(&root, &["status"]);
    let private = root.join(".spannercg");
    let ignore = private.join(".gitignore");
    assert!(!private.exists());
    fs::write(root.join("main.py"), "def useful(): return 1\n").unwrap();
    good(&root, &["--repo", "r", "index", "."]);
    let st = fs::metadata(&ignore).unwrap();
    let text = fs::read(&ignore).unwrap();
    for n in [
        "index.sqlite3",
        "index.sqlite3-shm",
        "index.sqlite3-wal",
        "index.sqlite3-journal",
        "index.sqlite3.writer.lock",
    ] {
        assert_eq!(
            git(
                &root,
                &[
                    "check-ignore",
                    "--no-index",
                    "-q",
                    &format!(".spannercg/{n}")
                ]
            ),
            0,
            "{n}"
        );
    }
    for n in [
        "main.py",
        ".spannercg/.gitignore",
        ".spannercg/notes.md",
        ".spannercg/index.sqlite3-not-ours",
        "other/index.sqlite3",
    ] {
        assert_eq!(
            git(&root, &["check-ignore", "--no-index", "-q", n]),
            1,
            "{n}"
        );
    }
    good(&root, &["setup"]);
    assert_eq!(
        (
            fs::metadata(&ignore).unwrap().ino(),
            fs::read(&ignore).unwrap()
        ),
        (st.ino(), text)
    );
    fs::remove_file(&ignore).unwrap();
    good(&root, &["--repo", "r", "status"]);
    good(&root, &["archive-info"]);
    assert!(!ignore.exists());
    fs::write(&ignore, b"# custom\n!local-notes\n").unwrap();
    let old = (
        fs::metadata(&ignore).unwrap().ino(),
        fs::read(&ignore).unwrap(),
    );
    good(&root, &["setup"]);
    assert_eq!(
        (
            fs::metadata(&ignore).unwrap().ino(),
            fs::read(&ignore).unwrap()
        ),
        old
    );
    fs::remove_file(&ignore).unwrap();
    let external = tmp.path().join("foreign");
    fs::write(&external, b"never touched").unwrap();
    symlink(&external, &ignore).unwrap();
    good(&root, &["setup"]);
    assert!(ignore.is_symlink());
    assert_eq!(fs::read(&external).unwrap(), b"never touched");
}

#[test]
fn external_archives_refused_rules_and_unknown_archives_do_not_install_policy() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("checkout");
    let other = tmp.path().join("other");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&other).unwrap();
    let ext = other.join(".spannercg/index.sqlite3");
    good(&root, &["--db", ext.to_str().unwrap(), "setup"]);
    assert!(!other.join(".spannercg/.gitignore").exists());
    let private = root.join(".spannercg");
    let settings = root.join("spannercg.json");
    let secret = other.join("elsewhere.json");
    fs::write(&secret, b"{\"repoId\":\"not-authorized\"}").unwrap();
    symlink(&secret, &settings).unwrap();
    assert!(!cli(&root, &["--repo", "r", "index", "."]).status.success());
    assert!(!cli(&root, &["setup"]).status.success());
    assert!(!private.exists() && fs::read(&secret).unwrap() == b"{\"repoId\":\"not-authorized\"}");
    fs::remove_file(&settings).unwrap();
    symlink(&other, &private).unwrap();
    assert!(!cli(&root, &["setup"]).status.success());
    assert!(!other.join("index.sqlite3").exists() && !other.join(".gitignore").exists());
    fs::remove_file(&private).unwrap();
    fs::create_dir(&private).unwrap();
    let bad = private.join("index.sqlite3");
    fs::write(&bad, b"foreign archive (not SQLite)").unwrap();
    assert!(!cli(&root, &["setup"]).status.success());
    assert_eq!(fs::read(&bad).unwrap(), b"foreign archive (not SQLite)");
    assert!(!private.join(".gitignore").exists());
}
