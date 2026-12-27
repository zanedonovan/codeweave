//! Explicit, local-only lifecycle. Agent-side MCP remains read-only.
mod config;
mod daemon_control;
mod git;
mod git_hooks;
mod watch;
#[cfg(unix)]
pub(crate) use config::install_archive_ignore;

use crate::{out, safe_root, selected_repo, writer, IndexArgs};
use anyhow::{ensure, Context, Result};
use cg_core::Store;
use clap::{Args, Subcommand};
use serde_json::{json, Value};
use std::{
    fs::{File, OpenOptions},
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
};

#[derive(Subcommand)]
pub(crate) enum Commands {
    /// Inspect or merge literal embedded-repository directories in one checkout; no scan.
    ProjectConfig(config::ProjectArgs),
    /// Detach the exact --repo mapping from one project. Does not delete databases or hooks.
    Uninit {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Apply; otherwise report the change without writing.
        #[arg(long, short = 'f', visible_alias = "force")]
        apply: bool,
    },
    /// Explicit local Git event hook plan/status and optional apply.
    GitHooks(git_hooks::HookArgs),
    /// Internal exact-bound invocation from a managed local Git hook.
    #[command(hide = true)]
    GitHookRefresh {
        #[arg(long)]
        binding: String,
    },
    /// Read one local hook event from stdin. Never installs a hook or starts an index.
    PromptHook,

    /// Watch an explicit checkout, debounce changes and sync atomically. Remains in foreground.
    Watch(WatchArgs),
    /// Optional supervised watcher with a single writer and authenticated read-only MCP.
    Daemon {
        #[command(flatten)]
        watch: WatchArgs,
        #[arg(long, default_value = "127.0.0.1:7317")]
        listen: SocketAddr,
        #[arg(long, env = "SPANNERCG_TOKEN_FILE")]
        token_file: PathBuf,
        #[arg(long)]
        dashboard: bool,
        /// Allow bounded opt-in waiting for a read slot; no owner control authority.
        #[arg(long)]
        queue_reads: bool,
        /// Existing private owner-control directory, disjoint from checkout and archive.
        #[arg(long)]
        control_dir: Option<PathBuf>,
    },
    /// Inspect one explicitly configured local daemon generation; no graph open.
    DaemonStatus(daemon_control::StatusArgs),
    /// Request graceful stop of the exact selected local daemon generation.
    DaemonStop(daemon_control::StopArgs),
    /// Report whether a cooperating process owns this graph's writer lease.
    WriterStatus,
    /// Report the read-only SQLite connection settings; does not initialize or alter the archive.
    ArchiveInfo,
    /// Index a specific local Git commit from object bytes, not the current working tree.
    IndexCommit {
        #[command(flatten)]
        index: IndexArgs,
        /// Full 40- or 64-digit commit object ID, not a mutable branch name.
        #[arg(long)]
        commit: String,
    },
    /// List supported single-file installers. Registry only; no profile scan.
    ClientList {
        /// Select all, none, or a comma-separated list of known client IDs.
        #[arg(long, default_value = "all")]
        select: String,
    },
    /// Inspect one explicitly supplied profile; never modifies files or launches a client.
    ClientProfile(config::DiscoveryArgs),
    /// Preview or create only the fixed parent directory of one explicitly named client.
    PrepareClientDir(config::PrepareArgs),
    /// Preview or explicitly apply one MCP configuration entry; no automatic destination.
    Install(config::ConfigArgs),
    /// Remove only the exact matching Codeweave entry and preserve unrelated settings.
    Uninstall(config::ConfigArgs),
    /// Preview or explicitly reconcile the exact managed Antigravity profile entry.
    InstallProfile(config::ProfileArgs),
    /// Preview or explicitly remove matching entries from both Antigravity profile locations.
    UninstallProfile(config::ProfileArgs),
    /// Update only a known old launch command in one explicit client config.
    RefreshClient(config::RefreshArgs),
}
#[derive(Args)]
pub(crate) struct WatchArgs {
    #[command(flatten)]
    index: IndexArgs,
    #[arg(long,value_parser=clap::value_parser!(u64).range(25..=60_000))]
    debounce_ms: Option<u64>,
    /// Periodic recovery scan for missed OS events, lost notifications, or replaced directories.
    #[arg(long,default_value_t=300,value_parser=clap::value_parser!(u64).range(1..=86400))]
    reconcile_secs: u64,
}
fn options(o: &IndexArgs) -> cg_indexer::IndexOptions {
    cg_indexer::IndexOptions {
        excludes: o.exclude.clone(),
        scip: o.scip.clone(),
        store_source: o.store_source,
        no_scip_guard: o.no_scip_guard,
        allow_parse_errors: false,
    }
}
pub(super) fn lock_name(db: &Path) -> Result<PathBuf> {
    let m = db
        .symlink_metadata()
        .context("open the graph first (setup)")?;
    ensure!(
        m.is_file(),
        "graph path must reference a local regular file, not a symlink"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            m.nlink() == 1,
            "refusing hard-linked graph path: writer lease would be ambiguous"
        );
    }
    let p = db.canonicalize()?;
    Ok(p.with_file_name({
        let mut n = p.file_name().context("expected graph file")?.to_owned();
        n.push(".writer.lock");
        n
    }))
}
pub(super) fn writer_lease(db: &Path) -> Result<File> {
    let path = lock_name(db)?;
    acquire_named_lease(&path)
}

