//! Surgical edits to one named entry. Never infer an install destination or change approvals.
use super::private_lock;
mod discovery;
mod managed_toml;
mod profile;
mod project;
pub(super) use profile::{run as reconcile_profile, ProfileArgs};
pub(super) use project::{run as project, ProjectArgs};
mod refresh;
use anyhow::{ensure, Context, Result};
use clap::{Args, ValueEnum};
pub(super) use discovery::{catalog, discover, prepare, DiscoveryArgs, PrepareArgs};
#[cfg(unix)]
pub(crate) use refresh::install_archive_ignore;
pub(super) use refresh::{run as refresh, RefreshArgs};
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::{json, value::RawValue, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use toml_edit::{Array, DocumentMut, Item, Table};
#[derive(Clone, Copy, ValueEnum)]
enum Client {
    Codex,
    #[value(alias = "agy")]
    Antigravity,
    Pi,
    Claude,
    Cursor,
    Gemini,
    Kiro,
    Opencode,
}
#[derive(Args)]
pub(crate) struct ConfigArgs {
    #[arg(long, value_enum)]
    client: Client,
    /// Explicit path to an existing or new JSON/TOML config in an existing directory.
    #[arg(long)]
    target: PathBuf,
    /// Apply the plan; default is read-only dry-run.
    #[arg(long, conflicts_with = "dry_run")]
    apply: bool,
    #[arg(long)]
    dry_run: bool,
}
type RawMap = BTreeMap<String, Box<RawValue>>;
struct UniqueMap(RawMap);
impl<'de> Deserialize<'de> for UniqueMap {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Unique;
        impl<'de> Visitor<'de> for Unique {
            type Value = UniqueMap;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("object with distinct keys")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<UniqueMap, A::Error> {
                let mut m = BTreeMap::new();
                while let Some((k, v)) = a.next_entry()? {
                    if m.insert(k, v).is_some() {
                        return Err(serde::de::Error::custom("duplicate configuration key"));
                    }
                }
                Ok(UniqueMap(m))
            }
        }
        d.deserialize_map(Unique)
    }
}
enum Edit {
    Same,
    Changed(String),
}
fn unique(s: &str) -> Result<RawMap> {
    serde_json::from_str::<UniqueMap>(s)
        .map(|m| m.0)
        .context("invalid configuration object")
}
fn asraw<T: serde::Serialize>(v: &T) -> Result<Box<RawValue>> {
    Ok(RawValue::from_string(serde_json::to_string(v)?)?)
}
fn json_edit(s: &str, client: Client, exe: &str, args: &[String], install: bool) -> Result<Edit> {
    let mut m = unique(s)?;
    let (parent, entry) = if matches!(client, Client::Opencode) {
        let command = std::iter::once(exe)
            .chain(args.iter().map(String::as_str))
            .collect::<Vec<_>>();
        (
            "mcp",
            json!({"type":"local","command":command,"enabled":true}),
        )
    } else {
        ("mcpServers", json!({"command":exe,"args":args}))
    };
    let mut servers = match m.get(parent) {
        None => RawMap::default(),
        Some(x) => unique(x.get())?,
    };
    let expected = asraw(&entry)?;
    match servers.get("codeweave") {
        Some(old) => {
            // Also reject duplicate keys within the managed entry rather than normalizing it.
            let _ = unique(old.get())?;
            ensure!(
                serde_json::from_str::<Value>(old.get())? == entry,
                "existing codeweave entry differs; refusing to replace or remove it"
            );
            if install {
                return Ok(Edit::Same);
            }
            servers.remove("codeweave");
        }
        None if !install => return Ok(Edit::Same),
        None => {
            servers.insert("codeweave".into(), expected);
        }
    }
    if servers.is_empty() {
        m.remove(parent);
    } else {
        m.insert(parent.into(), asraw(&servers)?);
    }
    Ok(Edit::Changed(serde_json::to_string_pretty(&m)? + "\n"))
}
const MANAGED_TABLE: &str = "mcp_servers.codeweave";
fn toml_edit(s: &str, exe: &str, args: &[String], install: bool) -> Result<Edit> {
    if !managed_toml::standard_layout(s, MANAGED_TABLE)? {
        return edit_inline_toml(s, exe, args, install);
    }
    match (managed_toml::matches(s, MANAGED_TABLE, exe, args)?, install) {
        (None, false) | (Some(true), true) => Ok(Edit::Same),
        (Some(false), _) => {
            anyhow::bail!("existing codeweave entry differs; refusing to replace or remove it")
        }
        (None, true) => Ok(Edit::Changed(
            managed_toml::upsert(
                s,
                MANAGED_TABLE,
                &managed_toml::block(MANAGED_TABLE, exe, args)?,
            )?
            .0,
        )),
        (Some(true), false) => Ok(Edit::Changed(managed_toml::remove(s, MANAGED_TABLE)?.0)),
    }
}
fn edit_inline_toml(s: &str, exe: &str, args: &[String], install: bool) -> Result<Edit> {
    let mut doc = s
        .parse::<DocumentMut>()
        .map_err(|_| anyhow::anyhow!("invalid TOML; unmodified"))?;
    if !doc.contains_key("mcp_servers") {
        if !install {
            return Ok(Edit::Same);
        }
        let mut p = Table::new();
        p.set_implicit(true);
        doc["mcp_servers"] = Item::Table(p);
    }
    let all = doc["mcp_servers"]
        .as_table_like_mut()
        .context("mcp_servers is not a table")?;
    match all.get("codeweave") {
        Some(old) => {
            let t = old
                .as_table_like()
                .context("existing codeweave entry is not a table")?;
            ensure!(
                t.len() == 2
                    && t.get("command").and_then(Item::as_str) == Some(exe)
                    && t.get("args").and_then(Item::as_array).is_some_and(|a| a
                        .iter()
                        .map(|x| x.as_str())
                        .eq(args.iter().map(|s| Some(s.as_str())))),
                "existing codeweave entry differs; refusing to replace or remove it"
            );
            if install {
                return Ok(Edit::Same);
            }
            all.remove("codeweave");
        }
        None if !install => return Ok(Edit::Same),
        None => {
            let mut t = Table::new();
            t["command"] = toml_edit::value(exe);
            let a = args.iter().map(String::as_str).collect::<Array>();
            t["args"] = toml_edit::value(a);
            all.insert("codeweave", Item::Table(t));
        }
    }
    if all.is_empty() {
        doc.remove("mcp_servers");
    }
    Ok(Edit::Changed(doc.to_string()))
}
fn read(path: &Path) -> Result<Option<(String, Permissions)>> {
    let mut op = OpenOptions::new();
    op.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        op.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let f = match op.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    Ok(Some(read_regular(f)?))
}

