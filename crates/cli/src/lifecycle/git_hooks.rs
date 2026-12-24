//! Local, explicit Git hook management. Never called by another lifecycle or RPC.
#[cfg(not(unix))]
use anyhow::bail;
use anyhow::Result;
#[cfg(unix)]
use anyhow::{ensure, Context};
use clap::{Args, ValueEnum};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(super) enum Action {
    Install,
    Remove,
    Status,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Hook {
    PostCommit,
    PostMerge,
    PostCheckout,
}
impl Hook {
    fn name(self) -> &'static str {
        match self {
            Self::PostCommit => "post-commit",
            Self::PostMerge => "post-merge",
            Self::PostCheckout => "post-checkout",
        }
    }
}
const HOOKS: [Hook; 3] = [Hook::PostCommit, Hook::PostMerge, Hook::PostCheckout];
#[derive(Args)]
pub(crate) struct HookArgs {
    /// Explicit canonical direct Git working tree.
    root: PathBuf,
    #[arg(long, value_enum)]
    action: Action,
    /// Fixed Git event names. Default: all three.
    #[arg(long, value_enum)]
    hook: Vec<Hook>,
    /// Actually change the selected hooks. Default is read-only.
    #[arg(long)]
    apply: bool,
    /// Indexing profile of future refreshes (install only; not inferred from old CLI flags).
    #[arg(long)]
    exclude: Vec<String>,
    /// Explicit permission to retain source during the future refresh (install only).
    #[arg(long)]
    store_source: bool,
}
#[cfg(not(unix))]
pub(super) fn run(_: HookArgs, _: &Path, _: Option<&str>) -> Result<Value> {
    bail!("identity-bound Git hook editing requires Unix")
}
#[cfg(not(unix))]
pub(super) fn refresh(_: &str, _: &Path, _: Option<&str>) -> Result<Value> {
    bail!("identity-bound Git hook refresh requires Unix")
}

#[cfg(unix)]
mod files;
#[cfg(unix)]
mod managed;
#[cfg(unix)]
mod topology;
#[cfg(unix)]
use {
    cg_core::{ReadOnlyArchive, Store},
    files::{Identity, Observed},
    serde::{Deserialize, Serialize},
    serde_json::json,
    topology::{Project, Topology},
};

