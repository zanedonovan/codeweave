//! One local config leaf. No checkout walk, archive open or remote entry point.
use anyhow::{ensure, Result};
use clap::Args;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct ProjectArgs {
    /// Select one checkout explicitly.
    root: PathBuf,
    /// Add a literal relative directory (repeatable); preview unless --apply is given.
    #[arg(long = "add", value_name = "DIRECTORY")]
    additions: Vec<String>,
    #[arg(long, requires = "additions")]
    apply: bool,
}

fn selector(value: &str) -> Result<String> {
    let v = value.strip_suffix('/').unwrap_or(value);
    // Deliberately narrower than gitignore syntax: this editor cannot accidentally
    // broaden discovery with a wildcard, negation, absolute or parent-relative rule.
    ensure!(
        !v.is_empty()
            && v.len() <= 1024
            && v.split('/').all(|c| !c.is_empty()
                && c != "."
                && c != ".."
                && !c.starts_with('.')
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))),
        "add expects a literal, nonhidden relative directory"
    );
    Ok(format!("{v}/"))
}

#[cfg(unix)]
pub(in crate::lifecycle) fn run(a: ProjectArgs) -> Result<Value> {
    use super::{
        asraw,
        discovery::confined_directory,
        refresh::{unix::transaction_in, Plan},
        unique,
    };
    use serde_json::json;
    use std::{
        collections::{BTreeMap, BTreeSet},
        os::unix::fs::MetadataExt,
    };
    ensure!(
        a.additions.len() <= 256,
        "too many requested directory additions"
    );
    let requested = a
        .additions
        .iter()
        .map(|s| selector(s))
        .collect::<Result<Vec<_>>>()?;
    let path = std::path::absolute(a.root)?;
    let dir = confined_directory(&path)?;
    // Bind the fixed root guard to this descriptor before opening the leaf.
    let safe = crate::safe_root(&path)?;
    let held = dir.metadata()?;
    let verify = || -> Result<()> {
        let now = confined_directory(&path)?.metadata()?;
        ensure!(
            safe == path && held.dev() == now.dev() && held.ino() == now.ino(),
            "checkout changed or is not canonical"
        );
        Ok(())
    };
    verify()?;
    let mut result = Value::Null;
    let outcome = transaction_in(
        dir,
        &path,
        "spannercg.json".as_ref(),
        a.apply,
        Some("{}"),
        |text| {
            let mut m =
                unique(text).map_err(|_| anyhow::anyhow!("invalid or ambiguous project object"))?;
            // Validate the same typed settings as the indexer before reporting a usable policy.
            cg_indexer::validate_project_settings(text)?;
            let mut old = m
                .get("includeIgnored")
                .map(|v| serde_json::from_str::<Vec<String>>(v.get()))
                .transpose()?
                .unwrap_or_default();
            if let Some(raw) = m.get("extensions") {
                unique(raw.get())
                    .map_err(|_| anyhow::anyhow!("invalid or ambiguous extension overrides"))?;
            }
            let ext = m
                .get("extensions")
                .map(|v| serde_json::from_str::<BTreeMap<String, String>>(v.get()))
                .transpose()?
                .unwrap_or_default();
            let mut known: BTreeSet<_> = old.iter().cloned().collect();
            let mut added = 0;
            for s in &requested {
                if known.insert(s.clone()) {
                    old.push(s.clone());
                    added += 1;
                }
            }
            result = json!({"includeIgnored":old,"extensions":ext,"added":added,"written":false});
            if added == 0 {
                return Ok(Plan::Current);
            }
            m.insert("includeIgnored".into(), asraw(&old)?);
            let body = serde_json::to_string_pretty(&m)? + "\n";
            // Preview and apply agree on both size and policy validation.
            ensure!(
                body.len() <= 1024 * 1024,
                "updated config would exceed size limit"
            );
            cg_indexer::validate_project_settings(&body)?;
            Ok(Plan::Change(body))
        },
    )?;
    verify()?;
    result["written"] = json!(a.apply && outcome.changed());
    Ok(result)
}
#[cfg(not(unix))]
pub(in crate::lifecycle) fn run(_: ProjectArgs) -> Result<Value> {
    anyhow::bail!("confined project config requires Unix")
}
