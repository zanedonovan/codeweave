//! Verified read-through is available ONLY to a local command with an explicit checkout.
//! Never join client input to an ambient filesystem path.
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

pub(super) struct Checkout {
    pub(super) root: PathBuf,
    #[cfg(unix)]
    dir: std::fs::File,
}
impl Checkout {
    pub(super) fn open(root: &Path) -> Result<Self> {
        ensure!(
            !root.components().any(|c| c == Component::ParentDir)
                && !root.symlink_metadata()?.is_symlink(),
            "checkout may not be a symlink or use parent traversal"
        );
        let root = crate::safe_root(root)?;
        #[cfg(unix)]
        {
            use rustix::fs::{open, Mode, OFlags};
            let dir = open(
                &root,
                OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::DIRECTORY,
                Mode::empty(),
            )?
            .into();
            Ok(Self { root, dir })
        }
        #[cfg(not(unix))]
        {
            let _ = root;
            bail!("verified checkout reads are supported on macOS and Linux");
        }
    }
    pub(super) fn duplicate(&self) -> Result<std::fs::File> {
        #[cfg(unix)]
        {
            Ok(self.dir.try_clone()?)
        }
        #[cfg(not(unix))]
        {
            bail!("verified checkout binding unavailable")
        }
    }
    #[cfg(unix)]
    pub(super) fn binding(&self) -> Result<String> {
        use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
        let m = self.dir.metadata()?;
        let mut h = Sha256::new();
        h.update(b"codeweave/local-root/v1\0");
        h.update(m.dev().to_be_bytes());
        h.update(m.ino().to_be_bytes());
        h.update(self.root.as_os_str().as_bytes());
        Ok(format!("{:x}", h.finalize()))
    }
    #[cfg(not(unix))]
    pub(super) fn binding(&self) -> Result<String> {
        bail!("verified checkout binding unavailable")
    }

    /// Lexical normalization only: deleted files remain valid *identifiers*, never filesystem reads.
    pub(super) fn relative(&self, raw: &str) -> Result<String> {
        ensure!(
            !raw.is_empty() && raw.len() <= 4096 && !raw.chars().any(char::is_control),
            "invalid checkout path"
        );
        let raw = raw.replace('\\', "/");
        ensure!(
            !raw.starts_with("//")
                && !(raw.as_bytes().get(1) == Some(&b':')
                    && raw.as_bytes()[0].is_ascii_alphabetic()),
            "foreign absolute path is not a checkout identifier"
        );
        let p = Path::new(&raw);
        ensure!(
            !p.components().any(|c| c == Component::ParentDir),
            "parent traversal is not a checkout identifier"
        );
        let rel = if p.is_absolute() {
            p.strip_prefix(&self.root)
                .context("path is outside the selected checkout")?
        } else {
            p
        };
        let mut parts = Vec::new();
        for c in rel.components() {
            match c {
                Component::Normal(v) => parts.push(v.to_str().context("path is not UTF-8")?),
                Component::CurDir => (),
                _ => bail!("invalid checkout identifier"),
            }
        }
        ensure!(!parts.is_empty(), "expected a file below the checkout");
        Ok(parts.join("/"))
    }
    #[cfg(unix)]
    pub(super) fn read_verified(&self, path: &str, expected: &str) -> Result<String> {
        use rustix::fs::{openat, Mode, OFlags};
        use std::{fs::File, io::Read};
        const MAX: u64 = 4 * 1024 * 1024;
        // The entire path came from graph storage, which is not an entitlement to read a file.
        ensure!(
            self.relative(path)? == path,
            "indexed path is not a canonical relative identifier"
        );
        let mut parts = Path::new(path).components().peekable();
        let mut dir = self.dir.try_clone()?;
        while let Some(Component::Normal(part)) = parts.next() {
            let mut flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
            let is_dir = parts.peek().is_some();
            if is_dir {
                flags |= OFlags::DIRECTORY;
            }
            let file: File = openat(&dir, part, flags, Mode::empty())
                .context("cannot open indexed file inside checkout without following links")?
                .into();
            if is_dir {
                dir = file;
                continue;
            }
            let m = file.metadata()?;
            ensure!(
                m.is_file() && m.len() <= MAX,
                "indexed source is not a bounded regular file"
            );
            let mut data = Vec::new();
            file.take(MAX + 1).read_to_end(&mut data)?;
            ensure!(data.len() as u64 <= MAX, "source exceeds read budget");
            ensure!(
                format!("{:x}", Sha256::digest(&data)) == expected,
                "checkout source differs from the indexed revision; sync first"
            );
            return Ok(String::from_utf8(data)?);
        }
        bail!("invalid indexed source path")
    }
    #[cfg(not(unix))]
    pub(super) fn read_verified(&self, _: &str, _: &str) -> Result<String> {
        bail!("verified checkout reads unavailable")
    }
}