#[cfg(unix)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchiveIdentity {
    main: Identity,
    parent: Identity,
}
#[cfg(unix)]
impl ArchiveIdentity {
    fn of(path: &Path) -> Result<Self> {
        use std::os::unix::fs::MetadataExt;
        // Never open a replacement or create an archive on this authority check.
        ensure!(
            path.canonicalize()? == path,
            "archive path is not canonical"
        );
        let parent = path
            .parent()
            .context("missing archive parent")?
            .symlink_metadata()?;
        let m = path.symlink_metadata()?;
        ensure!(
            m.is_file() && m.nlink() == 1 && parent.is_dir(),
            "archive must be an ordinary singly linked file"
        );
        Ok(Self {
            main: Identity::of(&m),
            parent: Identity::of(&parent),
        })
    }
}
#[cfg(unix)]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    exe: String,
    home: String,
    root: String,
    db: String,
    repo: String,
    topology: Topology,
    archive: ArchiveIdentity,
    excludes: Vec<String>,
    store_source: bool,
}
#[cfg(unix)]
fn canonical_text(path: &Path) -> Result<String> {
    let s = path.to_str().context("path must be UTF-8")?;
    ensure!(
        path.is_absolute()
            && !path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
            && s.len() <= 4096
            && !s.chars().any(char::is_control),
        "hook binding requires a bounded absolute canonical path"
    );
    Ok(s.into())
}
#[cfg(unix)]
fn repo_text(repo: Option<&str>) -> Result<String> {
    let id = repo.context("Git hook install/remove/refresh requires explicit --repo")?;
    ensure!(
        !id.trim().is_empty() && id.len() <= 256 && !id.chars().any(char::is_control),
        "invalid repository ID"
    );
    Ok(id.into())
}
#[cfg(unix)]
impl Binding {
    fn validate(&self) -> Result<()> {
        for s in [&self.exe, &self.home, &self.root, &self.db] {
            canonical_text(Path::new(s))?;
        }
        repo_text(Some(&self.repo))?;
        ensure!(
            self.excludes.len() <= 32
                && self
                    .excludes
                    .iter()
                    .all(|x| !x.is_empty() && x.len() <= 256 && !x.chars().any(char::is_control)),
            "hook refresh profile exceeds exclude budget"
        );
        ensure!(
            matches!(self.topology.relative.as_str(), ".git/hooks" | ".husky"),
            "invalid hook directory binding"
        );
        Ok(())
    }
    fn create(project: &Project, db: &Path, repo: &str, a: &HookArgs) -> Result<Self> {
        let b = Self {
            exe: canonical_text(&std::env::current_exe()?.canonicalize()?)?,
            home: canonical_text(
                &std::env::home_dir().context("missing absolute home directory")?,
            )?,
            root: canonical_text(&project.root)?,
            db: canonical_text(db)?,
            repo: repo.into(),
            topology: project.topology.clone(),
            archive: ArchiveIdentity::of(db)?,
            excludes: a.exclude.clone(),
            store_source: a.store_source,
        };
        b.validate()?;
        Ok(b)
    }
    fn check_project(&self, project: &Project, db: &Path, repo: &str) -> Result<()> {
        ensure!(
            self.root == canonical_text(&project.root)?
                && self.topology == project.topology
                && self.db == canonical_text(db)?
                && self.repo == repo,
            "installed Git hook does not match the selected checkout/archive/repository"
        );
        project.verify()
    }
    fn check_archive(&self, db: &Path) -> Result<()> {
        ensure!(
            ArchiveIdentity::of(db)? == self.archive,
            "Git hook archive identity changed; explicit reinstallation required"
        );
        Ok(())
    }
}
#[cfg(unix)]
fn checked_revision(project: &Project, r: &ReadOnlyArchive, repo: &str) -> Result<String> {
    project.verify()?;
    r.verify_current()?;
    // A changed project mapping is not authority to write the previously bound repo.
    ensure!(
        cg_indexer::repo_id_held(project.held.duplicate()?)?
            .as_deref()
            .is_none_or(|id| id == repo),
        "checkout config selects another repository"
    );
    let v = r.store().read_view()?;
    ensure!(
        v.checkout_repo(Some(repo), &project.binding()?)? == repo,
        "Git hook repository binding changed"
    );
    let rev = v.snapshot_revision(repo)?;
    r.verify_current()?;
    project.verify()?;
    Ok(rev)
}
#[cfg(unix)]
fn authorize(b: &Binding, p: &Project, db: &Path) -> Result<(ReadOnlyArchive, String)> {
    b.check_archive(db)?;
    let r = ReadOnlyArchive::open(db)?;
    b.check_archive(db)?;
    let rev = checked_revision(p, &r, &b.repo)?;
    // There is no persisted SCIP artifact in a hook binding; no override.
    ensure!(
        !rev.starts_with("cg1-scip:"),
        "Git hooks cannot refresh a compiler-overlay snapshot; use explicit sync"
    );
    Ok((r, rev))
}
#[cfg(unix)]
struct Edit {
    hook: Hook,
    old: Option<Observed>,
    after: Option<String>,
    change: bool,
    installed: bool,
}
#[cfg(unix)]
pub(super) fn run(a: HookArgs, db: &Path, repo: Option<&str>) -> Result<Value> {
    ensure!(
        a.action != Action::Status || !a.apply,
        "status is always read-only"
    );
    ensure!(
        a.action == Action::Install || (a.exclude.is_empty() && !a.store_source),
        "refresh profile applies only to installation"
    );
    let select = if a.hook.is_empty() {
        HOOKS.to_vec()
    } else {
        a.hook.clone()
    };
    ensure!(
        select.len() <= HOOKS.len()
            && HOOKS
                .iter()
                .all(|h| select.iter().filter(|x| *x == h).count() <= 1),
        "duplicate Git hook selection"
    );
    let Some(p) = Project::open(&a.root)? else {
        return Ok(
            json!({"installed":[],"hooksDir":null,"skipped":"not a git repository","written":false}),
        );
    };
    let (binding, authorized, repo) = match a.action {
        Action::Install => {
            let id = repo_text(repo)?;
            let b = Binding::create(&p, db, &id, &a)?;
            let pair = authorize(&b, &p, db)?;
            (Some(b), Some(pair), id)
        }
        Action::Remove => {
            // The archive need not still exist; match the stored path and selected
            // repo, but never open/create an archive merely to uninstall its hook.
            canonical_text(db)?;
            (None, None, repo_text(repo)?)
        }
        Action::Status => (None, None, String::new()),
    };
    let mut edits = Vec::new();
    for hook in select {
        let old = files::observe(&p.dir, hook.name(), files::MAX)?;
        let installed = match old.as_ref() {
            Some(x) => managed::inspect(x)?.is_some(),
            None => false,
        };
        let edit = match a.action {
            Action::Install => managed::install(old.as_ref(), binding.as_ref().unwrap())?.map(Some),
            Action::Remove => managed::removal(old.as_ref(), |b| b.check_project(&p, db, &repo))?,
            Action::Status => None,
        };
        let change = edit.is_some();
        let after = edit.flatten();
        ensure!(
            after.as_ref().is_none_or(|x| x.len() <= files::MAX),
            "managed hook exceeds file budget"
        );
        edits.push(Edit {
            hook,
            old,
            after,
            change,
            installed,
        });
    }
    let verify = || -> Result<()> {
        p.verify()?;
        if let (Some(b), Some((r, rev))) = (&binding, &authorized) {
            b.check_archive(db)?;
            ensure!(
                checked_revision(&p, r, &repo)? == *rev,
                "bound archive changed during installation"
            );
        }
        Ok(())
    };
    verify()?;
    let mut completed = Vec::new();
    if a.apply && edits.iter().any(|x| x.change) {
        let lock = p.edit_lock()?;
        verify()?;
        // Preflight every selected file together again before the first change.
        for e in &edits {
            ensure!(
                files::observe(&p.dir, e.hook.name(), files::MAX)? == e.old,
                "Git hook changed; retry"
            );
        }
        for e in &edits {
            if !e.change {
                continue;
            }
            files::change(
                &p.dir,
                e.hook.name(),
                e.old.as_ref(),
                e.after.as_deref(),
                || {
                    lock.verify()?;
                    verify()
                },
            )
            .with_context(|| {
                format!(
                "Git hook edit stopped; completed {:?}; {} may already have changed; re-run status",
                completed, e.hook.name()
            )
            })?;
            completed.push(e.hook.name());
        }
    }
    // Status and apply report actual previously installed/edited names; plan
    // reports the proposed changed list separately, no simulated writes.
    let installed: Vec<_> = edits
        .iter()
        .filter(|e| {
            if a.apply && e.change {
                a.action == Action::Install
            } else {
                e.installed
            }
        })
        .map(|e| e.hook.name())
        .collect();
    let planned: Vec<_> = edits
        .iter()
        .filter(|e| e.change)
        .map(|e| e.hook.name())
        .collect();
    Ok(
        json!({"installed":installed,"hooksDir":p.root.join(&p.topology.relative),
        "planned":planned,"changed":completed,"written":!completed.is_empty(),"scope":"repository-local configuration only"}),
    )
}

