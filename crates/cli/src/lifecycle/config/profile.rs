//! Explicit Antigravity profile reconciliation; no implicit home lookup.
use super::launch;
use anyhow::Result;
use clap::{Args, ValueEnum};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, ValueEnum)]
enum Client {
    #[value(alias = "agy")]
    Antigravity,
}

#[derive(Args)]
pub(crate) struct ProfileArgs {
    #[arg(long, value_enum)]
    client: Client,
    /// Existing, explicitly supplied directory playing the role of HOME.
    #[arg(long)]
    profile_root: PathBuf,
    /// Actually reconcile the two fixed config locations. Default: preview.
    #[arg(long, conflicts_with = "dry_run")]
    apply: bool,
    #[arg(long)]
    dry_run: bool,
}

pub(super) struct LocationReport {
    pub action: &'static str,
    pub status: &'static str,
    pub written: bool,
}
impl Default for LocationReport {
    fn default() -> Self {
        Self {
            action: "none",
            status: "notAttempted",
            written: false,
        }
    }
}

pub(super) struct Report {
    pub status: &'static str,
    pub reason: Option<&'static str>,
    pub preferred: Option<usize>,
    pub locations: [LocationReport; 2],
    pub change_needed: bool,
    install: bool,
    apply: bool,
}
impl Report {
    pub fn new(install: bool, apply: bool) -> Self {
        Self {
            status: "blocked",
            reason: Some("profileUnavailable"),
            preferred: None,
            locations: Default::default(),
            change_needed: false,
            install,
            apply,
        }
    }
    pub fn complete(&mut self) {
        self.status = "complete";
        self.reason = None;
    }
    pub fn fail(&mut self, i: usize, reason: &'static str, uncertain: bool) {
        for row in &mut self.locations {
            if matches!(row.status, "wouldInstall" | "wouldRemove") {
                row.status = "notAttempted";
            }
        }
        self.locations[i].status = if uncertain {
            "writeUncertain"
        } else {
            "failed"
        };
        self.status = if uncertain {
            "writeUncertain"
        } else if self.locations.iter().any(|row| row.written) {
            "partial"
        } else {
            "blocked"
        };
        self.reason = Some(reason);
    }
    fn json(self) -> Value {
        let labels = ["legacy", "unified"];
        let locations: Vec<_> = self
            .locations
            .iter()
            .enumerate()
            .map(|(i, r)| {
                json!({"location":labels[i],"preferred":self.preferred==Some(i),
                   "action":r.action,"status":r.status,"written":r.written})
            })
            .collect();
        json!({"entry":"codeweave","operation":if self.install {"install"}else{"uninstall"},
               "mode":if self.apply {"apply"}else{"dryRun"},"status":self.status,
               "reason":self.reason,"locations":locations,"changeNeeded":self.change_needed})
    }
}

pub(crate) fn run(a: ProfileArgs, db: &Path, repo: Option<&str>, install: bool) -> Result<Value> {
    let mut report = Report::new(install, a.apply);
    let _ = a.client;
    #[cfg(unix)]
    {
        // Never expose arbitrary launch/path/JSON errors or config fragments in the report.
        if let (Ok(root), Ok((exe, args))) =
            (std::path::absolute(&a.profile_root), launch(db, repo))
        {
            super::refresh::unix::reconcile_antigravity(
                &root,
                &exe,
                &args,
                install,
                a.apply,
                &mut report,
            );
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (a, db, repo, launch);
        report.reason = Some("unsupportedPlatform");
    }
    Ok(report.json())
}
