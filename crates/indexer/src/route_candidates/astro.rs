//! Conventional, package-qualified Astro file routes. This is source navigation,
//! not observed deployment, base URL, execution or an inferred handler call.
use super::{metadata, valid_path};
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{GraphFile, Node};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn convention(path: &str) -> Option<(&str, String)> {
    if !valid_path(path) {
        return None;
    }
    let (root, rel) = path
        .strip_prefix("src/pages/")
        .map(|p| ("", p))
        .or_else(|| path.rsplit_once("/src/pages/"))?;
    let (body, ext) = rel.rsplit_once('.')?;
    if !matches!(ext, "astro" | "ts" | "js" | "mjs")
        || body.ends_with(".config")
        || body.ends_with(".d")
    {
        return None;
    }
    let mut rendered = Vec::new();
    for x in body.split('/') {
        if x.starts_with(['_', '.']) || x.is_empty() {
            return None;
        }
        let param = x.strip_prefix('[').and_then(|p| p.strip_suffix(']'));
        let v = if let Some(mut name) = param {
            let prefix = if let Some(t) = name.strip_prefix("...") {
                name = t;
                "*"
            } else {
                ":"
            };
            if !crate::resolution::ident(name) {
                return None;
            }
            format!("{prefix}{name}")
        } else {
            if !x
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-~".contains(&b))
            {
                return None;
            }
            x.into()
        };
        rendered.push(v);
    }
    if rendered.last().is_some_and(|s| s == "index") {
        rendered.pop();
    }
    Some((root, format!("/{}", rendered.join("/"))))
}
pub(super) fn node(path: &str, name: String) -> Node {
    Node {
        id: cg_kernel::node_id(path, "route", &format!("astro:{name}"), 1),
        kind: "route".into(),
        qualified_name: format!("{path}::route:{name}"),
        name,
        file_path: path.into(),
        language: cg_extract::detect_language(path, "")
            .unwrap_or("astro")
            .into(),
        start_line: 1,
        end_line: 1,
        metadata: metadata("astro"),
        ..Node::default()
    }
}
fn pattern(name: &str) -> String {
    name.split('/')
        .map(|s| match s.as_bytes().first() {
            Some(b':') => ":",
            Some(b'*') => "*",
            _ => s,
        })
        .collect::<Vec<_>>()
        .join("/")
}
#[derive(Default, Deserialize)]
struct Deps {
    astro: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    dependencies: Option<Deps>,
    dev_dependencies: Option<Deps>,
}
fn named_dependency(p: &[u8]) -> bool {
    let Ok(m) = serde_json::from_slice::<Manifest>(p) else {
        return false;
    };
    let versions: Vec<_> = [m.dependencies, m.dev_dependencies]
        .into_iter()
        .flatten()
        .filter_map(|d| d.astro)
        .collect();
    !versions.is_empty()
        && versions.iter().all(|s| {
            // Only conventional registry versions/ranges. A dependency key aliasing
            // another package (npm:other), local file, git or workspace isn't proof.
            if s == "*" {
                return true;
            }
            let v = s.strip_prefix(['^', '~']).unwrap_or(s);
            let mut numbers = v.split('.');
            (0..3).all(|_| {
                numbers.next().is_some_and(|p| {
                    !p.is_empty()
                        && (p == "0" || !p.starts_with('0'))
                        && p.bytes().all(|b| b.is_ascii_digit())
                        && p.parse::<u32>().is_ok()
                })
            }) && numbers.next().is_none()
        })
}
#[cfg(unix)]
fn present(dir: &Dir, p: &Path) -> Result<bool> {
    match dir.symlink_metadata(p) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
// The four distributable targets are Unix and support stable inode identity.
// Other targets can inspect fragments, but must not publish from unverified handles.
#[cfg(not(unix))]
fn qualified(_dir: &Dir, _root: &str) -> Result<bool> {
    Ok(false)
}
#[cfg(unix)]
fn qualified(dir: &Dir, root: &str) -> Result<bool> {
    let base = Path::new(root);
    for config in [
        "astro.config.mjs",
        "astro.config.js",
        "astro.config.ts",
        "astro.config.mts",
        "astro.config.cjs",
        "astro.config.cts",
    ] {
        if present(dir, &base.join(config))? {
            return Ok(false);
        }
    }
    use cap_std::fs::{MetadataExt, OpenOptionsExt};
    use std::io::Read;
    let p = base.join("package.json");
    let observed = match dir.symlink_metadata(&p) {
        Ok(m) if m.is_file() && m.nlink() == 1 && m.len() <= 1024 * 1024 => m,
        Ok(_) => return Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let mut opts = cap_std::fs::OpenOptions::new();
    opts.read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let mut f = dir.open_with(&p, &opts)?;
    let same = |m: &cap_std::fs::Metadata| {
        m.is_file()
            && m.nlink() == 1
            && (
                m.dev(),
                m.ino(),
                m.len(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            ) == (
                observed.dev(),
                observed.ino(),
                observed.len(),
                observed.mtime(),
                observed.mtime_nsec(),
                observed.ctime(),
                observed.ctime_nsec(),
            )
    };
    if !same(&f.metadata()?) {
        return Ok(false);
    }
    let mut bytes = Vec::new();
    (&mut f).take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
    Ok(bytes.len() as u64 == observed.len()
        && same(&f.metadata()?)
        && same(&dir.symlink_metadata(&p)?)
        && named_dependency(&bytes))
}
/// Compact semantic manifest state is framed into every relevant revision.
#[derive(Serialize)]
pub(crate) struct AstroPages {
    scopes: BTreeMap<String, bool>,
}
impl AstroPages {
    pub(crate) fn load(dir: &Dir, files: &[GraphFile]) -> Result<Self> {
        let mut scopes = BTreeMap::new();
        for f in files {
            if let Some((root, _)) = convention(&f.path) {
                if !scopes.contains_key(root) {
                    scopes.insert(root.into(), qualified(dir, root)?);
                }
            }
        }
        Ok(Self { scopes })
    }
    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        modules: &crate::es_modules::Modules,
    ) {
        let candidates: Vec<_> = files
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let (root, name) = convention(&f.path)?;
                (self.scopes.get(root) == Some(&true)).then(|| (i, root.to_owned(), name))
            })
            .collect();
        let mut census = BTreeMap::new();
        for (_, root, name) in &candidates {
            *census.entry((root, pattern(name))).or_insert(0usize) += 1;
        }
        for (i, root, name) in &candidates {
            let f = &mut files[*i];
            if covered.contains(f.path.as_str()) || census[&(root, pattern(name))] != 1 {
                continue;
            }
            // A script file with no exported endpoint is only a lexical candidate.
            if f.language != "astro" {
                let Some(module) = modules.0.get(&f.path) else {
                    continue;
                };
                let Some(file) = f.nodes.iter().find(|n| n.kind == "file") else {
                    continue;
                };
                let top: BTreeSet<_> = f
                    .edges
                    .iter()
                    .filter(|e| e.kind == "contains" && e.source == file.id)
                    .map(|e| e.target.as_str())
                    .collect();
                if ![
                    "GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS", "ALL",
                ]
                .iter()
                .any(|name| {
                    module.exports_own_name(name) && {
                        let mut nodes = f
                            .nodes
                            .iter()
                            .filter(|n| n.name == *name && top.contains(n.id.as_str()));
                        nodes.next().is_some_and(|n| n.kind == "function") && nodes.next().is_none()
                    }
                }) {
                    continue;
                }
            }
            let mut n = node(&f.path, name.clone());
            n.metadata = serde_json::json!({"framework":"astro","scope":"defaultFileConvention","registrationVerified":false,"packageManifest":if root.is_empty(){"package.json".to_owned()}else{format!("{root}/package.json")}});
            if !f.nodes.iter().any(|existing| existing.id == n.id) {
                f.nodes.push(n);
            }
        }
    }
}
