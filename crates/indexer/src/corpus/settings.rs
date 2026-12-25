//! Effective checkout policy. Only the fixed file below the caller's directory is read.
use super::{matcher, SETTINGS};
use anyhow::{anyhow, ensure, Context, Result};
use cap_std::fs::Dir;
use serde::de::{Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{ErrorKind, Read};
use std::path::Path;

#[derive(Default, Debug)]
pub struct ProjectPolicy {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_ignored: Vec<String>,
    /// Canonical lowercase keys, each including exactly one leading dot.
    pub extensions: BTreeMap<String, String>,
    pub(super) value_references: Option<bool>,
    repo_id: Option<String>,
}

const MAX_RULES: usize = 4096;
const MAX_RULE_BYTES: usize = 4096;
const MAX_EXTENSIONS: usize = 256;
fn suffix(raw: &str) -> Option<String> {
    let v = raw.trim();
    let v = v.strip_prefix('.').unwrap_or(v);
    if v.is_empty()
        || v.len() > 128
        || !v
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'+'))
    {
        return None;
    }
    Some(format!(".{}", v.to_ascii_lowercase()))
}

/// Enforce the item limit while decoding rather than allocating a vector for the whole array.
struct Rules(Vec<String>);
impl<'de> Deserialize<'de> for Rules {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Array;
        impl<'de> Visitor<'de> for Array {
            type Value = Rules;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an array of bounded gitignore patterns")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Rules, A::Error> {
                let mut rules = Vec::new();
                while let Some(rule) = a.next_element::<String>()? {
                    if rules.len() >= MAX_RULES
                        || rule.len() > MAX_RULE_BYTES
                        || rule.contains(['\n', '\r', '\0'])
                    {
                        return Err(A::Error::custom("invalid or excessive project rules"));
                    }
                    rules.push(rule);
                }
                Ok(Rules(rules))
            }
        }
        d.deserialize_seq(Array)
    }
}

