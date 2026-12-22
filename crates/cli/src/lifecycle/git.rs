//! Built-in, read-only Git plumbing; no checkout, hooks, filters, submodules or network fetch.
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path};
use std::process::{Command, Stdio};
use tempfile::TempDir;
const LIST_CAP: usize = 32 * 1024 * 1024;
const TOTAL_CAP: u64 = 512 * 1024 * 1024;
fn small_regular(path: &Path) -> Option<String> {
    let m = path.symlink_metadata().ok()?;
    if !m.is_file() || m.len() > 8192 {
        return None;
    }
    let mut s = String::new();
    fs::File::open(path)
        .ok()?
        .take(8193)
        .read_to_string(&mut s)
        .ok()?;
    (s.len() <= 8192).then_some(s)
}
fn marker(root: &Path) -> bool {
    let dot = root.join(".git");
    let Ok(m) = dot.symlink_metadata() else {
        return false;
    };
    if m.is_dir() {
        return true;
    }
    let Some(pointer) = small_regular(&dot) else {
        return false;
    };
    let Some(path) = pointer.trim_end().strip_prefix("gitdir: ") else {
        return false;
    };
    // A linked worktree's admin directory must point back to this exact checkout.
    let Ok(admin) = root.join(path).canonicalize() else {
        return false;
    };
    if admin
        .parent()
        .and_then(Path::file_name)
        .is_none_or(|n| n != "worktrees")
    {
        return false;
    }
    let Some(back) = small_regular(&admin.join("gitdir")) else {
        return false;
    };
    admin.join(back.trim_end()).canonicalize().ok().as_ref() == Some(&dot)
}
fn cmd(root: &Path) -> Command {
    let mut c = Command::new("git");
    c.env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1");
    c.args([
        "--no-pager",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.untrackedCache=false",
        "-c",
        "core.preloadindex=false",
        "-c",
        "status.showUntrackedFiles=normal",
        "-c",
        "gc.auto=0",
    ])
    .arg("--git-dir")
    .arg(root.join(".git"))
    .arg("--work-tree")
    .arg(root)
    .current_dir(root)
    .stdin(Stdio::null())
    .stderr(Stdio::null());
    c
}
/// Refuse unbounded output and reap the child even when output exceeds the limit.
fn read_cmd(root: &Path, args: &[&str], cap: usize) -> Result<Vec<u8>> {
    let mut child = cmd(root).args(args).stdout(Stdio::piped()).spawn()?;
    let mut out = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(cap as u64 + 1)
        .read_to_end(&mut out);
    if out.len() > cap || read.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    read?;
    ensure!(out.len() <= cap, "Git listing exceeds limit");
    ensure!(status.success(), "Git could not read local repository");
    Ok(out)
}
fn oid(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit())
}
pub(super) fn observe(root: &Path) -> Value {
    let unknown = |s| json!({"origin":"worktree","immutable":false,"gitState":s});
    if !marker(root) {
        return unknown("unavailable");
    }
    let Some(commit) = read_cmd(root, &["rev-parse", "--verify", "HEAD^{commit}"], 128)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| oid(s))
    else {
        return unknown("unavailable");
    };
    // Git status may invoke configured clean filters. Don't run it for configurations
    // declaring filters, text-conversion commands, helpers, includes or alternate worktrees.
    let cfg=cmd(root).args(["config","--local","--no-includes","--name-only","--get-regexp",r"^(filter\.|diff\.|include|submodule\.|core\.(worktree|attributesfile)|extensions\.(worktreeconfig|partialclone))"]).stdout(Stdio::null()).status();
    let state = if cfg.is_ok_and(|s| s.code() == Some(1)) {
        // -z and no filename output retention. Empty successful output means clean *at observation*.
        match read_cmd(
            root,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=normal",
                "--ignore-submodules=all",
            ],
            LIST_CAP,
        ) {
            Ok(v) if v.is_empty() => "observedClean",
            Ok(_) => "observedDirty",
            Err(_) => "unavailable",
        }
    } else {
        "unavailable"
    };
    json!({"origin":"worktree","immutable":false,"commit":commit,"gitState":state,"scope":"HEAD/worktree observed before and after indexing; submodules and ignored files excluded"})
}
pub(super) fn materialize(root: &Path, commit: &str) -> Result<TempDir> {
    ensure!(
        marker(root),
        "index-commit requires a local repository or verified linked Git worktree"
    );
    ensure!(oid(commit), "use a full hexadecimal Git commit ID");
    let kind = read_cmd(root, &["cat-file", "-t", commit], 64)?;
    ensure!(kind == b"commit\n", "requested ID is not a commit");
    let list = read_cmd(root, &["ls-tree", "-lrz", "--full-tree", commit], LIST_CAP)?;
    let dir = tempfile::tempdir()?;
    let mut total = 0u64;
    let mut entries = 0usize;
    let mut proc = cmd(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = proc.stdin.take().unwrap();
    let mut reader = BufReader::new(proc.stdout.take().unwrap());
    let result = (|| -> Result<()> {
        for record in list.split(|b| *b == 0).filter(|r| !r.is_empty()) {
            entries += 1;
            ensure!(entries <= 200_000, "Git tree exceeds file limit");
            let text = std::str::from_utf8(record).context("Git tree contains non-UTF8 paths")?;
            let (header, path) = text.split_once('\t').context("invalid ls-tree record")?;
            let p = Path::new(path);
            ensure!(
                !p.is_absolute()
                    && p.components().all(
                        |c| matches!(c,Component::Normal(x) if !x.eq_ignore_ascii_case(".git"))
                    )
                    && !path.contains('\\'),
                "invalid tree path"
            );
            let h: Vec<_> = header.split_whitespace().collect();
            ensure!(h.len() == 4, "invalid ls-tree fields");
            if matches!(h[0], "120000" | "160000") {
                continue;
            }
            ensure!(
                matches!(h[0], "100644" | "100755") && h[1] == "blob" && oid(h[2]),
                "unsupported Git tree entry"
            );
            let n: u64 = h[3].parse()?;
            total = total.checked_add(n).context("tree size overflow")?;
            ensure!(total <= TOTAL_CAP, "Git materialization exceeds 512 MiB");
            let dest = dir.path().join(p);
            fs::create_dir_all(dest.parent().context("missing parent")?)?;
            let mut out = OpenOptions::new().create_new(true).write(true).open(dest)?;
            writeln!(input, "{}", h[2])?;
            input.flush()?;
            let mut line = String::new();
            reader.read_line(&mut line)?;
            ensure!(
                line.trim_end() == format!("{} blob {}", h[2], n),
                "Git blob response mismatch"
            );
            ensure!(
                std::io::copy(&mut (&mut reader).take(n), &mut out)? == n,
                "short Git blob"
            );
            let mut nl = [0];
            reader.read_exact(&mut nl)?;
            ensure!(nl == [b'\n'], "invalid Git blob terminator");
        }
        Ok(())
    })();
    drop(input);
    drop(reader);
    if result.is_err() {
        let _ = proc.kill();
    }
    let status = proc.wait()?;
    result?;
    if !status.success() {
        bail!("Git reader failed")
    }
    Ok(dir)
}