pub(crate) fn acquire_named_lease(path: &Path) -> Result<File> {
    let f = private_lock(path)?;
    f.try_lock()
        .context("writer busy: another cooperating writer or daemon owns this graph")?;
    crate::archive_access::check_lease(path, &f)?;
    Ok(f)
}
/// The persistent sidecar has no PID or secrets and is never unlinked: kernel releases lock on exit.
fn private_lock(path: &Path) -> Result<File> {
    let mut op = OpenOptions::new();
    op.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        op.mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let f = op.open(path)?;
    ensure!(f.metadata()?.is_file(), "lock must be a regular file");
    Ok(f)
}
pub(super) fn index_report(
    store: &mut Store,
    root: &Path,
    id: &str,
    o: &cg_indexer::IndexOptions,
) -> Result<Value> {
    #[cfg(unix)]
    let (fd, verify) = {
        use std::os::unix::fs::MetadataExt;
        let md = root.symlink_metadata()?;
        let expected = (md.dev(), md.ino());
        let held = crate::watch_scope::HeldRoot::open(root, false)?;
        let fd = held.duplicate()?;
        (Some(fd), move || held.verify(root, expected))
    };
    #[cfg(not(unix))]
    let (fd, verify) = (None, || Ok::<(), anyhow::Error>(()));
    verify()?;
    let before = git::observe(root);
    verify()?;
    let mut prov = Value::Null;
    let r = cg_indexer::index_with_provenance(store, root, fd, id, o, || {
        verify()?;
        let after = git::observe(root);
        verify()?;
        prov = if before == after {
            after
        } else {
            json!({"origin":"worktree","immutable":false,"gitState":"changedDuringIndex"})
        };
        Ok(prov.clone())
    })?;
    let mut v = serde_json::to_value(r)?;
    v["provenance"] = prov;
    Ok(v)
}
fn profile_report(report: Value, compact: bool) -> Result<()> {
    let complete = report["status"] == "complete";
    out(report, compact)?;
    ensure!(
        complete,
        "profile operation incomplete; inspect structured status and retry dry-run"
    );
    Ok(())
}

