//! Artifact operands are supplied explicitly. Resolve each named operand with the host's
//! normal parent naming; never follow its final link or links inside an opted-in directory.
use anyhow::{ensure, Context, Result};
use cap_std::fs::Dir;
use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};

const BYTES: u64 = 256 * 1024 * 1024;
const ENTRIES: usize = 65_536;
const FILES: usize = 4096;
const DIRS: usize = 128;

#[derive(Clone)]
struct Entry {
    path: PathBuf,
    parent: Option<Arc<Dir>>,
}
impl Entry {
    fn open(&self) -> Result<File> {
        let child = self.path.file_name();
        #[cfg(unix)]
        let f = {
            let flags = libc::O_NONBLOCK | libc::O_NOFOLLOW;
            match &self.parent {
                Some(d) => {
                    use rustix::fs::{openat, Mode, OFlags};
                    openat(
                        d,
                        child.context("missing child name")?,
                        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOFOLLOW,
                        Mode::empty(),
                    )
                    .map(File::from)
                    .map_err(std::io::Error::from)
                }
                None => {
                    use std::os::unix::fs::OpenOptionsExt;
                    File::options()
                        .read(true)
                        .custom_flags(flags)
                        .open(&self.path)
                }
            }
        };
        #[cfg(windows)]
        let f = {
            let flags = 0x02200000;
            match &self.parent {
                Some(d) => {
                    use cap_std::fs::{OpenOptions, OpenOptionsExt};
                    d.open_with(
                        child.context("missing child name")?,
                        OpenOptions::new().read(true).custom_flags(flags),
                    )
                    .map(|f| f.into_std())
                }
                None => {
                    use std::os::windows::fs::OpenOptionsExt;
                    File::options()
                        .read(true)
                        .custom_flags(flags)
                        .open(&self.path)
                }
            }
        };
        #[cfg(not(any(unix, windows)))]
        let f: std::io::Result<File> = Err(std::io::ErrorKind::Unsupported.into());
        match f {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(e).with_context(|| {
                format!("--scip: no such file or directory: {}", self.path.display())
            }),
            other => other.with_context(|| format!("--scip: cannot read {}", self.path.display())),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Stamp {
    dir: bool,
    len: u64,
    device: u64,
    id: u64,
    change: (i64, i64),
    written: (u64, i64),
}
impl Stamp {
    fn of(f: &File) -> Result<Self> {
        let m = f.metadata()?;
        ensure!(
            m.is_dir() || m.is_file(),
            "--scip: input must be a regular file or directory"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            ensure!(
                m.is_dir() || m.nlink() == 1,
                "--scip: linked artifact is not accepted"
            );
            Ok(Self {
                dir: m.is_dir(),
                len: m.len(),
                device: m.dev(),
                id: m.ino(),
                change: (m.ctime(), m.ctime_nsec()),
                written: (m.mtime() as u64, m.mtime_nsec()),
            })
        }
        #[cfg(windows)]
        {
            let i = winapi_util::file::information(f)?;
            ensure!(
                i.file_attributes() & 0x400 == 0 && (m.is_dir() || i.number_of_links() == 1),
                "--scip: redirected or linked artifact"
            );
            Ok(Self {
                dir: m.is_dir(),
                len: m.len(),
                device: i.volume_serial_number(),
                id: i.file_index(),
                change: (0, 0),
                written: (i.last_write_time().context("missing modification time")?, 0),
            })
        }
        #[cfg(not(any(unix, windows)))]
        anyhow::bail!("--scip: stable handle checks unsupported on this platform")
    }
}
struct Named {
    entry: Entry,
    stamp: Stamp,
}
impl Named {
    fn checked(&self) -> Result<File> {
        let f = self.entry.open()?;
        ensure!(
            Stamp::of(&f)? == self.stamp,
            "--scip: artifact input changed; retry"
        );
        Ok(f)
    }
}
#[derive(Default)]
pub(super) struct Inputs {
    files: BTreeMap<PathBuf, Named>,
    dirs: Vec<Named>,
    entries: usize,
    bytes: u64,
}
impl Inputs {
    pub(super) fn discover(paths: &[PathBuf]) -> Result<Self> {
        ensure!(paths.len() <= 64, "--scip: too many selected operands");
        let mut r = Self::default();
        for p in paths {
            // The kernel follows a final symlink in "link/" or "link/." before
            // O_NOFOLLOW sees it. Strip redundant separators and dot components
            // while preserving ".." and the host naming of explicitly supplied parents.
            let operand: PathBuf = p.components().collect();
            let entry = Entry {
                path: operand,
                parent: None,
            };
            let f = entry.open()?;
            let stamp = Stamp::of(&f)?;
            if stamp.dir {
                let (n, nonempty) = r.walk(entry, f, stamp, 0)?;
                ensure!(n > 0, "--scip: no .scip files found in {}", p.display());
                ensure!(nonempty, "--scip: no SCIP data in {}", p.display());
            } else {
                if p.as_os_str() != entry.path.as_os_str() {
                    // For a regular file, retain the OS's original path requirement:
                    // a literal "file/" or "file/." is not a directory.
                    let original = Entry {
                        path: p.clone(),
                        parent: None,
                    };
                    ensure!(
                        Stamp::of(&original.open()?)? == stamp,
                        "--scip: changed operand"
                    );
                }
                ensure!(stamp.len > 0, "--scip: no SCIP data in {}", p.display());
                r.insert(entry, stamp)?;
            }
        }
        Ok(r)
    }
    fn insert(&mut self, entry: Entry, stamp: Stamp) -> Result<()> {
        if let Some(old) = self.files.get(&entry.path) {
            ensure!(old.stamp == stamp, "--scip: changed overlapping artifact");
            return Ok(());
        }
        ensure!(self.files.len() < FILES, "--scip: too many artifacts");
        ensure!(
            stamp.len <= BYTES - self.bytes,
            "SCIP corpus exceeds byte limit"
        );
        self.bytes += stamp.len;
        self.files
            .insert(entry.path.clone(), Named { entry, stamp });
        Ok(())
    }
    fn walk(&mut self, entry: Entry, f: File, stamp: Stamp, depth: usize) -> Result<(usize, bool)> {
        ensure!(
            self.dirs.len() < DIRS && depth < 32,
            "--scip: directory limit exceeded"
        );
        let path = entry.path.clone();
        self.dirs.push(Named { entry, stamp });
        let d = Arc::new(Dir::from_std_file(f));
        let (mut n, mut data) = (0, false);
        for child in d.entries()? {
            let child = child?;
            self.entries += 1;
            ensure!(
                self.entries <= ENTRIES,
                "--scip: too many directory entries"
            );
            let name = child.file_name();
            let ty = child.file_type()?;
            let is_scip = Path::new(&name).extension().is_some_and(|s| s == "scip");
            if !ty.is_dir() && !is_scip {
                continue;
            }
            ensure!(
                ty.is_dir() || ty.is_file(),
                "--scip: nonregular or redirected .scip entry"
            );
            let e = Entry {
                path: path.join(name),
                parent: Some(d.clone()),
            };
            let ch = e.open()?;
            let st = Stamp::of(&ch)?;
            ensure!(st.dir == ty.is_dir(), "--scip: input type changed; retry");
            if st.dir {
                let (k, has) = self.walk(e, ch, st, depth + 1)?;
                n += k;
                data |= has
            } else {
                n += 1;
                data |= st.len != 0;
                self.insert(e, st)?
            }
        }
        Ok((n, data))
    }
    fn recheck(&self) -> Result<()> {
        for f in self.dirs.iter().chain(self.files.values()) {
            f.checked()?;
        }
        Ok(())
    }
    pub(super) fn parse_each(
        &self,
        mut visit: impl FnMut(&Path, &[u8]) -> Result<()>,
    ) -> Result<()> {
        for (p, e) in &self.files {
            if e.stamp.len == 0 {
                continue;
            }
            let f = e.checked()?;
            let mut b = Vec::new();
            (&f).take(e.stamp.len + 1).read_to_end(&mut b)?;
            ensure!(
                b.len() as u64 == e.stamp.len && Stamp::of(&f)? == e.stamp,
                "--scip: artifact changed during read"
            );
            visit(p, &b)?;
        }
        self.recheck()
    }
}
/// Inspect regular filesystem inputs only. The returned list may include empty peers.
/// Successful discovery is not evidence that the files contain usable SCIP documents.
pub fn discover_scip_inputs(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    ensure!(
        !paths.is_empty(),
        "--scip: at least one .scip operand is required"
    );
    let inputs = Inputs::discover(paths)?;
    inputs.recheck()?;
    Ok(inputs.files.into_keys().collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn each_explicit_operand_requires_data_and_discovery_is_not_decode() {
        let d = tempfile::tempdir().unwrap();
        let valid = d.path().join("valid");
        fs::create_dir(&valid).unwrap();
        let full = valid.join("a.scip");
        let empty = valid.join("b.scip");
        fs::write(&full, [10, 0]).unwrap();
        fs::write(&empty, []).unwrap();
        let args = vec![valid.clone()];
        assert_eq!(
            discover_scip_inputs(&args).unwrap(),
            [full.clone(), empty.clone()]
        );
        assert!(super::super::load(&args).is_err()); // metadata-only protobuf, not an actual Document
        let separate = d.path().join("empty");
        fs::create_dir(&separate).unwrap();
        fs::write(separate.join("other.scip"), []).unwrap();
        assert!(discover_scip_inputs(&[]).is_err());
        assert!(discover_scip_inputs(&[valid.clone(), separate]).is_err());
        assert!(discover_scip_inputs(&[valid, empty]).is_err());
        assert!(discover_scip_inputs(&[d.path().join("absent")]).is_err());
        assert_eq!(
            discover_scip_inputs(&[full.clone(), full.clone()]).unwrap(),
            [full]
        );
    }
    #[cfg(unix)]
    #[test]
    fn a_changed_name_or_zero_length_link_never_proves_stability() {
        use std::os::unix::fs::symlink;
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("input");
        fs::create_dir(&dir).unwrap();
        let f = dir.join("a.scip");
        fs::write(&f, b"ab").unwrap();
        let empty = dir.join("empty.scip");
        fs::write(&empty, []).unwrap();
        let selected = Inputs::discover(std::slice::from_ref(&dir)).unwrap();
        let new = d.path().join("replacement");
        fs::write(&new, b"xy").unwrap();
        assert!(selected
            .parse_each(|_, _| {
                fs::rename(&new, &f)?;
                Ok(())
            })
            .is_err());
        fs::remove_file(&empty).unwrap();
        symlink(&f, &empty).unwrap();
        assert!(discover_scip_inputs(std::slice::from_ref(&dir)).is_err());
        let alias = d.path().join("directory-link");
        symlink(&dir, &alias).unwrap();
        for suffix in ["/", "/."] {
            let spelled = PathBuf::from(format!("{}{suffix}", alias.display()));
            assert!(discover_scip_inputs(&[spelled]).is_err());
        }
        assert!(discover_scip_inputs(&[PathBuf::from(format!("{}/.", f.display()))]).is_err());
        fs::remove_file(&empty).unwrap();
        fs::hard_link(&f, &empty).unwrap();
        assert!(discover_scip_inputs(&[dir]).is_err());
    }
}
