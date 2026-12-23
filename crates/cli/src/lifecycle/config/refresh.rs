//! Refresh one exact launch descriptor; never infer or migrate another config.
use super::{launch, managed_toml, unique, MANAGED_TABLE};
use anyhow::{ensure, Context, Result};
use clap::{Args, ValueEnum};
use serde_json::{json, value::RawValue, Value};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

#[cfg(unix)]
pub(super) mod unix;
#[cfg(unix)]
pub(crate) use unix::install_archive_ignore;
#[derive(Clone, Copy, ValueEnum)]
enum Client {
    Codex,
    #[value(alias = "agy")]
    Antigravity,
    Pi,
}

#[derive(Args)]
pub(crate) struct RefreshArgs {
    #[arg(long, value_enum)]
    client: Client,
    /// Absolute path of one client config; no home discovery or migration.
    #[arg(long)]
    target: PathBuf,
    /// Exact old executable spelling from the previous Codeweave installation.
    #[arg(long)]
    from_executable: PathBuf,
    /// Actually update the old matching command. Default: read-only preview.
    #[arg(long, conflicts_with = "dry_run")]
    apply: bool,
    #[arg(long)]
    dry_run: bool,
}

fn regular_absolute(p: &Path) -> bool {
    p.is_absolute()
        && p.file_name().is_some()
        && !p.components().any(|c| matches!(c, Component::ParentDir))
        && p.to_str()
            .is_some_and(|s| s.len() <= 4096 && !s.chars().any(char::is_control))
}
pub(in crate::lifecycle::config) enum Plan {
    Missing,
    Current,
    Change(String),
}
fn field<'a>(text: &'a str, key: &str) -> Result<Option<&'a str>> {
    // Reject duplicate keys in each table on the ownership path. Borrow the
    // original value bytes so no sibling/approval field needs serialization.
    unique(text).map_err(|_| anyhow::anyhow!("invalid or ambiguous JSON object; unmodified"))?;
    let fields: BTreeMap<String, &RawValue> = serde_json::from_str(text)
        .map_err(|_| anyhow::anyhow!("invalid JSON object; unmodified"))?;
    Ok(fields.get(key).map(|v| v.get()))
}
fn plan(s: &str, client: Client, old: &str, new: &str, args: &[String]) -> Result<Plan> {
    if matches!(client, Client::Codex) {
        return match managed_toml::matches(s, MANAGED_TABLE, new, args)? {
            None => Ok(Plan::Missing),
            Some(true) => Ok(Plan::Current),
            Some(false) => Ok(Plan::Change(
                managed_toml::replace_command(s, MANAGED_TABLE, old, new, args)?
                    .context("missing managed entry")?,
            )),
        };
    }
    let Some(servers) = field(s, "mcpServers")? else {
        return Ok(Plan::Missing);
    };
    let Some(server) = field(servers, "codeweave")? else {
        return Ok(Plan::Missing);
    };
    let value: Value = serde_json::from_str(server).context("invalid managed entry")?;
    let cmd = field(server, "command")?.context("existing codeweave entry differs; unmodified")?;
    if value == json!({"command":new,"args":args}) {
        return Ok(Plan::Current);
    }
    ensure!(
        value == json!({"command":old,"args":args}),
        "existing codeweave entry differs; unmodified"
    );
    let offset = (cmd.as_ptr() as usize)
        .checked_sub(s.as_ptr() as usize)
        .context("command outside config")?;
    ensure!(
        s.get(offset..offset + cmd.len()) == Some(cmd),
        "command outside config"
    );
    let mut out = s.to_string();
    out.replace_range(offset..offset + cmd.len(), &serde_json::to_string(new)?);
    Ok(Plan::Change(out))
}
pub(crate) fn run(a: RefreshArgs, db: &Path, repo: Option<&str>) -> Result<Value> {
    ensure!(
        regular_absolute(&a.target) && regular_absolute(&a.from_executable),
        "require absolute target and previous executable, without parent components"
    );
    let ext = if matches!(a.client, Client::Codex) {
        "toml"
    } else {
        "json"
    };
    ensure!(
        a.target.extension().is_some_and(|x| x == ext),
        "unexpected config extension"
    );
    let (new, args) = launch(db, repo)?;
    let old = a
        .from_executable
        .to_str()
        .context("old executable is not UTF-8")?;
    #[cfg(unix)]
    let state = unix::refresh(&a.target, a.apply, |s| plan(s, a.client, old, &new, &args))?;
    #[cfg(not(unix))]
    let state: &str = {
        let _ = (&new, &args, old);
        anyhow::bail!("confined client refresh is supported on Unix only")
    };
    Ok(
        json!({"entry":"codeweave","target":a.target,"operation":"refresh","mode":if a.apply{"apply"}else{"dryRun"},
        "status":state,"changeNeeded":matches!(state,"wouldRefresh"|"refreshed"),"written":state=="refreshed"}),
    )
}
