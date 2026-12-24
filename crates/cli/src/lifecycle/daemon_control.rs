//! Optional owner-only foreground daemon lifecycle. No RPC/HTTP control.
use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub(crate) struct StatusArgs {
    /// Existing explicitly selected canonical owner-private directory.
    #[arg(long)]
    pub(crate) control_dir: PathBuf,
}
#[derive(Args, Debug)]
pub(crate) struct StopArgs {
    /// Exact private directory from daemon startup.
    #[arg(long)]
    control_dir: PathBuf,
    /// Exact current generation ID reported by daemon-status.
    #[arg(long)]
    run_id: String,
    /// Explicitly submit the local cooperative stop request.
    #[arg(long)]
    yes: bool,
    /// Wait at most this many seconds for verified inactivity (0 just requests).
    #[arg(long,default_value_t=10,value_parser=clap::value_parser!(u64).range(0..=120))]
    wait_secs: u64,
}
#[cfg(unix)]
mod files;
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(super) use unix::{status, stop, Directory, Run};

#[cfg(not(unix))]
mod unsupported {
    use super::StopArgs;
    use anyhow::{bail, Result};
    use serde_json::Value;
    use std::path::Path;
    pub(in crate::lifecycle) struct Directory;
    pub(in crate::lifecycle) struct Run;
    impl Directory {
        pub(in crate::lifecycle) fn open(_: &Path) -> Result<Self> {
            bail!("owner daemon control requires Unix")
        }
        pub(in crate::lifecycle) fn check_scope(&self, _: &Path, _: &Path, _: &Path) -> Result<()> {
            bail!("owner daemon control requires Unix")
        }
    }
    impl Run {
        pub(in crate::lifecycle) fn acquire(_: Directory) -> Result<Self> {
            bail!("owner daemon control requires Unix")
        }
        pub(in crate::lifecycle) fn publish_ready(&mut self, _: &Path, _: &str) -> Result<()> {
            bail!("owner daemon control requires Unix")
        }
        pub(in crate::lifecycle) fn stop_requested(&self) -> Result<bool> {
            bail!("owner daemon control requires Unix")
        }
        pub(in crate::lifecycle) fn mark_draining(&mut self) -> Result<()> {
            bail!("owner daemon control requires Unix")
        }
    }
    pub(in crate::lifecycle) fn status(_: &Path) -> Result<Value> {
        bail!("owner daemon control requires Unix")
    }
    pub(in crate::lifecycle) fn stop(_: StopArgs) -> Result<Value> {
        bail!("owner daemon control requires Unix")
    }
}
#[cfg(not(unix))]
pub(super) use unsupported::{status, stop, Directory, Run};
