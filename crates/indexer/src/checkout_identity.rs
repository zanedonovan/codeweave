//! Descriptor-based identity shared by full indexing and explicit local read-through.
use anyhow::Result;
#[cfg(unix)]
use anyhow::ensure;
#[cfg(unix)]
use sha2::{Digest, Sha256};
use std::{fs::File, path::Path};

/// The same descriptor-based origin key used by full index and local read-through.
pub fn checkout_identity(root: &Path, fd: &File) -> Result<String> {
    #[cfg(unix)]
    {
        use std::os::unix::{ffi::OsStrExt, fs::MetadataExt};
        let m = fd.metadata()?;
        ensure!(m.is_dir(), "expected checkout directory descriptor");
        let mut h = Sha256::new();
        h.update(b"codeweave/local-root/v1\0");
        h.update(m.dev().to_be_bytes());
        h.update(m.ino().to_be_bytes());
        h.update(root.as_os_str().as_bytes());
        Ok(format!("{:x}", h.finalize()))
    }
    #[cfg(not(unix))]
    {
        let _ = (root, fd);
        anyhow::bail!("verified checkout binding unavailable")
    }
}
