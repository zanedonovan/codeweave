//! Read-only client discovery rooted at an operator-provided directory.
use super::{json_edit, launch, toml_edit, Client, Edit};
use anyhow::{bail, ensure, Context, Result};
use clap::{Args, ValueEnum};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Args)]
pub(crate) struct DiscoveryArgs {
    #[arg(long, value_enum)]
    client: Client,
    /// Explicit directory playing the role of HOME. No implicit real-profile lookup.
    #[arg(long)]
    profile_root: PathBuf,
}

pub(crate) fn catalog(selection: &str) -> Result<Value> {
    let ids: Vec<_> = Client::value_variants()
        .iter()
        .filter_map(|c| c.to_possible_value().map(|v| v.get_name().to_owned()))
        .collect();
    let selected = match selection {
        "all" => ids.clone(),
        "none" => Vec::new(),
        other => other
            .split(',')
            .map(|s| {
                ensure!(ids.iter().any(|id| id == s), "Unknown --select client: {s}");
                Ok(s.to_owned())
            })
            .collect::<Result<Vec<_>>>()?,
    };
    Ok(
        json!({"clients":selected,"profileLocations":{"codex":["global"],"antigravity":["global"],"pi":["global"]},"scope":"explicit-file installers; no auto-detection or writes"}),
    )
}

#[cfg(unix)]
pub(crate) fn discover(a: DiscoveryArgs, db: &Path, repo: Option<&str>) -> Result<Value> {
    let absolute = std::path::absolute(a.profile_root)?;
    let handle = open_profile_root(&absolute)?;
    let rel = preferred(a.client, &handle)?;
    let (exe, args) = launch(db, repo)?;
    let toml = matches!(a.client, Client::Codex);
    let edit = |s: &str| {
        if toml {
            toml_edit(s, &exe, &args, true)
        } else {
            json_edit(s, a.client, &exe, &args, true)
        }
    };
    let empty = if toml { "" } else { "{}" };
    let inspect = |path| -> Result<_> {
        let file = scoped_file(&handle, path)?;
        let exists = file.is_some();
        let state = match file {
            None => "absent",
            Some(f) => {
                let (raw, _) = super::read_regular(f)?;
                match edit(&raw) {
                    Ok(Edit::Same) => "matching",
                    Ok(Edit::Changed(_)) => "absent",
                    Err(_) => "conflict-or-invalid",
                }
            }
        };
        Ok((exists, state))
    };
    let (exists, state) = inspect(rel)?;
    let Edit::Changed(template) = edit(empty)? else {
        anyhow::bail!("no new entry generated");
    };
    let mut result = json!({"target":absolute.join(rel),"exists":exists,"entryState":state,"template":template,"writes":false});
    if matches!(a.client, Client::Antigravity) {
        let mut locations = Vec::new();
        for (id, path) in [("legacy", LEGACY), ("unified", UNIFIED)] {
            let (found, status) = if path == rel {
                (exists, state)
            } else {
                inspect(path)?
            };
            locations.push(json!({"location":id,"target":absolute.join(path),"preferred":path==rel,"exists":found,"entryState":status}));
        }
        result["locations"] = locations.into();
    }
    Ok(result)
}

#[derive(Args)]
pub(crate) struct PrepareArgs {
    #[command(flatten)]
    profile: DiscoveryArgs,
    /// Create only fixed missing client directories. Does not install any config.
    #[arg(long)]
    apply: bool,
}

#[cfg(unix)]
pub(super) const LEGACY: &str = ".gemini/antigravity/mcp_config.json";
#[cfg(unix)]
pub(super) const UNIFIED: &str = ".gemini/config/mcp_config.json";
#[cfg(unix)]
fn preferred(client: Client, root: &std::fs::File) -> Result<&'static str> {
    match client {
        Client::Codex => Ok(".codex/config.toml"),
        Client::Pi => Ok(".pi/agent/mcp.json"),
        Client::Antigravity => {
            if scoped_file(root, ".gemini/config/.migrated")?.is_some()
                || scoped_file(root, UNIFIED)?.is_some() {
                Ok(UNIFIED)
            } else {
                Ok(LEGACY)
            }
        }
        _ => bail!("profile discovery supports codex, antigravity (agy) and pi; use an explicit --target for other clients"),
    }
}

