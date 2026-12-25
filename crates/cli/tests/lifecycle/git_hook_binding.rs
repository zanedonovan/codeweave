//! Exercise the real local CLI and its actual generated hook binding in a
//! disposable checkout. No user's Git configuration or installed hook is read.
use super::BIN;
use cg_core::{Snapshot, Store};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::{tempdir, TempDir};

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    home: PathBuf,
    db: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
struct Leaf {
    bytes: Vec<u8>,
    identity: (u64, u64),
    mode: u32,
}

fn leaf(p: &Path) -> Option<Leaf> {
    match fs::symlink_metadata(p) {
        Ok(m) => {
            assert!(m.is_file() && m.nlink() == 1, "{p:?}");
            Some(Leaf {
                bytes: fs::read(p).unwrap(),
                identity: (m.dev(), m.ino()),
                mode: m.permissions().mode(),
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => panic!("{p:?}: {e}"),
    }
}

fn success(out: Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn denied(out: Output, why: &str) {
    assert!(!out.status.success());
    assert!(out.stdout.is_empty(), "refusal emitted a partial reply");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(why), "expected {why:?}: {err}");
}

impl Fixture {
    fn new() -> Self {
        let temp = tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let root = base.join("checkout");
        let home = base.join("home");
        fs::create_dir(&root).unwrap();
        fs::create_dir(&home).unwrap();
        let f = Self {
            _temp: temp,
            root,
            home,
            db: base.join("graph.sqlite"),
        };
        f.init_git(&f.root);
        f.source("original");
        f.git(&f.root, &["add", "entry.py"]);
        f.git(&f.root, &["commit", "-qm", "initial"]);
        success(
            f.cli(&f.root, "r")
                .arg("index")
                .arg(&f.root)
                .output()
                .unwrap(),
        );
        f
    }

    fn isolated(&self, exe: &str, cwd: &Path) -> Command {
        let mut c = Command::new(exe);
        c.current_dir(cwd);
        // Keep the collector's existing LLVM_PROFILE_FILE, but never inherit
        // a caller's repo selection or Git configuration.
        for (k, _) in std::env::vars_os() {
            let kstr = k.to_string_lossy();
            if kstr.starts_with("GIT_")
                || kstr.starts_with("CODEWEAVE_")
                || kstr.starts_with("SPANNERCG_")
            {
                c.env_remove(k);
            }
        }
        c.env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.home)
            .env("XDG_CACHE_HOME", self.home.join("cache"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
        c
    }

    fn git(&self, cwd: &Path, args: &[&str]) {
        let out = self
            .isolated("/usr/bin/git", cwd)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init_git(&self, root: &Path) {
        self.git(root, &["init", "-q", "-b", "main"]);
        for (k, v) in [
            ("user.name", "Codeweave Fixture"),
            ("user.email", "fixture@example.invalid"),
            ("commit.gpgsign", "false"),
            ("maintenance.auto", "false"),
            ("maintenance.autoDetach", "false"),
            ("gc.auto", "0"),
            ("gc.autoDetach", "false"),
        ] {
            self.git(root, &["config", "--local", k, v]);
        }
    }

    fn cli(&self, cwd: &Path, repo: &str) -> Command {
        let mut c = self.isolated(BIN, cwd);
        c.arg("--db").arg(&self.db).args(["--repo", repo]);
        c
    }

    fn hooks(&self, cwd: &Path, repo: &str, action: &str, args: &[&str]) -> Output {
        self.cli(cwd, repo)
            .arg("git-hooks")
            .arg(cwd)
            .args(["--action", action])
            .args(args)
            .output()
            .unwrap()
    }

    fn hook(&self, name: &str) -> PathBuf {
        self.root.join(".git/hooks").join(name)
    }

    fn lock(&self) -> PathBuf {
        self.root.join(".git/.codeweave-git-hooks.lock")
    }

    fn source(&self, name: &str) {
        fs::write(
            self.root.join("entry.py"),
            format!("def {name}():\n    return 1\n"),
        )
        .unwrap();
    }

    fn snapshot(&self) -> Snapshot {
        Store::open_read_only(&self.db)
            .unwrap()
            .snapshot("r")
            .unwrap()
            .unwrap()
    }

    fn install_commit(&self) {
        let result = success(self.hooks(
            &self.root,
            "r",
            "install",
            &["--hook", "post-commit", "--apply"],
        ));
        assert_eq!(result["changed"], json!(["post-commit"]));
        assert_eq!(result["installed"], json!(["post-commit"]));
        assert_eq!(result["written"], true);
    }

    // Consume the exact token emitted by the product's managed hook. Never
    // manufacture a token, infer another root or invoke a fixture application.
    fn binding(&self) -> String {
        let hook = fs::read_to_string(self.hook("post-commit")).unwrap();
        let (_, tail) = hook.split_once("git-hook-refresh --binding '").unwrap();
        let (token, _) = tail.split_once('\'').unwrap();
        assert!(
            !token.is_empty()
                && token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        );
        token.into()
    }

    fn refresh(&self, cwd: &Path, repo: &str, token: &str) -> Output {
        self.cli(cwd, repo)
            .args(["git-hook-refresh", "--binding", token])
            .output()
            .unwrap()
    }

    fn untouched(&self, before: &Snapshot, commit: &Option<Leaf>, lock: &Option<Leaf>) {
        assert_eq!(&self.snapshot(), before);
        assert_eq!(&leaf(&self.hook("post-commit")), commit);
        assert_eq!(&leaf(&self.lock()), lock);
        assert!(leaf(&self.hook("post-merge")).is_none());
        assert!(leaf(&self.hook("post-checkout")).is_none());
    }
}

#[test]
fn explicit_git_hook_subset_and_refused_options_never_change_local_state() {
    let f = Fixture::new();
    let before = f.snapshot();
    let lock = leaf(&f.lock());
    assert!(lock.is_none());
    let absent = success(f.hooks(&f.root, "r", "status", &[]));
    assert_eq!(absent["installed"], json!([]));
    let refused = [
        ("status", vec!["--apply"], "status is always read-only"),
        (
            "status",
            vec!["--exclude", "ignored.py"],
            "refresh profile applies only to installation",
        ),
        (
            "remove",
            vec!["--store-source", "--apply"],
            "refresh profile applies only to installation",
        ),
        (
            "install",
            vec!["--hook", "post-commit", "--hook", "post-commit", "--apply"],
            "duplicate Git hook selection",
        ),
    ];
    for (action, args, why) in &refused {
        denied(f.hooks(&f.root, "r", action, args), why);
        f.untouched(&before, &None, &lock);
    }
    f.install_commit();
    let commit = leaf(&f.hook("post-commit"));
    assert!(commit.is_some());
    let lock = leaf(&f.lock());
    let selected = success(f.hooks(
        &f.root,
        "r",
        "status",
        &["--hook", "post-merge", "--hook", "post-checkout"],
    ));
    assert_eq!(selected["installed"], json!([]));
    assert_eq!(selected["written"], false);
    let status = success(f.hooks(&f.root, "r", "status", &[]));
    assert_eq!(status["installed"], json!(["post-commit"]));
    let preview = success(f.hooks(&f.root, "r", "install", &["--hook", "post-merge"]));
    assert_eq!(preview["planned"], json!(["post-merge"]));
    assert_eq!(preview["installed"], json!([]));
    assert_eq!(preview["changed"], json!([]));
    assert_eq!(preview["written"], false);
    f.untouched(&before, &commit, &lock);
    for (action, args, why) in &refused {
        denied(f.hooks(&f.root, "r", action, args), why);
        f.untouched(&before, &commit, &lock);
    }
    let absent = success(f.hooks(
        &f.root,
        "r",
        "remove",
        &["--hook", "post-checkout", "--apply"],
    ));
    assert_eq!(absent["changed"], json!([]));
    assert_eq!(absent["written"], false);
    f.untouched(&before, &commit, &lock);
    let removed = success(f.hooks(
        &f.root,
        "r",
        "remove",
        &["--hook", "post-commit", "--apply"],
    ));
    assert_eq!(removed["changed"], json!(["post-commit"]));
    assert!(leaf(&f.hook("post-commit")).is_none());
    assert_eq!(f.snapshot(), before);
}

#[test]
fn exact_git_hook_binding_refuses_other_repo_root_and_remapped_checkout_then_recovers() {
    let f = Fixture::new();
    f.install_commit();
    let before = f.snapshot();
    let commit = leaf(&f.hook("post-commit"));
    let lock = leaf(&f.lock());
    let token = f.binding();
    denied(
        f.hooks(
            &f.root,
            "other",
            "remove",
            &["--hook", "post-commit", "--apply"],
        ),
        "installed Git hook does not match the selected checkout/archive/repository",
    );
    f.untouched(&before, &commit, &lock);
    f.source("after_authorized_refresh");
    denied(
        f.refresh(&f.root, "other", &token),
        "installed Git hook does not match the selected checkout/archive/repository",
    );
    f.untouched(&before, &commit, &lock);

    let foreign = f.root.parent().unwrap().join("foreign");
    fs::create_dir(&foreign).unwrap();
    f.init_git(&foreign);
    let copied = foreign.join(".git/hooks/post-commit");
    fs::copy(f.hook("post-commit"), &copied).unwrap();
    let other_leaf = leaf(&copied);
    denied(
        f.hooks(
            &foreign,
            "r",
            "remove",
            &["--hook", "post-commit", "--apply"],
        ),
        "installed Git hook does not match the selected checkout/archive/repository",
    );
    assert_eq!(leaf(&copied), other_leaf);
    assert!(leaf(&foreign.join(".git/.codeweave-git-hooks.lock")).is_none());
    denied(
        f.refresh(&foreign, "r", &token),
        "Git hook must run from its exact bound checkout",
    );
    f.untouched(&before, &commit, &lock);

    let config = f.root.join("spannercg.json");
    fs::write(&config, r#"{"repoId":"other"}"#).unwrap();
    denied(
        f.refresh(&f.root, "r", &token),
        "checkout config selects another repository",
    );
    f.untouched(&before, &commit, &lock);
    fs::remove_file(config).unwrap();
    let result = success(f.refresh(&f.root, "r", &token));
    assert_eq!(result["published"], true);
    let after = f.snapshot();
    assert_ne!(after.revision, before.revision);
    assert!(after
        .files
        .iter()
        .flat_map(|x| &x.nodes)
        .any(|n| n.name == "after_authorized_refresh"));
    assert!(!after
        .files
        .iter()
        .flat_map(|x| &x.nodes)
        .any(|n| n.name == "original"));
    assert_eq!(leaf(&f.hook("post-commit")), commit);
    assert_eq!(leaf(&copied), other_leaf);
}

// This is an authored SCIP wire-format fixture, not a compiler-run claim. Its
// ordinary CLI publication is the overlay guard's real governing precondition.
fn var(mut n: usize) -> Vec<u8> {
    let mut out = vec![];
    while n > 127 {
        out.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out
}
fn field(tag: usize, bytes: &[u8]) -> Vec<u8> {
    [var(tag * 8 + 2), var(bytes.len()), bytes.to_vec()].concat()
}
fn scip_entry() -> Vec<u8> {
    let occ = field(
        2,
        &[
            field(1, &[0, 4, 12]),
            field(2, b"scip-python pip local 1 module/original()."),
            vec![3 * 8, 1],
        ]
        .concat(),
    );
    field(2, &[field(1, b"entry.py"), occ, vec![6 * 8, 1]].concat())
}

#[test]
fn actual_scip_overlay_blocks_install_and_existing_hook_refresh_but_allows_removal() {
    let f = Fixture::new();
    f.install_commit();
    let token = f.binding();
    let commit = leaf(&f.hook("post-commit"));
    let lock = leaf(&f.lock());
    let artifact = f.root.parent().unwrap().join("authored.scip");
    fs::write(&artifact, scip_entry()).unwrap();
    let report = success(
        f.cli(&f.root, "r")
            .arg("index")
            .arg(&f.root)
            .arg("--scip")
            .arg(&artifact)
            .output()
            .unwrap(),
    );
    assert_eq!(report["scip"]["coveredFiles"], 1);
    let protected = f.snapshot();
    assert!(protected.revision.starts_with("cg1-scip:"));
    f.source("not_authorized_without_explicit_overlay_sync");
    let why = "Git hooks cannot refresh a compiler-overlay snapshot; use explicit sync";
    denied(
        f.hooks(
            &f.root,
            "r",
            "install",
            &["--hook", "post-merge", "--apply"],
        ),
        why,
    );
    f.untouched(&protected, &commit, &lock);
    denied(f.refresh(&f.root, "r", &token), why);
    f.untouched(&protected, &commit, &lock);
    let removed = success(f.hooks(
        &f.root,
        "r",
        "remove",
        &["--hook", "post-commit", "--apply"],
    ));
    assert_eq!(removed["changed"], json!(["post-commit"]));
    assert!(leaf(&f.hook("post-commit")).is_none());
    assert_eq!(f.snapshot(), protected);
}

// Managed hooks deliberately clear ambient environment, including the
// collector's LLVM_PROFILE_FILE. Real instrumented child processes can then
// emit default raw profiles in their actual Git working tree. Preserve those
// exact generated leaves in the existing collector directory before asking
// Git to remove a worktree normally. Never ignore arbitrary untracked files.
fn capture_hook_profiles(f: &Fixture, root: &Path, event: &str) {
    if let Some(pattern) = std::env::var_os("LLVM_PROFILE_FILE").map(PathBuf::from) {
        capture_hook_profiles_at(f, root, event, &pattern);
    }
}

fn capture_hook_profiles_at(f: &Fixture, root: &Path, event: &str, pattern: &Path) {
    use std::io::{Read, Write};

    if !pattern.is_absolute()
        || pattern.file_name().and_then(|n| n.to_str()) != Some("%m-%p.profraw")
    {
        return;
    }
    let parent = pattern.parent().unwrap();
    let Ok(profiles) = parent.canonicalize() else {
        return;
    };
    if profiles != parent || !profiles.is_dir() {
        return;
    }
    let fixture = f
        .root
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    let mut count = 0;
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(parts) = name
            .strip_prefix("default_")
            .and_then(|s| s.strip_suffix(".profraw"))
        else {
            continue;
        };
        let fields = parts.split('_').collect::<Vec<_>>();
        if fields.len() != 3
            || !fields
                .iter()
                .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        count += 1;
        assert!(count <= 16, "unexpected profile count");
        let path = entry.path();
        let m = path.symlink_metadata().unwrap();
        const CAP: u64 = 16 * 1024 * 1024;
        assert!(m.is_file() && m.nlink() == 1 && (1..=CAP).contains(&m.len()));
        let mut input = fs::File::open(&path).unwrap();
        let opened = input.metadata().unwrap();
        assert_eq!((opened.dev(), opened.ino()), (m.dev(), m.ino()));
        let mut bytes = Vec::new();
        (&mut input).take(CAP + 1).read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes.len() as u64, m.len());
        let target = profiles.join(format!("hook-{fixture}-{event}-{name}"));
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .unwrap();
        output.write_all(&bytes).unwrap();
        output.sync_all().unwrap();
        drop(output);
        assert_eq!(fs::read(&target).unwrap(), bytes);
        let current = path.symlink_metadata().unwrap();
        assert_eq!(
            (current.dev(), current.ino(), current.nlink(), current.len()),
            (m.dev(), m.ino(), 1, m.len())
        );
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn git_hook_profile_capture_preserves_selected_leaf_and_leaves_decoys_visible_to_git() {
    // These are authored copy/selection fixture bytes, not real LLVM profiles.
    // The actual instrumented hook event test exercises generated profiles.
    let f = Fixture::new();
    let profiles = f.root.parent().unwrap().join("collector");
    fs::create_dir(&profiles).unwrap();
    let owned = f.root.join("default_123_0_1.profraw");
    let decoy = f.root.join("default_123_0_notpid.profraw");
    fs::write(&owned, b"authored profile fixture").unwrap();
    fs::write(&decoy, b"other untracked file").unwrap();
    let original = leaf(&owned);
    let unrelated = leaf(&decoy);
    for wrong in [
        profiles.join("other-%m-%p.profraw"),
        profiles.join("../collector/%m-%p.profraw"),
    ] {
        capture_hook_profiles_at(&f, &f.root, "unit", &wrong);
        assert_eq!(leaf(&owned), original);
        assert_eq!(leaf(&decoy), unrelated);
        assert_eq!(fs::read_dir(&profiles).unwrap().count(), 0);
    }

    capture_hook_profiles_at(&f, &f.root, "unit", &profiles.join("%m-%p.profraw"));
    assert!(leaf(&owned).is_none());
    assert_eq!(leaf(&decoy), unrelated);
    let destinations = fs::read_dir(&profiles)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(destinations.len(), 1);
    let destination = destinations[0].path();
    assert!(destination
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .ends_with("-unit-default_123_0_1.profraw"));
    assert_eq!(fs::read(&destination).unwrap(), b"authored profile fixture");

    let out = f
        .isolated("/usr/bin/git", &f.root)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"?? default_123_0_notpid.profraw\n");
}

#[test]
fn installed_git_hooks_refuse_shared_worktree_events_without_breaking_git_then_recover() {
    let f = Fixture::new();
    let checkout = f.hook("post-checkout");
    let user_hook = "#!/bin/sh\nprintf 'fixture checkout cwd: %s\\n' \"$PWD\" >&2\n";
    fs::write(&checkout, user_hook).unwrap();
    fs::set_permissions(&checkout, fs::Permissions::from_mode(0o700)).unwrap();
    let original = leaf(&checkout).unwrap();
    let installed = success(f.hooks(
        &f.root,
        "r",
        "install",
        &[
            "--hook",
            "post-checkout",
            "--hook",
            "post-commit",
            "--apply",
        ],
    ));
    assert_eq!(
        installed["changed"],
        json!(["post-checkout", "post-commit"])
    );
    let managed = leaf(&checkout).unwrap();
    assert!(managed
        .bytes
        .ends_with(user_hook.strip_prefix("#!/bin/sh\n").unwrap().as_bytes()));
    assert_eq!(managed.mode, original.mode);
    let commit = leaf(&f.hook("post-commit"));
    let lock = leaf(&f.lock());
    let before = f.snapshot();

    let run_git = |cwd: &Path, args: &[&str]| {
        let out = f.isolated("/usr/bin/git", cwd).args(args).output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {err}");
        err.into_owned()
    };
    let unchanged = || {
        assert_eq!(f.snapshot(), before, "shared checkout event published");
        assert_eq!(leaf(&checkout).as_ref(), Some(&managed));
        assert_eq!(leaf(&f.hook("post-commit")), commit);
        assert_eq!(leaf(&f.lock()), lock);
    };
    let marker = |cwd: &Path| format!("fixture checkout cwd: {}", cwd.display());
    let warning = "Codeweave refresh failed; run sync explicitly.";

    // A real worktree-add invokes the same shared post-checkout hook from
    // the linked checkout. The existing user's script still runs there.
    let peer = f.root.parent().unwrap().join("linked");
    let err = run_git(
        &f.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked",
            peer.to_str().unwrap(),
        ],
    );
    unchanged();
    assert!(err.contains(warning), "{err}");
    assert!(err.contains(&marker(&peer)), "{err}");
    assert!(peer.join(".git").is_file());
    let shared = f.root.join(".git/worktrees");
    assert!(shared.is_dir());

    let err = run_git(&peer, &["switch", "-q", "-c", "linked-alternate"]);
    unchanged();
    assert!(err.contains(warning), "{err}");
    assert!(err.contains(&marker(&peer)), "{err}");

    // Even the original bound checkout loses direct-topology authority
    // while a linked worktree exists. A real Git commit must succeed,
    // but must not publish the changed symbol into the existing archive.
    f.source("main_change_while_shared");
    f.git(&f.root, &["add", "entry.py"]);
    let err = run_git(&f.root, &["commit", "-qm", "change while shared"]);
    unchanged();
    assert!(err.contains(warning), "{err}");
    denied(
        f.refresh(&f.root, "r", &f.binding()),
        "shared Git administrative directory is unsupported",
    );
    unchanged();

    capture_hook_profiles(&f, &peer, "linked");
    capture_hook_profiles(&f, &f.root, "shared-main");
    // All non-profile untracked or modified files remain visible to Git.
    let clean = f
        .isolated("/usr/bin/git", &peer)
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .unwrap();
    assert!(clean.status.success());
    assert!(clean.stdout.is_empty(), "linked checkout is not clean");

    // Git versions may leave an empty administration directory behind.
    // Remove only that explicitly empty test-owned directory, if needed;
    // recovery is conditional on the original direct topology returning.
    f.git(&f.root, &["worktree", "remove", peer.to_str().unwrap()]);
    assert!(!peer.exists());
    if shared.exists() {
        assert_eq!(fs::read_dir(&shared).unwrap().count(), 0);
        fs::remove_dir(&shared).unwrap();
    }
    unchanged();
    let err = run_git(&f.root, &["switch", "-q", "-c", "recovered"]);
    assert!(!err.contains(warning), "{err}");
    assert!(err.contains(&marker(&f.root)), "{err}");
    capture_hook_profiles(&f, &f.root, "recovered-main");
    let after = f.snapshot();
    assert_ne!(after.revision, before.revision);
    let names = after
        .files
        .iter()
        .flat_map(|file| &file.nodes)
        .map(|node| node.name.as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"main_change_while_shared"));
    assert!(!names.contains(&"original"));
    assert_eq!(leaf(&checkout).as_ref(), Some(&managed));
    assert_eq!(leaf(&f.hook("post-commit")), commit);
    assert_eq!(leaf(&f.lock()), lock);

    // Explicit uninstall restores the exact original compatible user hook
    // rather than deleting it or leaving the managed prefix behind.
    let removed = success(f.hooks(
        &f.root,
        "r",
        "remove",
        &[
            "--hook",
            "post-checkout",
            "--hook",
            "post-commit",
            "--apply",
        ],
    ));
    assert_eq!(removed["changed"], json!(["post-checkout", "post-commit"]));
    let restored = leaf(&checkout).unwrap();
    assert_eq!(restored.bytes, original.bytes);
    assert_eq!(restored.mode, original.mode);
    assert!(leaf(&f.hook("post-commit")).is_none());
    assert_eq!(f.snapshot(), after);
}
