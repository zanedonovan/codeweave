//! Bounded descriptor-relative I/O. Only the compilation database is read;
//! candidate headers are inspected as metadata to distinguish missing vs opaque.
use super::*;
const MAX: u64 = 2 * 1024 * 1024;
#[cfg(any(unix, windows))]
pub(super) fn config(dir: &Dir) -> Result<Option<Vec<u8>>, ()> {
    config_with(dir, || {})
}
#[cfg(any(unix, windows))]
fn config_with(dir: &Dir, after_read: impl FnOnce()) -> Result<Option<Vec<u8>>, ()> {
    use crate::corpus::{read_project_leaf, ProjectLeaf};
    read_project_leaf(dir, ProjectLeaf::CompileCommands, MAX, after_read).map_err(|_| ())
}
#[cfg(not(any(unix, windows)))]
pub(super) fn config(_: &Dir) -> Result<Option<Vec<u8>>, ()> {
    Err(())
}
#[cfg(unix)]
pub(super) fn candidate(dir: &Dir, p: &str) -> State {
    use rustix::fs::{openat, statat, AtFlags, FileType, Mode, OFlags};
    use rustix::io::Errno;
    use std::os::fd::{AsFd, OwnedFd};
    let mut d: Option<OwnedFd> = None;
    let mut parts = p.split('/').peekable();
    while let Some(s) = parts.next() {
        let parent = d.as_ref().map(AsFd::as_fd).unwrap_or(dir.as_fd());
        if parts.peek().is_none() {
            return match statat(parent, s, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(m)
                    if FileType::from_raw_mode(m.st_mode) == FileType::RegularFile
                        && m.st_nlink == 1 =>
                {
                    State::Known
                }
                Err(Errno::NOENT) => State::Absent,
                _ => State::Blocked,
            };
        }
        d = match openat(
            parent,
            s,
            OFlags::RDONLY
                | OFlags::CLOEXEC
                | OFlags::DIRECTORY
                | OFlags::NOFOLLOW
                | OFlags::NONBLOCK,
            Mode::empty(),
        ) {
            Ok(fd) => Some(fd),
            Err(Errno::NOENT) => return State::Absent,
            _ => return State::Blocked,
        };
    }
    State::Blocked
}
#[cfg(windows)]
fn win_child(dir: &Dir, name: &str, directory: bool) -> std::io::Result<std::fs::File> {
    use cap_std::fs::{OpenOptions, OpenOptionsExt};
    // Open the leaf itself, with directory handles permitted, and never read candidate bytes.
    let f = dir
        .open_with(
            name,
            OpenOptions::new()
                .access_mode(0x80)
                .custom_flags(0x0020_0000 | 0x0200_0000),
        )?
        .into_std();
    let m = f.metadata()?;
    let info = winapi_util::file::information(&f)?;
    if info.file_attributes() & 0x400 != 0
        || (directory && !m.is_dir())
        || (!directory && (!m.is_file() || info.number_of_links() != 1))
    {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(f)
}
#[cfg(windows)]
pub(super) fn candidate(root: &Dir, p: &str) -> State {
    let Ok(mut handle) = root.try_clone() else {
        return State::Blocked;
    };
    let mut parts = p.split('/').peekable();
    while let Some(name) = parts.next() {
        let more = parts.peek().is_some();
        match win_child(&handle, name, more) {
            Ok(f) if more => handle = Dir::from_std_file(f),
            Ok(_) => return State::Known,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return State::Absent,
            _ => return State::Blocked,
        }
    }
    State::Blocked
}
#[cfg(not(any(windows, unix)))]
pub(super) fn candidate(_: &Dir, _: &str) -> State {
    State::Blocked
}

fn open_directory(root: &Dir, wd: &str) -> Option<Dir> {
    let mut handle = root.try_clone().ok()?;
    if wd.is_empty() {
        return Some(handle);
    }
    for part in wd.split('/') {
        #[cfg(unix)]
        {
            use rustix::fs::{openat, Mode, OFlags};
            let fd = openat(
                &handle,
                part,
                OFlags::RDONLY
                    | OFlags::CLOEXEC
                    | OFlags::DIRECTORY
                    | OFlags::NOFOLLOW
                    | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .ok()?;
            handle = Dir::from_std_file(fd.into());
        }
        #[cfg(windows)]
        {
            let f = win_child(&handle, part, true).ok()?;
            handle = Dir::from_std_file(f);
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (part, &handle);
            return None;
        }
    }
    Some(handle)
}

pub(super) fn working_directory(root: &Dir, wd: &str) -> bool {
    wd.is_empty() || open_directory(root, wd).is_some()
}

/// Identity of a declared ordinary directory, obtained without following any
/// link or opening any name outside the held checkout.
pub(super) fn directory_identity(root: &Dir, path: &str) -> Option<(u64, u64)> {
    let dir = open_directory(root, path)?;
    #[cfg(unix)]
    {
        use cap_std::fs::MetadataExt;
        let m = dir.dir_metadata().ok()?;
        Some((m.dev(), m.ino()))
    }
    #[cfg(windows)]
    {
        let info = winapi_util::file::information(&dir.into_std_file()).ok()?;
        Some((info.volume_serial_number(), info.file_index()))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        None
    }
}
#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn superseded_same_size_named_compilation_db_is_not_certified() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("compile_commands.json");
        let next = t.path().join("replacement");
        std::fs::write(&p, b"[]").unwrap();
        std::fs::write(&next, b"[]").unwrap();
        let dir = Dir::open_ambient_dir(t.path(), cap_std::ambient_authority()).unwrap();
        assert!(config_with(&dir, || std::fs::rename(next, p).unwrap()).is_err());
        assert_eq!(config(&dir), Ok(Some(b"[]".to_vec())));
    }
}