fn read_regular(f: std::fs::File) -> Result<(String, Permissions)> {
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.len() <= 1024 * 1024,
        "config must be a regular file <=1 MiB"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(m.nlink() == 1, "refusing multiply-linked config");
    }
    let mut s = String::new();
    f.take(1024 * 1024 + 1).read_to_string(&mut s)?;
    ensure!(s.len() <= 1024 * 1024, "config grew beyond size limit");
    Ok((s, m.permissions()))
}
fn launch(db: &Path, repo: Option<&str>) -> Result<(String, Vec<String>)> {
    let exe = std::env::current_exe()?
        .into_os_string()
        .into_string()
        .map_err(|_| anyhow::anyhow!("executable path is not UTF-8"))?;
    let mut args = vec![
        "--db".to_owned(),
        std::path::absolute(db)?
            .to_str()
            .context("DB path not UTF-8")?
            .to_owned(),
    ];
    if let Some(id) = repo {
        args.extend(["--repo".to_owned(), id.to_owned()]);
    }
    args.extend(["serve".to_owned(), "--mcp".to_owned()]);
    Ok((exe, args))
}

pub(super) fn edit(a: ConfigArgs, db: &Path, repo: Option<&str>, install: bool) -> Result<Value> {
    let path = std::path::absolute(&a.target)?;
    ensure!(
        path.file_name().is_some()
            && !path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
        "require an explicit config target without parent components"
    );
    let toml = matches!(a.client, Client::Codex);
    ensure!(
        path.extension()
            .is_some_and(|e| e == if toml { "toml" } else { "json" }),
        "expected explicit client config with matching .toml or .json extension"
    );
    let (exe, args) = launch(db, repo)?;
    #[cfg(unix)]
    let changed = {
        let initial = if !install {
            None
        } else if toml {
            Some("")
        } else {
            Some("{}")
        };
        let outcome = refresh::unix::transaction(&path, a.apply, initial, |text| {
            let edit = if toml {
                toml_edit(text, &exe, &args, install)?
            } else {
                json_edit(text, a.client, &exe, &args, install)?
            };
            Ok(match edit {
                Edit::Same => refresh::Plan::Current,
                Edit::Changed(body) => refresh::Plan::Change(body),
            })
        })?;
        outcome.changed()
    };
    #[cfg(not(unix))]
    let changed: bool = {
        let _ = (exe, args, install);
        anyhow::bail!("confined client configuration writes require Unix")
    };
    Ok(
        json!({"entry":"codeweave","target":path,"operation":if install{"install"}else{"uninstall"},"mode":if a.apply{"apply"}else{"dryRun"},"changeNeeded":changed,"written":a.apply&&changed}),
    )
}

