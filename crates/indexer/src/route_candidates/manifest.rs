//! Package-ownership evidence only. No package scripts, version solving,
//! dependencies outside the local checkout, or source nodes are involved.
use anyhow::{ensure, Result};
use cap_std::fs::Dir;
use cg_core::GraphFile;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize, Default)]
struct Deps {
    react: Option<String>,
    astro: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    dependencies: Option<Deps>,
    dev_dependencies: Option<Deps>,
}
fn version(s: &str) -> bool {
    if s == "*" {
        return true;
    }
    let mut parts = s.strip_prefix(['^', '~']).unwrap_or(s).split('.');
    (0..3).all(|_| {
        parts.next().is_some_and(|p| {
            !p.is_empty()
                && (p == "0" || !p.starts_with('0'))
                && p.bytes().all(|c| c.is_ascii_digit())
                && p.parse::<u32>().is_ok()
        })
    }) && parts.next().is_none()
}
fn declares(bytes: &[u8], name: &str) -> bool {
    let Ok(m) = serde_json::from_slice::<Manifest>(bytes) else {
        return false;
    };
    let v: Vec<_> = [m.dependencies, m.dev_dependencies]
        .into_iter()
        .flatten()
        .filter_map(|d| match name {
            "astro" => d.astro,
            "react" => d.react,
            _ => None,
        })
        .collect();
    !v.is_empty() && v.iter().all(|s| version(s))
}
// None denotes an absent manifest. Unsafe or invalid entries are *boundaries*,
// not an invitation to inherit a parent package.
pub(super) fn probe(dir: &Dir, root: &str, name: &str) -> Result<Option<bool>> {
    probe_declaration(dir, root, "package.json", |bytes| declares(bytes, name))
}
#[cfg(not(unix))]
pub(crate) fn probe_declaration(
    _: &Dir,
    _: &str,
    _: &str,
    _: impl Fn(&[u8]) -> bool,
) -> Result<Option<bool>> {
    Ok(Some(false))
}
#[cfg(unix)]
pub(crate) fn probe_declaration(
    dir: &Dir,
    root: &str,
    path: &str,
    accepts: impl Fn(&[u8]) -> bool,
) -> Result<Option<bool>> {
    use cap_std::fs::{MetadataExt, OpenOptions, OpenOptionsExt};
    use std::io::{ErrorKind, Read};
    let mut owner = dir.try_clone()?;
    for part in root.split('/').filter(|c| !c.is_empty()) {
        if matches!(part, "." | "..") {
            return Ok(Some(false));
        }
        let mut o = OpenOptions::new();
        o.read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_NONBLOCK);
        let child = match owner.open_with(part, &o) {
            Ok(v) => v,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                return Ok(Some(false))
            }
            Err(e) => return Err(e.into()),
        };
        owner = Dir::from_std_file(child.into_std());
    }

    let observed = match owner.symlink_metadata(path) {
        Ok(m) if m.is_file() && m.nlink() == 1 && m.len() <= 1024 * 1024 => m,
        Ok(_) => return Ok(Some(false)),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut o = OpenOptions::new();
    o.read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let mut f = owner.open_with(path, &o)?;
    let key = |m: &cap_std::fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.nlink(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        )
    };
    if key(&f.metadata()?) != key(&observed) {
        return Ok(Some(false));
    }
    let mut bytes = Vec::new();
    (&mut f).take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
    Ok(Some(
        bytes.len() as u64 == observed.len()
            && key(&f.metadata()?) == key(&observed)
            && key(&owner.symlink_metadata(path)?) == key(&observed)
            && accepts(&bytes),
    ))
}
#[derive(Deserialize, Serialize)]
pub(crate) struct DeclaredFramework {
    name: String,
    basis: String,
    manifest: String,
}
pub(crate) fn declared_frameworks(
    dir: &Dir,
    files: &[GraphFile],
) -> Result<Vec<DeclaredFramework>> {
    let mut cache = BTreeMap::<&str, Option<bool>>::new();
    let mut roots = BTreeSet::new();
    for f in files.iter().filter(|f| {
        matches!(
            f.language.as_str(),
            "javascript" | "typescript" | "tsx" | "jsx"
        ) && super::valid_path(&f.path)
    }) {
        let mut root = f.path.rsplit_once('/').map_or("", |x| x.0);
        loop {
            let v = if let Some(v) = cache.get(root) {
                *v
            } else {
                let v = probe(dir, root, "react")?;
                cache.insert(root, v);
                v
            };
            if let Some(ok) = v {
                if ok {
                    roots.insert(root);
                    ensure!(
                        roots.len() <= 1024,
                        "declared framework evidence exceeds package budget"
                    );
                }
                break;
            }
            if root.is_empty() {
                break;
            }
            root = root.rsplit_once('/').map_or("", |x| x.0);
        }
    }
    Ok(roots
        .into_iter()
        .map(|r| DeclaredFramework {
            name: "react".into(),
            basis: "declaredDependency".into(),
            manifest: if r.is_empty() {
                "package.json".into()
            } else {
                format!("{r}/package.json")
            },
        })
        .collect())
}
