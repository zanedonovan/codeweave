//! Built-in, read-only Git plumbing; no checkout, hooks, filters, submodules or network fetch.
#[cfg(not(unix))]
use anyhow::bail;
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;
#[cfg(unix)]
mod process;
#[cfg(unix)]
use process::{Deadline, GitChild};
#[cfg(not(unix))]
#[derive(Clone, Copy)]
struct Deadline;
#[cfg(not(unix))]
impl Deadline {
    fn after(_: Duration) -> Self {
        Self
    }
}
const OBSERVE_BUDGET: Duration = Duration::from_secs(5);
const MATERIALIZE_BUDGET: Duration = Duration::from_secs(60);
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
#[cfg(not(unix))]
fn read_cmd(root: &Path, args: &[&str], cap: usize, _: Deadline) -> Result<Vec<u8>> {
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
#[cfg(unix)]
fn read_cmd(root: &Path, args: &[&str], cap: usize, deadline: Deadline) -> Result<Vec<u8>> {
    let mut child = GitChild::spawn(cmd(root).args(args).stdout(Stdio::piped()), deadline)?;
    let result = (|| -> Result<Vec<u8>> {
        let mut out = Vec::new();
        child.stdout()?.take(cap as u64 + 1).read_to_end(&mut out)?;
        ensure!(out.len() <= cap, "Git listing exceeds limit");
        ensure!(
            child.wait()?.success(),
            "Git could not read local repository"
        );
        Ok(out)
    })();
    if result.is_err() {
        child.abort().context("Git child cleanup uncertain")?;
    }
    result
}
#[cfg(unix)]
fn status_cmd(command: &mut Command, deadline: Deadline) -> Result<ExitStatus> {
    let mut child = GitChild::spawn(command, deadline)?;
    match child.wait() {
        Ok(status) => Ok(status),
        Err(error) => {
            child.abort().context("Git child cleanup uncertain")?;
            Err(error.into())
        }
    }
}
#[cfg(not(unix))]
fn status_cmd(command: &mut Command, _: Deadline) -> Result<ExitStatus> {
    Ok(command.status()?)
}
fn oid(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit())
}
pub(super) fn observe(root: &Path) -> Value {
    observe_with(root, Deadline::after(OBSERVE_BUDGET))
}
fn observe_with(root: &Path, deadline: Deadline) -> Value {
    let unknown = |s| json!({"origin":"worktree","immutable":false,"gitState":s});
    if !marker(root) {
        return unknown("unavailable");
    }
    let Some(commit) = read_cmd(
        root,
        &["rev-parse", "--verify", "HEAD^{commit}"],
        128,
        deadline,
    )
    .ok()
    .and_then(|b| String::from_utf8(b).ok())
    .map(|s| s.trim().to_owned())
    .filter(|s| oid(s)) else {
        return unknown("unavailable");
    };
    // Git status may invoke configured clean filters. Don't run it for configurations
    // declaring filters, text-conversion commands, helpers, includes or alternate worktrees.
    let cfg = status_cmd(cmd(root).args(["config","--local","--no-includes","--name-only","--get-regexp",r"^(filter\.|diff\.|include|submodule\.|core\.(worktree|attributesfile)|extensions\.(worktreeconfig|partialclone))"]).stdout(Stdio::null()), deadline);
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
            deadline,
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
    materialize_with(root, commit, Deadline::after(MATERIALIZE_BUDGET))
}
fn materialize_with(root: &Path, commit: &str, deadline: Deadline) -> Result<TempDir> {
    ensure!(
        marker(root),
        "index-commit requires a local repository or verified linked Git worktree"
    );
    ensure!(oid(commit), "use a full hexadecimal Git commit ID");
    let kind = read_cmd(root, &["cat-file", "-t", commit], 64, deadline)?;
    ensure!(kind == b"commit\n", "requested ID is not a commit");
    let list = read_cmd(
        root,
        &["ls-tree", "-lrz", "--full-tree", commit],
        LIST_CAP,
        deadline,
    )?;
    materialize_batch(root, &list, tempfile::tempdir()?, deadline)
}
fn copy_tree(
    list: &[u8],
    dir: &Path,
    input: &mut impl Write,
    reader: &mut impl BufRead,
) -> Result<()> {
    let mut total = 0u64;
    let mut entries = 0usize;
    for record in list.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        entries += 1;
        ensure!(entries <= 200_000, "Git tree exceeds file limit");
        let text = std::str::from_utf8(record).context("Git tree contains non-UTF8 paths")?;
        let (header, path) = text.split_once('\t').context("invalid ls-tree record")?;
        let p = Path::new(path);
        ensure!(
            !p.is_absolute()
                && p.components()
                    .all(|c| matches!(c,Component::Normal(x) if !x.eq_ignore_ascii_case(".git")))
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
        let dest = dir.join(p);
        fs::create_dir_all(dest.parent().context("missing parent")?)?;
        let mut out = OpenOptions::new().create_new(true).write(true).open(dest)?;
        writeln!(input, "{}", h[2])?;
        input.flush()?;
        #[cfg(unix)]
        {
            let mut header = Vec::with_capacity(128);
            (&mut *reader).take(129).read_until(b'\n', &mut header)?;
            ensure!(
                header.len() <= 128 && header == format!("{} blob {}\n", h[2], n).as_bytes(),
                "Git blob response mismatch"
            );
        }
        #[cfg(not(unix))]
        {
            let mut line = String::new();
            reader.read_line(&mut line)?;
            ensure!(
                line.trim_end() == format!("{} blob {}", h[2], n),
                "Git blob response mismatch"
            );
        }
        ensure!(
            std::io::copy(&mut (&mut *reader).take(n), &mut out)? == n,
            "short Git blob"
        );
        let mut nl = [0];
        reader.read_exact(&mut nl)?;
        ensure!(nl == *b"\n", "invalid Git blob terminator");
    }
    Ok(())
}
#[cfg(unix)]
fn materialize_batch(
    root: &Path,
    list: &[u8],
    dir: TempDir,
    deadline: Deadline,
) -> Result<TempDir> {
    let mut child = GitChild::spawn(
        cmd(root)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped()),
        deadline,
    )?;
    let result = (|| -> Result<()> {
        let mut input = child.stdin()?;
        let mut reader = BufReader::new(child.stdout()?);
        copy_tree(list, dir.path(), &mut input, &mut reader)?;
        drop(input);
        let mut extra = [0];
        ensure!(
            reader.read(&mut extra)? == 0,
            "unexpected Git batch output after requested blobs"
        );
        drop(reader);
        ensure!(child.wait()?.success(), "Git reader failed");
        Ok(())
    })();
    if let Err(error) = result {
        if let Err(cleanup) = child.abort() {
            // Never remove private staging while owned-child cleanup is uncertain.
            let _ = dir.keep();
            return Err(cleanup).context("Git reader cleanup uncertain; staging retained");
        }
        return Err(error);
    }
    Ok(dir)
}
#[cfg(not(unix))]
fn materialize_batch(root: &Path, list: &[u8], dir: TempDir, _: Deadline) -> Result<TempDir> {
    let mut proc = cmd(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = proc.stdin.take().unwrap();
    let mut reader = BufReader::new(proc.stdout.take().unwrap());
    let result = copy_tree(list, dir.path(), &mut input, &mut reader);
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

#[cfg(all(test, unix))]
mod bounded_batch_tests {
    use super::*;
    use std::io::Cursor;

    const OID: &str = "0000000000000000000000000000000000000001";
    fn listing() -> Vec<u8> {
        format!("100644 blob {OID} 3\tentry.py\0").into_bytes()
    }

    #[test]
    fn bounded_header_and_exact_blob_protocol() {
        let d = tempfile::tempdir().unwrap();
        let mut requests = Vec::new();
        let mut response = Cursor::new(format!("{OID} blob 3\nabc\n"));
        copy_tree(&listing(), d.path(), &mut requests, &mut response).unwrap();
        assert_eq!(requests, format!("{OID}\n").into_bytes());
        assert_eq!(fs::read(d.path().join("entry.py")).unwrap(), b"abc");
        for malformed in [
            "x".repeat(129) + "\n",
            format!("{OID} blob 3 abc\nabc\n"),
            format!("{OID} blob 3\nab\n"),
            format!("{OID} blob 3\nabcx"),
        ] {
            let d = tempfile::tempdir().unwrap();
            assert!(copy_tree(
                &listing(),
                d.path(),
                &mut Vec::new(),
                &mut Cursor::new(malformed)
            )
            .is_err());
        }
    }
}