struct Extensions(BTreeMap<String, String>);
impl<'de> Deserialize<'de> for Extensions {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Extensions;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("extension overrides")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Extensions, A::Error> {
                let mut out = BTreeMap::new();
                while let Some((raw, lang)) = a.next_entry::<String, String>()? {
                    let ext =
                        suffix(&raw).ok_or_else(|| A::Error::custom("invalid extension key"))?;
                    if out.len() >= MAX_EXTENSIONS
                        || !cg_extract::supported_languages().any(|id| id == lang)
                        || out.insert(ext, lang).is_some()
                    {
                        return Err(A::Error::custom(
                            "unsupported, duplicate or excessive extension override",
                        ));
                    }
                }
                Ok(Extensions(out))
            }
        }
        d.deserialize_map(Object)
    }
}
impl<'de> Deserialize<'de> for ProjectPolicy {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = ProjectPolicy;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("one project settings object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<ProjectPolicy, A::Error> {
                let mut p = ProjectPolicy::default();
                let mut seen = BTreeSet::new();
                while let Some(key) = a.next_key::<String>()? {
                    if seen.len() >= 4096 || !seen.insert(key.clone()) {
                        return Err(A::Error::custom("too many or duplicate project keys"));
                    }
                    match key.as_str() {
                        "include" => p.include = a.next_value::<Rules>()?.0,
                        "exclude" => p.exclude = a.next_value::<Rules>()?.0,
                        "includeIgnored" => p.include_ignored = a.next_value::<Rules>()?.0,
                        "extensions" => p.extensions = a.next_value::<Extensions>()?.0,
                        "valueReferences" => p.value_references = a.next_value()?,
                        "repoId" => p.repo_id = a.next_value()?,
                        _ => {
                            a.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(p)
            }
        }
        d.deserialize_map(Object)
    }
}

impl ProjectPolicy {
    /// Validates the checkout policy without normalizing gitignore rule bytes or reordering rules.
    /// No source files, language servers, or private unknown values are accessed.
    pub fn parse(text: &str) -> Result<Self> {
        ensure!(
            text.len() <= SETTINGS as usize,
            "project configuration too large"
        );
        let p: Self = serde_json::from_str(text)
            .map_err(|_| anyhow!("invalid or ambiguous project settings; no changes published"))?;
        let lists = [&p.include, &p.exclude, &p.include_ignored];
        ensure!(
            lists.iter().map(|v| v.len()).sum::<usize>() <= MAX_RULES,
            "too many project rules"
        );
        for list in lists {
            matcher(Path::new("."), list).map_err(|_| anyhow!("invalid project ignore pattern"))?;
        }
        Ok(p)
    }
    pub(super) fn repo_id(self) -> Option<String> {
        self.repo_id
    }
    pub(super) fn load(dir: &Dir) -> Result<Self> {
        let Some(bytes) = read_project_leaf(dir, ProjectLeaf::Settings, SETTINGS, || {})? else {
            return Ok(Self::default());
        };
        let text = std::str::from_utf8(&bytes).context("project config must be valid UTF-8")?;
        Self::parse(text).context("invalid spannercg.json; no changes published")
    }
}

/// Only these compile-time paths, never a request-supplied filename.
#[derive(Clone, Copy)]
pub(crate) enum ProjectLeaf {
    Settings,
    CompileCommands,
    OhPackage,
    GoMod,
    PackageJson,
    PyProject,
}
fn open_project_leaf(dir: &Dir, leaf: ProjectLeaf) -> Result<Option<std::fs::File>> {
    let name = match leaf {
        ProjectLeaf::Settings => "spannercg.json",
        ProjectLeaf::CompileCommands => "compile_commands.json",
        ProjectLeaf::OhPackage => "oh-package.json5",
        ProjectLeaf::GoMod => "go.mod",
        ProjectLeaf::PackageJson => "package.json",
        ProjectLeaf::PyProject => "pyproject.toml",
    };
    #[cfg(unix)]
    let opened: std::io::Result<std::fs::File> = {
        use rustix::fs::{openat, Mode, OFlags};
        openat(
            dir,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map(std::fs::File::from)
        .map_err(Into::into)
    };
    #[cfg(windows)]
    let opened: std::io::Result<std::fs::File> = {
        use cap_std::fs::{OpenOptions, OpenOptionsExt};
        // FILE_FLAG_OPEN_REPARSE_POINT opens the link itself, never its target.
        dir.open_with(
            name,
            OpenOptions::new().read(true).custom_flags(0x0020_0000),
        )
        .map(|f| f.into_std())
    };
    #[cfg(not(any(unix, windows)))]
    let opened: std::io::Result<std::fs::File> = match dir.symlink_metadata(name) {
        Err(e) if e.kind() == ErrorKind::NotFound => Err(e),
        _ => anyhow::bail!("confined project config unsupported on this platform"),
    };
    let f = match opened {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).context("cannot open the fixed project config safely"),
    };
    Ok(Some(f))
}

#[derive(PartialEq, Eq)]
struct Stamp {
    volume: u64,
    index: u64,
    len: u64,
    changed: (i64, i64),
    written: (u64, i64),
}
fn stamp(f: &std::fs::File, max: u64) -> Result<Stamp> {
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.len() <= max,
        "fixed project input must be regular and within its byte limit"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(m.nlink() == 1, "refusing linked fixed project input");
        Ok(Stamp {
            volume: m.dev(),
            index: m.ino(),
            len: m.len(),
            changed: (m.ctime(), m.ctime_nsec()),
            written: (m.mtime() as u64, m.mtime_nsec()),
        })
    }
    #[cfg(windows)]
    {
        let i = winapi_util::file::information(f)?;
        ensure!(
            i.number_of_links() == 1 && i.file_attributes() & 0x400 == 0,
            "refusing linked or redirected fixed project input"
        );
        Ok(Stamp {
            volume: i.volume_serial_number(),
            index: i.file_index(),
            len: m.len(),
            changed: (0, 0),
            written: (i.last_write_time().context("missing file timestamp")?, 0),
        })
    }
    #[cfg(not(any(unix, windows)))]
    {
        anyhow::bail!("confined project config unsupported on this platform")
    }
}

/// Read from one bounded handle; reject a changed file or a different entry under the held
/// directory at validation time. This does not freeze unrelated checkout contents.
pub(crate) fn read_project_leaf(
    dir: &Dir,
    leaf: ProjectLeaf,
    max: u64,
    after_read: impl FnOnce(),
) -> Result<Option<Vec<u8>>> {
    let named = || open_project_leaf(dir, leaf);
    let Some(f) = named()? else { return Ok(None) };
    let before = stamp(&f, max)?;
    let mut bytes = Vec::new();
    (&f).take(max.saturating_add(1)).read_to_end(&mut bytes)?;
    after_read();
    ensure!(
        bytes.len() as u64 == before.len
            && stamp(&f, max)? == before
            && stamp(
                &named()?.context("project input is no longer present")?,
                max
            )? == before,
        "fixed project input changed; retry"
    );
    Ok(Some(bytes))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn config_bytes_are_not_accepted_after_an_in_place_write_or_a_same_size_replacement() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("spannercg.json");
        let replacement = t.path().join("next");
        let d = Dir::open_ambient_dir(t.path(), cap_std::ambient_authority()).unwrap();
        std::fs::write(&f, b"{}").unwrap();
        let read = |after: &dyn Fn()| read_project_leaf(&d, ProjectLeaf::Settings, SETTINGS, after);
        let write_same_length = || {
            std::fs::write(&f, b"[]").unwrap();
            std::fs::File::open(&f)
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH)
                .unwrap();
        };
        assert!(read(&write_same_length).is_err());
        std::fs::write(&replacement, b"{}").unwrap();
        assert!(read(&|| std::fs::rename(&replacement, &f).unwrap()).is_err());
        assert_eq!(read(&|| {}).unwrap(), Some(b"{}".to_vec()));
    }
}