#[cfg(unix)]
pub(super) fn refresh(token: &str, db: &Path, repo: Option<&str>) -> Result<Value> {
    let b = managed::decode_binding(token)?;
    let id = repo_text(repo)?;
    ensure!(
        std::env::current_exe()?.canonicalize()? == Path::new(&b.exe),
        "Git hook executable path differs from installed binding"
    );
    ensure!(
        std::env::current_dir()? == Path::new(&b.root),
        "Git hook must run from its exact bound checkout"
    );
    let p = Project::open(Path::new(&b.root))?.context("bound Git root unavailable")?;
    b.check_project(&p, db, &id)?;
    let (reader, expected) = authorize(&b, &p, db)?;
    let lease = super::writer_lease(db)?;
    let lease_path = super::lock_name(db)?;
    let verify = || -> Result<()> {
        p.verify()?;
        b.check_archive(db)?;
        crate::archive_access::check_lease(&lease_path, &lease)?;
        ensure!(
            checked_revision(&p, &reader, &id)? == expected,
            "repository changed since Git hook authorization"
        );
        Ok(())
    };
    verify()?;
    let mut store = Store::open_existing_writer(db)?;
    ensure!(
        reader.same_archive(&store.pinned_reader()?),
        "archive replaced while acquiring hook writer"
    );
    store.verify_writer_identity()?;
    verify()?;
    let opts = cg_indexer::IndexOptions {
        excludes: b.excludes.clone(),
        store_source: b.store_source,
        ..Default::default()
    };
    let r = cg_indexer::index_with_provenance(
        &mut store,
        &p.root,
        Some(p.held.duplicate()?),
        &id,
        &opts,
        || {
            verify()?;
            // This lifecycle observes bound local worktree content, not Git object
            // stores/alternates, HEAD resolution, filters or a clean commit claim.
            Ok(
                json!({"origin":"worktree","immutable":false,"gitState":"notObserved","scope":"bound Git event refresh"}),
            )
        },
    )?;
    // Publication already committed; do not imply rollback after a post-check.
    store
        .verify_writer_identity()
        .context("Git hook publication completed but archive identity later changed")?;
    Ok(serde_json::to_value(r)?)
}
