//! Inspect only fixed, owner-approved Git metadata; no ambient Git config.
use super::files::{self, Identity, Observed};
use crate::watch_scope::HeldRoot;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const CONFIG_CAP: usize = 64 * 1024;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Topology {
    pub(super) root: Identity,
    git: Identity,
    hooks: Identity,
    pub(super) relative: String,
}
pub(super) struct Project {
    pub(super) root: PathBuf,
    pub(super) held: HeldRoot,
    root_identity: (u64, u64),
    git: File,
    config: Observed,
    pub(super) dir: File,
    pub(super) topology: Topology,
}
fn parse_config(config: &str) -> Result<String> {
    // Git's own grammar reads our bounded stdin bytes ONLY. No config file path,
    // includes, checkout hooks, user/system configuration or shell invocation.
    let mut process = Command::new("/usr/bin/git")
        .args(["config", "--file", "-", "--no-includes", "--null", "--list"])
        .current_dir("/")
        .env_clear()
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Git configuration parser unavailable")?;
    let mut input = process
        .stdin
        .take()
        .context("Git config stdin unavailable")?;
    let mut output = process
        .stdout
        .take()
        .context("Git config stdout unavailable")?;
    let mut bytes = Vec::new();
    let result = std::thread::scope(|s| -> Result<()> {
        let send = s.spawn(move || input.write_all(config.as_bytes()));
        let read = (&mut output)
            .take(4 * CONFIG_CAP as u64 + 1)
            .read_to_end(&mut bytes);
        if read.is_err() || bytes.len() > 4 * CONFIG_CAP {
            let _ = process.kill();
        }
        let status = process.wait()?;
        let sent = send
            .join()
            .map_err(|_| anyhow::anyhow!("Git config input failed"))?;
        read?;
        sent?;
        ensure!(
            status.success() && bytes.len() <= 4 * CONFIG_CAP,
            "invalid or oversized Git config"
        );
        Ok(())
    });
    result?;
    ensure!(bytes.last() == Some(&0), "ambiguous Git config");
    let text = std::str::from_utf8(&bytes).context("invalid Git config encoding")?;
    let (mut hooks, mut bare, mut format) = (None, None, None);
    for record in text
        .strip_suffix('\0')
        .context("invalid Git config")?
        .split('\0')
    {
        let (key, value) = record.split_once('\n').unwrap_or((record, ""));
        ensure!(
            !key.starts_with("include.")
                && !key.starts_with("includeif.")
                && !key.starts_with("extensions.")
                && key != "core.worktree",
            "included, shared or alternate Git configuration is unsupported"
        );
        match key {
            "core.repositoryformatversion" => {
                ensure!(
                    format.is_none() && value == "0",
                    "unsupported Git repository format"
                );
                format = Some(());
            }
            "core.bare" => {
                ensure!(
                    bare.is_none() && value == "false",
                    "expected ordinary nonbare Git config"
                );
                bare = Some(());
            }
            "core.hookspath" => {
                ensure!(
                    hooks.is_none() && matches!(value, ".git/hooks" | ".husky"),
                    "ambiguous or unsupported repository-local Git hook path"
                );
                hooks = Some(value.to_owned());
            }
            _ => (),
        }
    }
    ensure!(
        bare.is_some() && format.is_some(),
        "expected explicit nonbare ordinary Git repository format"
    );
    Ok(hooks.unwrap_or_else(|| ".git/hooks".into()))
}
fn direct(git: &File) -> Result<Observed> {
    ensure!(
        files::absent(git, "commondir")? && files::absent(git, "worktrees")?,
        "shared Git administrative directory is unsupported"
    );
    // Verify ordinary administrative shape, without reading object/HEAD bodies.
    for name in ["objects", "refs"] {
        files::directory(git, name)?;
    }
    files::ordinary_leaf(git, "HEAD")?;
    files::observe(git, "config", CONFIG_CAP)?.context("missing local Git config")
}
fn hooks_fd(root: &File, git: &File, rel: &str) -> Result<File> {
    match rel {
        ".git/hooks" => files::directory(git, "hooks"),
        ".husky" => {
            let d = files::directory(root, ".husky")?;
            ensure!(files::absent(&d, ".git")?, "nested Git hook root");
            Ok(d)
        }
        _ => anyhow::bail!("unsupported local Git hook path"),
    }
}
impl Project {
    pub(super) fn open(root: &Path) -> Result<Option<Self>> {
        use std::os::unix::fs::MetadataExt;
        let abs = std::path::absolute(root)?;
        let root = crate::safe_root(&abs)?;
        ensure!(
            root == abs,
            "select a canonical checkout root without symlinks or parent traversal"
        );
        let held = HeldRoot::open(&root, false)?;
        let fd = held.duplicate()?;
        files::ordinary_directory(&fd)?;
        let m = fd.metadata()?;
        let root_identity = (m.dev(), m.ino());
        held.verify(&root, root_identity)?;
        if files::absent(&fd, ".git")? {
            return Ok(None);
        }
        let git = files::directory(&fd, ".git")
            .context("expected direct ordinary Git root; no worktree pointers or links")?;
        let config = direct(&git)?;
        let relative = parse_config(&config.bytes)?;
        let dir = hooks_fd(&fd, &git, &relative)?;
        let topology = Topology {
            root: Identity::of(&m),
            git: Identity::of(&git.metadata()?),
            hooks: Identity::of(&dir.metadata()?),
            relative,
        };
        let p = Self {
            root,
            held,
            root_identity,
            git,
            config,
            dir,
            topology,
        };
        p.verify()?;
        Ok(Some(p))
    }
    pub(super) fn verify(&self) -> Result<()> {
        self.held.verify(&self.root, self.root_identity)?;
        let fd = self.held.duplicate()?;
        files::ordinary_directory(&fd)?;
        let git = files::directory(&fd, ".git")?;
        ensure!(
            Identity::of(&git.metadata()?) == self.topology.git
                && Identity::of(&self.git.metadata()?) == self.topology.git
                && direct(&git)? == self.config,
            "Git administrative directory or config changed; retry"
        );
        let dir = hooks_fd(&fd, &git, &self.topology.relative)?;
        ensure!(
            Identity::of(&dir.metadata()?) == self.topology.hooks
                && Identity::of(&self.dir.metadata()?) == self.topology.hooks,
            "Git hook directory changed; retry"
        );
        self.held.verify(&self.root, self.root_identity)?;
        Ok(())
    }
    pub(super) fn edit_lock(&self) -> Result<files::Lock<'_>> {
        files::Lock::acquire(&self.git)
    }
    pub(super) fn binding(&self) -> Result<String> {
        self.verify()?;
        cg_indexer::checkout_identity(&self.root, &self.held.duplicate()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_git_grammar_withholds_unapproved_scope() -> Result<()> {
        assert_eq!(
            parse_config(
                "[core]\n repositoryFormatVersion=0\n bare=false\n hooksPath=\".husky\"\n"
            )?,
            ".husky"
        );
        assert_eq!(
            parse_config("[core]\n repositoryFormatVersion=0\n bare=false\n")?,
            ".git/hooks"
        );
        for bad in [
            "[core]\n repositoryFormatVersion=0\n bare=true\n",
            "[core]\n repositoryFormatVersion=99\n bare=false\n",
            "[core]\n bare=false\n",
            "[core]\n repositoryFormatVersion=0\n bare=false\n hooksPath=/outside\n",
            "[core]\n repositoryFormatVersion=0\n bare=false\n hooksPath=../outside\n",
            "[core]\n repositoryFormatVersion=0\n bare=false\n hooksPath=.husky\n hooksPath=.husky\n",
            "[core]\n repositoryFormatVersion=0\n bare=false\n[includeIf \"gitdir:**\"]\n path=/outside\n",
            "[core]\n repositoryFormatVersion=0\n bare=false\n[extensions]\n worktreeConfig=true\n",
        ] {
            assert!(parse_config(bad).is_err());
        }
        Ok(())
    }
    #[test]
    fn held_hook_parent_replacement_refuses_before_mutation() -> Result<()> {
        use std::{fs, os::unix::fs::PermissionsExt};
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let git = Command::new("/usr/bin/git")
            .args(["init", "-q"])
            .env_clear()
            .env("HOME", &root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .current_dir(&root)
            .status()?;
        assert!(git.success());
        let project = Project::open(&root)?.context("missing Git fixture")?;
        let parent = root.join(".git/hooks");
        let saved = root.join(".git/saved-hooks");
        let orig = "#!/bin/sh\n# original bytes\n";
        fs::write(parent.join("post-commit"), orig)?;
        fs::set_permissions(
            parent.join("post-commit"),
            fs::Permissions::from_mode(0o700),
        )?;
        let before = files::observe(&project.dir, "post-commit", files::MAX)?.unwrap();
        let err = files::change(
            &project.dir,
            "post-commit",
            Some(&before),
            Some("#!/bin/sh\n# new\n"),
            || {
                fs::rename(&parent, &saved)?;
                fs::create_dir(&parent)?;
                fs::write(parent.join("post-commit"), "replacement sentinel")?;
                project.verify()
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("directory changed"));
        assert_eq!(
            fs::read_to_string(parent.join("post-commit"))?,
            "replacement sentinel"
        );
        assert_eq!(fs::read_to_string(saved.join("post-commit"))?, orig);
        assert!(!fs::read_dir(saved)?.flatten().any(|e| e
            .file_name()
            .to_string_lossy()
            .starts_with(".codeweave-git-hook-")));
        Ok(())
    }
}
