//! Conventional, package-qualified Astro file routes. This is source navigation,
//! not observed deployment, base URL, execution or an inferred handler call.
use super::{metadata, valid_path};
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{GraphFile, Node};
use serde::Serialize;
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
    Ok(super::manifest::probe(dir, root, "astro")? == Some(true))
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