pub(crate) fn run(cmd: Commands, db: &Path, repo: Option<&str>, compact: bool) -> Result<()> {
    match cmd {
        Commands::ProjectConfig(a) => out(config::project(a)?, compact),
        Commands::Uninit { path, apply } => out(
            config::detach(
                &safe_root(&path)?,
                repo.context("uninit requires --repo to name the exact project mapping")?,
                apply,
            )?,
            compact,
        ),
        Commands::GitHooks(a) => out(git_hooks::run(a, db, repo)?, compact),
        Commands::GitHookRefresh { binding } => {
            out(git_hooks::refresh(&binding, db, repo)?, compact)
        }
        Commands::PromptHook => prompt_hook::run(db, repo),

        Commands::ClientList { select } => out(config::catalog(&select)?, compact),
        Commands::PrepareClientDir(a) => out(config::prepare(a)?, compact),
        Commands::ClientProfile(a) => out(config::discover(a, db, repo)?, compact),
        Commands::RefreshClient(a) => out(config::refresh(a, db, repo)?, compact),
        Commands::Install(a) => out(config::edit(a, db, repo, true)?, compact),
        Commands::Uninstall(a) => out(config::edit(a, db, repo, false)?, compact),
        Commands::InstallProfile(a) => {
            profile_report(config::reconcile_profile(a, db, repo, true)?, compact)
        }
        Commands::UninstallProfile(a) => {
            profile_report(config::reconcile_profile(a, db, repo, false)?, compact)
        }
        Commands::IndexCommit { index, commit } => {
            let root = safe_root(&index.path)?;
            let (mut store, _lease, managed) = writer(db)?;
            ensure!(index.scip.is_empty(),"external SCIP artifacts are not pinned to this commit; use a working-tree sync for overlays");
            let tmp = git::materialize(&root, &commit)?;
            let id = selected_repo(tmp.path(), repo)?;
            let p = json!({"origin":"gitObject","commit":commit.to_ascii_lowercase(),"immutable":true,"gitState":"immutable","excluded":"symlinks and submodules"});
            let r = cg_indexer::index_with_provenance(
                &mut store,
                tmp.path(),
                None,
                &id,
                &options(&index),
                || Ok(p.clone()),
            )?;
            managed.finish(&store)?;
            let mut v = serde_json::to_value(r)?;
            v["provenance"] = p;
            out(v, compact)
        }
        Commands::ArchiveInfo => out(Store::open_read_only(db)?.connection_info()?, compact),
        Commands::WriterStatus => {
            let path = lock_name(db)?;
            let mut ro = OpenOptions::new();
            ro.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                ro.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
            }
            let busy = match ro.open(&path) {
                Ok(f) => {
                    crate::archive_access::check_lease(&path, &f)?;
                    match f.try_lock() {
                        Ok(()) => false,
                        Err(std::fs::TryLockError::WouldBlock) => true,
                        Err(e) => return Err(e.into()),
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => return Err(e.into()),
            };
            out(
                json!({"writerActive":busy,"scope":"cooperating local writers","repos":Store::open_read_only(db)?.repos()?}),
                compact,
            )
        }
        Commands::Watch(args) => watch::supervise(db, repo, args, None),
        Commands::Daemon {
            watch,
            listen,
            token_file,
            dashboard,
            queue_reads,
            control_dir,
        } => watch::supervise(
            db,
            repo,
            watch,
            Some(watch::Endpoint {
                addr: listen,
                token_path: token_file,
                dashboard,
                queue_reads,
                control_dir,
            }),
        ),
        Commands::DaemonStatus(a) => out(daemon_control::status(&a.control_dir)?, compact),
        Commands::DaemonStop(a) => out(daemon_control::stop(a)?, compact),
    }
}

mod prompt_hook;
pub(super) fn census(root: &Path, exclude: &[String], apply: bool) -> Result<Value> {
    config::census(root, exclude, apply)
}

#[cfg(all(test, unix))]
mod file_lease_controls {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn replayed_sidecar_name_and_relinked_inode_are_not_new_writer_authority() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let name = temp.path().join("lease");
        let held = acquire_named_lease(&name)?;
        let inode = held.metadata()?.ino();
        assert!(acquire_named_lease(&name).is_err());
        let saved = temp.path().join("held");
        std::fs::rename(&name, &saved)?;
        std::fs::write(&name, "not ownership")?;
        assert!(crate::archive_access::check_lease(&name, &held).is_err());
        assert_eq!(std::fs::read(&name)?, b"not ownership");
        // Even when both actual inodes are the same, an alias invalidates the
        // advertised one-name lease. Neither lease verification reads a PID.
        std::fs::remove_file(&name)?;
        std::fs::hard_link(&saved, &name)?;
        assert!(crate::archive_access::check_lease(&name, &held).is_err());
        std::fs::remove_file(&saved)?;
        crate::archive_access::check_lease(&name, &held)?;
        drop(held);
        assert_eq!(acquire_named_lease(&name)?.metadata()?.ino(), inode);
        Ok(())
    }
}