#[cfg(unix)]
pub(crate) fn prepare(a: PrepareArgs) -> Result<Value> {
    use rustix::fs::{mkdirat, openat, Mode, OFlags};
    use rustix::io::Errno;
    use std::fs::File;
    let absolute = std::path::absolute(a.profile.profile_root)?;
    let mut at = open_profile_root(&absolute)?;
    let file = Path::new(preferred(a.profile.client, &at)?);
    let parent = file.parent().context("missing client directory")?;
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut needed = false;
    let mut created = Vec::new();
    let mut path = absolute.clone();
    for dir in parent.iter() {
        path.push(dir);
        let fd = match openat(&at, dir, flags, Mode::empty()) {
            Ok(fd) => fd,
            Err(Errno::NOENT) => {
                needed = true;
                if !a.apply {
                    break;
                }
                match mkdirat(&at, dir, Mode::RWXU) {
                    Ok(()) => created.push(path.clone()),
                    Err(Errno::EXIST) => (),
                    Err(e) => return Err(e).context("could not create client directory"),
                }
                openat(&at, dir, flags, Mode::empty())
                    .context("cannot securely reopen client directory")?
            }
            Err(e) => {
                return Err(e).context("client directory is not a real, accessible directory")
            }
        };
        at = File::from(fd);
    }
    Ok(
        json!({"directory":absolute.join(parent),"config":absolute.join(file),"needed":needed,
        "mode":if a.apply {"apply"}else{"dryRun"},"created":created,"configWritten":false}),
    )
}

#[cfg(not(unix))]
pub(crate) fn prepare(_: PrepareArgs) -> Result<Value> {
    bail!("confined profile preparation requires Unix")
}

#[cfg(unix)]
pub(super) fn confined_directory(path: &Path) -> Result<std::fs::File> {
    open_profile_root(path)
}
#[cfg(unix)]
fn open_profile_root(path: &Path) -> Result<std::fs::File> {
    use rustix::fs::{open, openat, Mode, OFlags};
    use std::{fs::File, path::Component};
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut at = File::from(open("/", flags, Mode::empty())?);
    ensure!(
        path.is_absolute(),
        "profile root must resolve to an absolute path"
    );
    for component in path.components() {
        match component {
            Component::RootDir => (),
            Component::Normal(name) => {
                at =
                    File::from(openat(&at, name, flags, Mode::empty()).context(
                        "profile root components must be real directories, not symlinks",
                    )?)
            }
            _ => bail!("profile root may not contain parent components"),
        }
    }
    Ok(at)
}

// Relative paths here are compile-time client paths, never CLI-controlled paths.
// Open every directory relative to the retained root descriptor; refuse symlinks,
// devices, FIFOs and multiply-linked files. A marker need not be opened for reading.
#[cfg(unix)]
fn scoped_file(root: &std::fs::File, relative: &str) -> Result<Option<std::fs::File>> {
    use rustix::fs::{openat, Mode, OFlags};
    use rustix::io::Errno;
    use std::fs::{File, Metadata};
    use std::os::unix::fs::MetadataExt;
    let mut dir = root.try_clone()?;
    let mut parts = relative.split('/').peekable();
    while let Some(part) = parts.next() {
        let leaf = parts.peek().is_none();
        let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        let fd = match openat(
            &dir,
            part,
            if leaf {
                flags
            } else {
                flags | OFlags::DIRECTORY
            },
            Mode::empty(),
        ) {
            Ok(fd) => fd,
            Err(Errno::NOENT) => return Ok(None),
            Err(e) => return Err(e).context("profile path is unreadable or is a symlink"),
        };
        dir = File::from(fd);
        if leaf {
            let md: Metadata = dir.metadata()?;
            ensure!(
                md.is_file() && md.nlink() == 1,
                "profile entry must be a singly-linked regular file"
            );
            return Ok(Some(dir));
        }
    }
    bail!("empty client config path")
}

#[cfg(not(unix))]
pub(crate) fn discover(_: DiscoveryArgs, _: &Path, _: Option<&str>) -> Result<Value> {
    bail!("confined profile discovery requires Unix; use an explicit config target")
}
