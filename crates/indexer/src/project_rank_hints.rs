//! Capture the fixed auxiliary leaves only after corpus admission. No manifest
//! content is retained or read by a query.
use crate::corpus::{read_project_leaf, ProjectLeaf};
use anyhow::{ensure, Result};
use cap_std::fs::Dir;
use cg_core::context_rank::{go_token, npm_token, ProjectRankHints};
use sha2::{Digest, Sha256};
use std::io::ErrorKind;

const LIMIT: u64 = 65_536;
const NAMES: [&str; 2] = ["go.mod", "package.json"];
const LEAVES: [ProjectLeaf; 2] = [ProjectLeaf::GoMod, ProjectLeaf::PackageJson];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    kind: u8,
    size: u64,
    #[cfg(unix)]
    identity: (u64, u64, u64, i64, i64, i64, i64),
}
pub(crate) type RootStamps = [Option<Stamp>; 5];
fn stamp(dir: &Dir, name: &str) -> Result<Option<Stamp>> {
    match dir.symlink_metadata(name) {
        Ok(m) => {
            #[cfg(unix)]
            use cap_std::fs::MetadataExt;
            Ok(Some(Stamp {
                kind: if m.is_file() {
                    1
                } else if m.is_dir() {
                    2
                } else if m.file_type().is_symlink() {
                    3
                } else {
                    4
                },
                size: m.len(),
                #[cfg(unix)]
                identity: (
                    m.dev(),
                    m.ino(),
                    m.nlink(),
                    m.ctime(),
                    m.ctime_nsec(),
                    m.mtime(),
                    m.mtime_nsec(),
                ),
            }))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => anyhow::bail!("cannot sample fixed project rank input"),
    }
}
pub(crate) fn stamps(dir: &Dir) -> Result<RootStamps> {
    Ok([
        stamp(dir, NAMES[0])?,
        stamp(dir, NAMES[1])?,
        stamp(dir, ".gitignore")?,
        stamp(dir, ".ignore")?,
        stamp(dir, "spannercg.json")?,
    ])
}

pub(crate) struct Capture {
    initial: RootStamps,
    admitted: [bool; 2],
    hashes: [Option<[u8; 32]>; 2],
    hints: ProjectRankHints,
}
impl Capture {
    pub(crate) fn new(dir: &Dir, initial: RootStamps, admitted: [bool; 2]) -> Result<Self> {
        ensure!(
            stamps(dir)? == initial,
            "fixed project rank inputs changed during scan; retry"
        );
        let mut hashes = [None, None];
        let mut hints = ProjectRankHints::default();
        for (i, leaf) in LEAVES.into_iter().enumerate() {
            // No content read for an excluded, unrecognized or unsafe entry.
            // Non-Unix metadata lacks the complete identity census used here.
            if !admitted[i] || !cfg!(unix) {
                continue;
            }
            if let Ok(Some(bytes)) = read_project_leaf(dir, leaf, LIMIT, || {}) {
                hashes[i] = Some(Sha256::digest(&bytes).into());
                let text = std::str::from_utf8(&bytes).ok();
                if i == 0 {
                    hints.go_token = text.and_then(go_token);
                } else {
                    hints.npm_token = text.and_then(npm_token);
                }
            }
        }
        ensure!(
            stamps(dir)? == initial,
            "fixed project rank inputs changed during capture; retry"
        );
        Ok(Self {
            initial,
            admitted,
            hashes,
            hints,
        })
    }
    pub(crate) fn present(&self) -> bool {
        self.initial[..2].iter().any(Option::is_some)
    }
    pub(crate) fn hints(&self) -> Option<&ProjectRankHints> {
        self.present().then_some(&self.hints)
    }
    pub(crate) fn frame(&self, h: &mut Sha256) {
        if !self.present() {
            return;
        }
        super::frame(h, b"project-rank-hints-v1");
        for (i, token) in [self.hints.go_token.as_ref(), self.hints.npm_token.as_ref()]
            .into_iter()
            .enumerate()
        {
            super::frame(h, NAMES[i].as_bytes());
            super::frame(
                h,
                &[self.initial[i].is_some() as u8, self.admitted[i] as u8],
            );
            super::frame(
                h,
                self.hashes[i]
                    .as_ref()
                    .map(|b| b.as_slice())
                    .unwrap_or_default(),
            );
            super::frame(h, token.map(String::as_bytes).unwrap_or_default());
        }
    }
    pub(crate) fn recheck(&self, dir: &Dir) -> Result<()> {
        ensure!(
            stamps(dir)? == self.initial,
            "fixed project rank inputs changed before publication; retry"
        );
        for (i, leaf) in LEAVES.into_iter().enumerate() {
            if !self.admitted[i] || !cfg!(unix) {
                continue;
            }
            let hash: Option<[u8; 32]> = read_project_leaf(dir, leaf, LIMIT, || {})
                .ok()
                .flatten()
                .map(|bytes| Sha256::digest(&bytes).into());
            ensure!(
                hash == self.hashes[i],
                "fixed project rank input bytes changed before publication; retry"
            );
        }
        ensure!(
            stamps(dir)? == self.initial,
            "fixed project rank inputs changed before publication; retry"
        );
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn admission_and_later_changed_bytes_do_not_certify_an_old_hint() {
        let tmp = tempfile::tempdir().unwrap();
        let go = tmp.path().join("go.mod");
        std::fs::write(&go, "module example.com/AgentName\n").unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), cap_std::ambient_authority()).unwrap();
        let rejected = Capture::new(&dir, stamps(&dir).unwrap(), [false, false]).unwrap();
        assert_eq!(rejected.hints().unwrap().go_token, None);
        let capture = Capture::new(&dir, stamps(&dir).unwrap(), [true, false]).unwrap();
        assert_eq!(
            capture.hints().unwrap().go_token.as_deref(),
            Some("agentname")
        );
        capture.recheck(&dir).unwrap();
        std::fs::write(go, "module example.com/OtherName\n").unwrap();
        assert!(capture.recheck(&dir).is_err());
        let before = stamps(&dir).unwrap();
        std::fs::write(tmp.path().join(".gitignore"), "go.mod\n").unwrap();
        assert!(Capture::new(&dir, before, [true, false]).is_err());
        let after = Capture::new(&dir, stamps(&dir).unwrap(), [false, false]).unwrap();
        std::fs::write(tmp.path().join(".gitignore"), "\n").unwrap();
        assert!(after.recheck(&dir).is_err());
    }
}
