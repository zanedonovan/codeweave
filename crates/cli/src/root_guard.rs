//! Metadata-only guard for explicitly selected local checkout roots. This is not
//! a sandbox: directory traversal and revision-bound source reads have their own guards.
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

const PRIVATE: &[&str] = &[".ssh", ".gnupg", ".aws", ".kube", ".azure"];
#[cfg(unix)]
const SYSTEM_TREES: &[&str] = &[
    "/etc",
    "/private/etc",
    "/dev",
    "/proc",
    "/sys",
    "/boot",
    "/root/.ssh",
];
#[cfg(unix)]
const SYSTEM_ROOTS: &[&str] = &[
    "/usr",
    "/bin",
    "/sbin",
    "/var",
    "/private/var",
    "/tmp",
    "/private/tmp",
    "/root",
    "/lib",
    "/lib64",
    "/opt",
    "/usr/bin",
    "/usr/sbin",
    "/usr/lib",
    "/usr/lib64",
];

/// Canonicalization uses the filesystem's own case and symlink behavior.
pub(super) fn safe_root(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize().context("repo directory not found")?;
    if !path.is_dir() {
        bail!("checkout is not a directory");
    }
    if path.parent().is_none() {
        bail!("filesystem root is a sensitive system directory");
    }
    {
        let home = std::env::home_dir()
            .filter(|p| p.is_absolute())
            .context("cannot identify an absolute home directory")?;
        // If a non-existent HOME was supplied, a lexical absolute fallback still
        // protects its parents. Never use an unrelated working dir as a fake home.
        let home = home.canonicalize().unwrap_or(home);
        if home.starts_with(&path) {
            bail!("refusing to index the home directory or its parent");
        }
        for name in PRIVATE {
            let protected = home.join(name);
            let private = path.starts_with(&protected) || {
                // A designated directory can itself be a symlink (e.g. to a
                // mounted volume). Inspect this one fixed anchor, never its contents.
                match std::fs::symlink_metadata(&protected) {
                    Ok(m) if m.is_symlink() => match protected.canonicalize() {
                        Ok(target) => path.starts_with(target),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                        Err(_) => bail!("cannot resolve a private home directory"),
                    },
                    Ok(_) => false,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                    Err(_) => bail!("cannot verify a private home directory"),
                }
            };
            if private {
                bail!("refusing to index a private home directory");
            }
        }
    }
    #[cfg(unix)]
    if SYSTEM_TREES.iter().any(|p| path.starts_with(p))
        || SYSTEM_ROOTS.iter().any(|p| path == Path::new(p))
    {
        bail!("refusing to index a sensitive system directory");
    }
    #[cfg(windows)]
    if std::env::var_os("SystemRoot")
        .and_then(|p| PathBuf::from(p).canonicalize().ok())
        .is_some_and(|system| path.starts_with(system))
    {
        bail!("refusing to index a sensitive system directory");
    }
    Ok(path)
}
