//! Held named-object identity shared by strict source certificates. Metadata
//! reobservations never open source bytes, and never list new directories.
use cap_std::fs::Dir;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Kind {
    Rust,
    RocketManifest,
    RocketBoundary,
    Csharp,
    CfmlSource,
    RazorSource,
    RazorProject,
    RazorBuildMarker,
    Express,
    ExpressManifest,
    ExpressConfig,
    ArkuiSource,
    #[cfg(target_os = "linux")]
    LuauSource,
    GoSource,
    SwiftSource,
    ArkuiConfig,
    Directory,
    Policy,
    GitMarker,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub(crate) enum State {
    Missing,
    Regular,
    Unsafe,
}
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp {
    data: (u64, u64, u32, u64, u64, i64, i64, i64, i64),
    mount: u64,
}
#[cfg(not(target_os = "linux"))]
#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Observation {
    pub(crate) state: State,
    transient: Vec<Stamp>,
}
pub(crate) type SourceStamp = Observation;
impl Observation {
    fn unsafe_path() -> Self {
        Self {
            state: State::Unsafe,
            transient: vec![],
        }
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use super::*;
    use rustix::fs::{openat, statat, AtFlags, FileType, Mode, OFlags, Stat};
    use std::{
        fs::File,
        io::Read,
        os::{fd::AsRawFd, unix::fs::MetadataExt},
    };

    fn mount_id(fd: &File) -> Option<u64> {
        let mut text = String::new();
        File::open(format!("/proc/self/fdinfo/{}", fd.as_raw_fd()))
            .ok()?
            .take(4097)
            .read_to_string(&mut text)
            .ok()?;
        if text.len() > 4096 {
            return None;
        }
        let mut ids = text.lines().filter_map(|l| l.strip_prefix("mnt_id:"));
        let id = ids.next()?.trim().parse().ok()?;
        ids.next().is_none().then_some(id)
    }

    fn actual(f: &File) -> Option<Stamp> {
        let m = f.metadata().ok()?;
        Some(Stamp {
            data: (
                m.dev(),
                m.ino(),
                m.mode(),
                m.nlink(),
                m.len(),
                m.ctime(),
                m.ctime_nsec(),
                m.mtime(),
                m.mtime_nsec(),
            ),
            mount: mount_id(f)?,
        })
    }

    fn named(m: Stat) -> (u64, u64, u32, u64, u64, i64, i64, i64, i64) {
        (
            m.st_dev as u64,
            m.st_ino as u64,
            m.st_mode as u32,
            m.st_nlink as u64,
            m.st_size as u64,
            m.st_ctime as i64,
            m.st_ctime_nsec as i64,
            m.st_mtime as i64,
            m.st_mtime_nsec as i64,
        )
    }

    fn rust_path(path: &str) -> bool {
        path.len() <= 4096
            && !path.is_empty()
            && path.split('/').count() <= 16
            && path.split('/').all(|c| {
                !c.is_empty()
                    && !c.starts_with('.')
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            })
            && path.ends_with(".rs")
    }

    fn admitted_path(path: &str, kind: Kind) -> bool {
        if kind == Kind::Rust {
            return rust_path(path);
        }
        if path.is_empty() {
            return kind == Kind::Directory;
        }
        if path.len() > 4096 || path.split('/').count() > 16 {
            return false;
        }
        let components_ok = path
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != ".." && !c.contains(['\0', '\\']));
        if !components_ok {
            return false;
        }
        match kind {
            Kind::Directory | Kind::Csharp => true,
            Kind::CfmlSource => path.len() <= 1024 && path.split('/').all(|c| {
                !c.starts_with('.') && c.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            }) && path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("cfc")),
            Kind::RazorSource | Kind::RazorProject | Kind::RazorBuildMarker => {
                let plain = path.len() <= 1024 && path.split('/').all(|c| {
                    !c.starts_with('.') && c.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
                });
                plain && match kind {
                    Kind::RazorSource => path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("razor") || ext.eq_ignore_ascii_case("cshtml")),
                    Kind::RazorProject => path.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("csproj")),
                    Kind::RazorBuildMarker => matches!(path.rsplit('/').next(), Some("Directory.Build.props" | "Directory.Build.targets")),
                    _ => false,
                }
            },
            Kind::Express => !path.contains('/')
                && !path.chars().any(char::is_control)
                && !path.ends_with(".d.ts")
                && (path.ends_with(".js") || path.ends_with(".ts")),
            Kind::ExpressManifest => path == "package.json",
            Kind::ExpressConfig => matches!(path, "tsconfig.json" | "jsconfig.json"),
            Kind::ArkuiSource => crate::arkts_package::route_source(path),
            Kind::LuauSource => crate::luau_relative::source_path(path),
            Kind::GoSource => crate::go_receivers::cross_source_path(path),
            Kind::SwiftSource => swift_source_path(path),
            Kind::ArkuiConfig => path.rsplit('/').next().is_some_and(crate::arkts_package::route_config_name),
            Kind::Policy => {
                matches!(path.rsplit('/').next(), Some(".gitignore" | ".ignore"))
                    || path == "spannercg.json"
            }
            Kind::GitMarker => path.rsplit('/').next() == Some(".git"),
            Kind::RocketManifest => path == "Cargo.toml",
            Kind::RocketBoundary => matches!(path, ".cargo/config" | ".cargo/config.toml")
                || path.rsplit('/').next() == Some("Cargo.toml"),
            Kind::Rust => false,
        }
    }

    // Only the initial already-admitted file is opened for reading. A later
    // competitor probe opens at most O_PATH handles; no listing or source read.
    fn inspect(
        dir: &Dir,
        path: &str,
        readable: bool,
        kind: Kind,
    ) -> Option<(Observation, Option<File>)> {
        if !admitted_path(path, kind) {
            return None;
        }
        let mut parent = dir.try_clone().ok()?.into_std_file();
        let root = actual(&parent)?;
        let mut transient = vec![root.clone()];
        if path.is_empty() {
            return Some((
                Observation {
                    state: State::Regular,
                    transient,
                },
                Some(parent),
            ));
        }
        let mut parts = path.split('/').peekable();
        while let Some(p) = parts.next() {
            let last = parts.peek().is_none();
            let before = actual(&parent)?;
            let info = match statat(&parent, p, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(m) => m,
                Err(rustix::io::Errno::NOENT) => {
                    if actual(&parent)? != before {
                        return None;
                    }
                    return Some((
                        Observation {
                            state: State::Missing,
                            transient,
                        },
                        None,
                    ));
                }
                Err(_) => return None,
            };
            let typ = FileType::from_raw_mode(info.st_mode);
            let directory = !last
                || kind == Kind::Directory
                || (kind == Kind::GitMarker && typ == FileType::Directory);
            if (directory && typ != FileType::Directory)
                || (!directory && (typ != FileType::RegularFile || info.st_nlink != 1))
            {
                return None;
            }
            let mut flags = OFlags::CLOEXEC | OFlags::NOFOLLOW;
            if last && readable && kind != Kind::Directory {
                flags |= OFlags::RDONLY | OFlags::NONBLOCK;
            } else {
                flags |= OFlags::PATH;
            }
            if directory {
                flags |= OFlags::DIRECTORY;
            }
            let child: File = openat(&parent, p, flags, Mode::empty()).ok()?.into();
            let stamp = actual(&child)?;
            if stamp.data != named(info)
                || stamp.mount != root.mount
                || stamp.data.0 != root.data.0
                || actual(&parent)? != before
            {
                return None;
            }
            transient.push(stamp);
            parent = child;
        }
        Some((
            Observation {
                state: State::Regular,
                transient,
            },
            Some(parent),
        ))
    }

    /// Metadata-only bounded enumeration through the exact held directory.
    /// A named entry is never opened; directory identity is fenced on both sides.
    pub(super) fn directory_names(
        dir: &Dir,
        path: &str,
        limit: usize,
    ) -> Option<(Vec<String>, Observation)> {
        let (before, held) = inspect(dir, path, false, Kind::Directory)?;
        let held = held?;
        let readable: File = openat(
            &held,
            ".",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?
        .into();
        if before.transient.last() != Some(&actual(&readable)?) {
            return None;
        }
        let readable = Dir::from_std_file(readable);
        let mut names = Vec::new();
        for entry in readable.entries().ok()? {
            if names.len() == limit {
                return None;
            }
            names.push(entry.ok()?.file_name().into_string().ok()?);
        }
        if before.transient.last() != Some(&actual(&readable.into_std_file())?)
            || observe(dir, path, Kind::Directory) != before
        {
            return None;
        }
        Some((names, before))
    }

    pub(super) fn observe(dir: &Dir, path: &str, kind: Kind) -> Observation {
        inspect(dir, path, false, kind)
            .map(|(o, _)| o)
            .unwrap_or_else(Observation::unsafe_path)
    }
    pub(super) fn read(
        dir: &Dir,
        path: &str,
        kind: Kind,
        expected: Option<&Observation>,
        limit: u64,
    ) -> Option<(Vec<u8>, SourceStamp)> {
        let (before, file) = inspect(dir, path, true, kind)?;
        if expected.is_some_and(|prior| prior != &before) {
            return None;
        }
        let file = file?;
        let mut bytes = Vec::new();
        if file.metadata().ok()?.len() > limit {
            return None;
        }
        (&file)
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        let after = actual(&file)?;
        if bytes.len() as u64 > limit
            || bytes.len() as u64 != after.data.4
            || before.transient.last() != Some(&after)
            || observe(dir, path, kind) != before
        {
            return None;
        }
        Some((bytes, before))
    }
}
#[cfg(target_os = "linux")]
pub(crate) fn directory_names(
    dir: &Dir,
    path: &str,
    limit: usize,
) -> Option<(Vec<String>, Observation)> {
    sys::directory_names(dir, path, limit)
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn directory_names(
    _: &Dir,
    _: &str,
    _: usize,
) -> Option<(Vec<String>, Observation)> {
    None
}
#[cfg(target_os = "linux")]
pub(crate) fn read_luau(dir: &Dir, path: &str, limit: u64) -> Option<(Vec<u8>, SourceStamp)> {
    sys::read(dir, path, Kind::LuauSource, None, limit)
}
#[cfg(target_os = "linux")]
pub(crate) fn read_go(dir: &Dir, path: &str, limit: u64) -> Option<(Vec<u8>, SourceStamp)> {
    sys::read(dir, path, Kind::GoSource, None, limit)
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn read_go(_: &Dir, _: &str, _: u64) -> Option<(Vec<u8>, SourceStamp)> {
    None
}
/// Root manifest or a direct, canonically named target member only.
pub(crate) fn swift_source_path(path: &str) -> bool {
    if path == "Package.swift" {
        return true;
    }
    let parts: Vec<_> = path.split('/').collect();
    let ["Sources", target, leaf] = parts.as_slice() else { return false };
    let Some(stem) = leaf.strip_suffix(".swift") else { return false };
    let plain = |s: &str| {
        !s.is_empty() && s.len() <= 128
            && s.as_bytes()[0].is_ascii_alphabetic()
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    plain(target) && plain(stem)
}
pub(crate) fn read_swift(dir: &Dir, path: &str, expected: &Observation) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        let limit = if path == "Package.swift" { 65536 } else { 262144 };
        sys::read(dir, path, Kind::SwiftSource, Some(expected), limit)
            .map(|(bytes, _)| bytes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, expected);
        None
    }
}
pub(crate) fn read(dir: &Dir, path: &str, kind: Kind) -> Option<(Vec<u8>, SourceStamp)> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, path, kind, None, crate::corpus::SOURCE_LIMIT)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, kind);
        None
    }
}
/// The admitted root manifest is read once with its own tighter bound, using
/// the same held device, full leaf identity and mount proof as source bytes.
pub(crate) fn read_rocket_manifest(dir: &Dir, limit: u64) -> Option<(Vec<u8>, Observation)> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, "Cargo.toml", Kind::RocketManifest, None, limit)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, limit);
        None
    }
}
/// Express uses the same held manifest read with its own tighter bound.
pub(crate) fn read_express_manifest(dir: &Dir, limit: u64) -> Option<(Vec<u8>, Observation)> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, "package.json", Kind::ExpressManifest, None, limit)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, limit);
        None
    }
}
pub(crate) fn read_express(dir: &Dir, path: &str, expected: &Observation) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, path, Kind::Express, Some(expected), crate::corpus::SOURCE_LIMIT)
            .map(|(bytes, _)| bytes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, expected);
        None
    }
}
pub(crate) fn read_cfml(dir: &Dir, path: &str, expected: &Observation, limit: u64) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, path, Kind::CfmlSource, Some(expected), limit).map(|(bytes, _)| bytes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, expected, limit);
        None
    }
}
pub(crate) fn read_razor(dir: &Dir, path: &str, kind: Kind, expected: &Observation, limit: u64) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        if !matches!(kind, Kind::RazorSource | Kind::RazorProject) { return None; }
        sys::read(dir, path, kind, Some(expected), limit).map(|(bytes, _)| bytes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, kind, expected, limit);
        None
    }
}
pub(crate) fn read_csharp(dir: &Dir, path: &str, expected: &Observation) -> Option<Vec<u8>> {
    #[cfg(target_os = "linux")]
    {
        sys::read(dir, path, Kind::Csharp, Some(expected), crate::corpus::SOURCE_LIMIT)
            .map(|(bytes, _)| bytes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, expected);
        None
    }
}
pub(crate) fn observe(dir: &Dir, path: &str, kind: Kind) -> Observation {
    #[cfg(target_os = "linux")]
    {
        sys::observe(dir, path, kind)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (dir, path, kind);
        Observation::unsafe_path()
    }
}

impl Observation {
    /// Bind an already-read root TypeScript leaf to this exact admission
    /// observation; compare the root and source descriptors, including mount.
    #[cfg(target_os = "linux")]
    pub(crate) fn matches_root_source(
        &self,
        stamps: [(u64, u64, u32, u64, u64, i64, i64, i64, i64); 2],
        mount: u64,
    ) -> bool {
        self.state == State::Regular
            && self.transient.len() == stamps.len()
            && self.transient.iter().zip(stamps).all(|(s, data)| {
                s.data == data && s.mount == mount
            })
    }

    /// The original scanner's named metadata and the held leaf must agree.
    pub(crate) fn matches_entry(&self, meta: &cap_std::fs::Metadata) -> bool {
        #[cfg(target_os = "linux")]
        {
            use cap_std::fs::MetadataExt;
            self.state == State::Regular
                && self.transient.last().is_some_and(|s| {
                    s.data
                        == (
                            meta.dev(),
                            meta.ino(),
                            meta.mode(),
                            meta.nlink(),
                            meta.len(),
                            meta.ctime(),
                            meta.ctime_nsec(),
                            meta.mtime(),
                            meta.mtime_nsec(),
                        )
                })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = meta;
            false
        }
    }
}