/// Merge one edit against the current regular file under a cooperative sibling lock.
fn edit_file(
    path: &Path,
    apply: bool,
    default: &str,
    plan: impl FnOnce(&str) -> Result<Edit>,
) -> Result<bool> {
    let parent = path.parent().context("missing config parent")?;
    let mut lock = None;
    if apply {
        let mut n = path
            .file_name()
            .context("missing config file name")?
            .to_owned();
        n.push(".codeweave.lock");
        let f = private_lock(&parent.join(n))?;
        f.try_lock().context("config edit already active")?;
        lock = Some(f);
    }

    let before = read(path)?;
    let plan = plan(before.as_ref().map(|(s, _)| s.as_str()).unwrap_or(default))?;
    let changed = matches!(plan, Edit::Changed(_));
    if let Edit::Changed(body) = plan {
        if apply {
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            if let Some((_, mode)) = &before {
                tmp.as_file().set_permissions(mode.clone())?;
            }
            tmp.write_all(body.as_bytes())?;
            tmp.as_file().sync_all()?;
            let current = read(path)?;
            ensure!(
                current == before,
                "configuration changed while preparing edit; retry"
            );
            if before.is_none() {
                tmp.persist_noclobber(path)?;
            } else {
                tmp.persist(path)?;
            }
            #[cfg(unix)]
            std::fs::File::open(parent)?.sync_all()?;
        }
    }
    drop(lock);
    Ok(changed)
}

/// No generated project metadata other than the caller-selected repoId is unlinked.
pub(super) fn detach(root: &Path, expected: &str, apply: bool) -> Result<Value> {
    ensure!(
        !expected.trim().is_empty(),
        "specify an exact nonempty --repo ID"
    );
    let path = root.join("spannercg.json");
    let changed = edit_file(&path, apply, "{}", |s| {
        let mut m = unique(s)?;
        let Some(v) = m.get("repoId") else {
            return Ok(Edit::Same);
        };
        ensure!(
            serde_json::from_str::<String>(v.get())? == expected,
            "repoId differs; refusing to detach"
        );
        m.remove("repoId");
        Ok(Edit::Changed(serde_json::to_string_pretty(&m)? + "\n"))
    })?;
    Ok(
        json!({"target":path,"repo":expected,"mode":if apply{"apply"}else{"dryRun"},"changeNeeded":changed,"written":apply&&changed,"contract":"detaches the exact project mapping; databases, hooks, excludes and other settings are never removed"}),
    )
}

pub(in crate::lifecycle) fn census(root: &Path, excludes: &[String], apply: bool) -> Result<Value> {
    let report = cg_indexer::census(root, excludes)?;
    let mut value = serde_json::to_value(&report)?;
    let patterns = &report.recommended_excludes;
    let path = root.join("spannercg.json");
    let mut added = Vec::new();
    if !patterns.is_empty() {
        let changed = edit_file(&path, apply, "{}", |s| {
            let mut m = unique(s)?;
            let mut current = match m.get("exclude") {
                None => Vec::new(),
                Some(v) => serde_json::from_str::<Vec<String>>(v.get())
                    .context("exclude must be an array of strings")?,
            };
            for p in patterns {
                if !current.contains(p) {
                    added.push(p.clone());
                    current.push(p.clone());
                }
            }
            if added.is_empty() {
                return Ok(Edit::Same);
            }
            m.insert("exclude".into(), asraw(&current)?);
            Ok(Edit::Changed(serde_json::to_string_pretty(&m)? + "\n"))
        })?;
        value["written"] = json!(changed && apply);
    } else {
        value["written"] = json!(false);
    }
    value["mode"] = json!(if apply { "apply" } else { "dryRun" });
    value["newExcludes"] = json!(added);
    Ok(value)
}

#[cfg(all(unix, test))]
mod detach_read_errors {
    use super::*;
    #[test]
    fn missing_leaf_is_unchanged_but_nondirectory_parent_is_an_io_error() {
        let temp = tempfile::tempdir().unwrap();
        let missing = detach(temp.path(), "sample", false).unwrap();
        assert_eq!(missing["changeNeeded"], false);
        assert_eq!(missing["written"], false);
        assert_eq!(temp.path().read_dir().unwrap().count(), 0);
        let file = temp.path().join("plain");
        std::fs::write(&file, b"preserve").unwrap();
        let err = detach(&file, "sample", false).unwrap_err();
        assert_eq!(
            err.downcast_ref::<io::Error>().unwrap().kind(),
            io::ErrorKind::NotADirectory
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"preserve");
        assert_eq!(temp.path().read_dir().unwrap().count(), 1);
    }
}
