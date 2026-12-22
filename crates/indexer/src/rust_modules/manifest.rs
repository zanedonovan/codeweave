//! Read Cargo declarations, never run Cargo, build scripts or a network resolver.
use anyhow::Result;
use cap_std::fs::Dir;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
use toml_edit::{DocumentMut, Item};
#[derive(Default)]
pub(super) struct Projects {
    pub owner: BTreeMap<String, String>,
    pub manifests: BTreeMap<String, Package>,
    pub hashes: BTreeMap<String, String>,
}
#[derive(Default)]
pub(super) struct Package {
    pub library: Option<(String, String)>, // crate name, repository-relative source
    pub package: String,
    blocked_external: BTreeSet<String>,
    pub roots: BTreeSet<String>,
    pub dev_roots: BTreeSet<String>,
    pub deps: BTreeMap<String, Vec<Dep>>,
}
#[derive(Clone)]
pub(super) struct Dep {
    pub rename: bool,
    pub package: String,
    pub dir: String,
    pub dev: bool,
}
pub(super) fn join(base: &str, tail: &str) -> Option<String> {
    if tail.contains('\\') || tail.contains(':') || tail.starts_with('/') {
        return None;
    }
    let mut parts = Vec::new();
    for x in Path::new(base).join(tail).components() {
        match x {
            Component::Normal(s) => parts.push(s.to_str()?.to_owned()),
            Component::CurDir => (),
            Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    Some(parts.join("/"))
}
fn clean_name(s: &str) -> Option<String> {
    let s = s.replace('-', "_");
    super::ident(&s).then_some(s)
}
fn in_dir(p: &str, d: &str) -> Option<String> {
    let p = Path::new(p).strip_prefix(d).ok()?;
    Some(p.to_str()?.to_string())
}
fn nearest<'a>(path: &str, keys: &'a BTreeMap<String, Option<DocumentMut>>) -> Option<&'a str> {
    Path::new(path)
        .ancestors()
        .skip(1)
        .filter_map(|p| p.to_str())
        .find_map(|p| keys.get_key_value(p).map(|(s, _)| s.as_str()))
}
fn root_opt(dir: &str, t: &str) -> Option<String> {
    let r = join(dir, t)?;
    in_dir(&r, dir)?;
    r.ends_with(".rs").then_some(r)
}
fn dependency(dir: &str, alias: &str, i: &Item, dev: bool) -> Option<Dep> {
    if i.get("optional").and_then(Item::as_bool) == Some(true)
        || i.get("git").is_some()
        || i.get("registry").is_some()
    {
        return None;
    }
    Some(Dep {
        dir: join(dir, i.get("path")?.as_str()?)?,
        package: i
            .get("package")
            .and_then(Item::as_str)
            .unwrap_or(alias)
            .into(),
        rename: i.get("package").is_some(),
        dev,
    })
}
fn workspace<'a>(
    dir: &str,
    docs: &'a BTreeMap<String, Option<DocumentMut>>,
) -> Option<(&'a str, &'a Item)> {
    for p in Path::new(dir).ancestors() {
        let name = p.to_str()?;
        let Some((key, Some(doc))) = docs.get_key_value(name) else {
            continue;
        };
        let Some(ws) = doc.get("workspace") else {
            continue;
        };
        if dir == key {
            return Some((key, ws));
        }
        let is_match = |node: &Item| -> bool {
            node.as_array().is_some_and(|a| {
                a.iter().filter_map(|v| v.as_str()).any(|s| {
                    globset::GlobBuilder::new(s)
                        .literal_separator(true)
                        .build()
                        .is_ok_and(|g| {
                            g.compile_matcher()
                                .is_match(in_dir(dir, key).unwrap_or_default())
                        })
                })
            })
        };
        return (ws.get("members").is_some_and(is_match)
            && !ws.get("exclude").is_some_and(is_match))
        .then_some((key, ws));
    }
    None
}
/// Cargo's ordinary example forms, without evaluating feature flags or asking Cargo to build.
/// An explicit target of the same name replaces automatic discovery; ambiguous candidates and
/// a disabled explicit target never silently fall back to another source file.
fn example_roots(
    dir: &str,
    doc: &DocumentMut,
    pkg: &Item,
    paths: &BTreeSet<&str>,
) -> BTreeSet<String> {
    let mut automatic = BTreeMap::<String, BTreeSet<String>>::new();
    for &file in paths {
        let Some(rel) = in_dir(file, dir) else {
            continue;
        };
        let parts: Vec<_> = rel.split('/').collect();
        let name = match &parts[..] {
            ["examples", f] => f.strip_suffix(".rs"),
            ["examples", n, "main.rs"] => Some(*n),
            _ => None,
        };
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            automatic.entry(n.into()).or_default().insert(file.into());
        }
    }
    let mut explicit = BTreeMap::<String, Vec<Option<String>>>::new();
    if let Some(rows) = doc.get("example") {
        let Some(rows) = rows.as_array_of_tables() else {
            return BTreeSet::new();
        };
        for row in rows.iter() {
            let Some(name) = row.get("name").and_then(Item::as_str) else {
                return BTreeSet::new();
            };
            let ungated = row
                .get("required-features")
                .is_none_or(|i| i.as_array().is_some_and(|a| a.is_empty()));
            let target = if !ungated || row.contains_key("crate-type") {
                None
            } else if let Some(path) = row.get("path") {
                path.as_str()
                    .and_then(|s| root_opt(dir, s))
                    .filter(|p| paths.contains(p.as_str()))
            } else {
                automatic
                    .get(name)
                    .filter(|v| v.len() == 1)
                    .and_then(|v| v.first().cloned())
            };
            explicit.entry(name.into()).or_default().push(target);
        }
    }
    let mut admitted = BTreeSet::new();
    for (name, candidates) in explicit {
        automatic.remove(&name);
        if let [Some(root)] = &candidates[..] {
            admitted.insert(root.clone());
        }
    }
    if pkg
        .get("autoexamples")
        .is_none_or(|i| i.as_bool() == Some(true))
    {
        admitted.extend(automatic.into_values().filter(|v| v.len() == 1).flatten());
    }
    admitted
}

impl Projects {
    pub fn read(dir: &Dir, files: impl Iterator<Item = String>) -> Result<Self> {
        let files: Vec<_> = files.collect();
        let mut docs = BTreeMap::<String, Option<DocumentMut>>::new();
        let mut seen = BTreeSet::new();
        let mut out = Self::default();
        for f in &files {
            for parent in Path::new(f).ancestors().skip(1) {
                let Some(project) = parent.to_str() else {
                    continue;
                };
                if !seen.insert(project.to_string()) {
                    continue;
                }
                let p = parent.join("Cargo.toml");
                match dir.symlink_metadata(&p) {
                    Ok(m) if m.is_file() => {
                        let content = crate::corpus::optional_text(dir, &p)?;
                        let parsed = content.as_deref().and_then(|v| v.parse().ok());
                        out.hashes.insert(
                            project.into(),
                            format!(
                                "{:x}",
                                Sha256::digest(content.as_deref().unwrap_or("").as_bytes())
                            ),
                        );
                        docs.insert(project.into(), parsed);
                    }
                    Ok(_) => {
                        docs.insert(project.into(), None);
                        out.hashes.insert(project.into(), "not-regular".into());
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                    Err(e) => return Err(e.into()),
                }
            }
        }
        for f in &files {
            if let Some(o) = nearest(f, &docs) {
                out.owner.insert(f.clone(), o.into());
            }
        }
        let mut by_project = BTreeMap::<&str, Vec<&str>>::new();
        for (f, d) in &out.owner {
            by_project.entry(d).or_default().push(f);
        }
        for (d, doc) in &docs {
            let Some(doc) = doc else { continue };
            let Some(pkg) = doc.get("package") else {
                continue;
            };
            let Some(name) = pkg.get("name").and_then(Item::as_str) else {
                continue;
            };
            let ws = workspace(d, &docs);
            let edition = pkg.get("edition").and_then(Item::as_str).or_else(|| {
                pkg.get("edition")
                    .and_then(|i| i.get("workspace"))
                    .and_then(Item::as_bool)
                    .filter(|&b| b && pkg.get("workspace").is_none())
                    .and_then(|_| ws?.1.get("package")?.get("edition")?.as_str())
            });
            // The extern prelude and relative use rules differ in the 2015 edition.
            if !matches!(edition, Some("2018" | "2021" | "2024")) {
                continue;
            }
            let library = doc.get("lib");
            let mut p = Package {
                package: name.into(),
                ..Default::default()
            };
            let paths: BTreeSet<&str> = by_project
                .get(d.as_str())
                .into_iter()
                .flatten()
                .copied()
                .collect();
            if let (Some(n), Some(root)) = (
                clean_name(
                    library
                        .and_then(|l| l.get("name"))
                        .and_then(Item::as_str)
                        .unwrap_or(name),
                ),
                root_opt(
                    d,
                    library
                        .and_then(|l| l.get("path"))
                        .and_then(Item::as_str)
                        .unwrap_or("src/lib.rs"),
                ),
            ) {
                if paths.contains(root.as_str())
                    && (library.is_some()
                        || pkg.get("autolib").and_then(Item::as_bool) != Some(false))
                {
                    p.roots.insert(root.clone());
                    p.library = Some((n, root));
                }
            }
            for f in &paths {
                let Some(rel) = in_dir(f, d) else { continue };
                let parts: Vec<_> = rel.split('/').collect();
                let default_test = matches!(&parts[..],["tests",n] if n.ends_with(".rs"))
                    || matches!(&parts[..], ["tests", _, "main.rs"]);
                let default_bin = rel == "src/main.rs"
                    || matches!(&parts[..],["src","bin",n] if n.ends_with(".rs"))
                    || matches!(&parts[..], ["src", "bin", _, "main.rs"]);
                if (default_bin && pkg.get("autobins").and_then(Item::as_bool) != Some(false))
                    || (default_test && pkg.get("autotests").and_then(Item::as_bool) != Some(false))
                {
                    p.roots.insert(f.to_string());
                    if default_test {
                        p.dev_roots.insert(f.to_string());
                    }
                }
            }
            let mut gated = BTreeSet::new();
            for k in ["test", "bin"] {
                if let Some(arr) = doc.get(k).and_then(Item::as_array_of_tables) {
                    for tbl in arr.iter() {
                        if tbl
                            .get("required-features")
                            .and_then(Item::as_array)
                            .is_some_and(|a| !a.is_empty())
                        {
                            if let Some(path) = tbl
                                .get("path")
                                .and_then(Item::as_str)
                                .and_then(|path| root_opt(d, path))
                            {
                                gated.insert(path);
                            }
                            if let Some(name) = tbl
                                .get("name")
                                .and_then(Item::as_str)
                                .filter(|n| !n.contains('/'))
                            {
                                let base = if k == "bin" { "src/bin" } else { "tests" };
                                for tail in [
                                    format!("{base}/{name}.rs"),
                                    format!("{base}/{name}/main.rs"),
                                ] {
                                    if let Some(path) = root_opt(d, &tail) {
                                        gated.insert(path);
                                    }
                                }
                                if k == "bin" && name == p.package {
                                    if let Some(path) = root_opt(d, "src/main.rs") {
                                        gated.insert(path);
                                    }
                                }
                            }
                            continue;
                        }
                        if let Some(r) = tbl
                            .get("path")
                            .and_then(Item::as_str)
                            .and_then(|path| root_opt(d, path))
                            .filter(|r| paths.contains(r.as_str()))
                        {
                            p.roots.insert(r.clone());
                            if k == "test" {
                                p.dev_roots.insert(r);
                            }
                        }
                    }
                }
            }
            for path in &gated {
                p.roots.remove(path);
                p.dev_roots.remove(path);
            }
            for path in example_roots(d, doc, pkg, &paths) {
                // A multiply-declared source is not proof dev dependencies are in scope.
                if p.roots.insert(path.clone()) {
                    p.dev_roots.insert(path);
                }
            }
            if let Some(targets) = doc.get("target").and_then(Item::as_table_like) {
                for (_, target) in targets.iter() {
                    for k in ["dependencies", "dev-dependencies"] {
                        if let Some(tbl) = target.get(k).and_then(Item::as_table_like) {
                            for (name, _) in tbl.iter() {
                                if let Some(n) = clean_name(name) {
                                    p.blocked_external.insert(n);
                                }
                            }
                        }
                    }
                }
            }
            for (k, dev) in [("dependencies", false), ("dev-dependencies", true)] {
                if let Some(tbl) = doc.get(k).and_then(Item::as_table_like) {
                    for (alias, val) in tbl.iter() {
                        let v = if val.get("optional").and_then(Item::as_bool) == Some(true) {
                            None
                        } else if val.get("workspace").and_then(Item::as_bool) == Some(true)
                            && pkg.get("workspace").is_none()
                        {
                            ws.and_then(|(base, w)| {
                                dependency(base, alias, w.get("dependencies")?.get(alias)?, dev)
                            })
                        } else {
                            dependency(d, alias, val, dev)
                        };
                        if let Some(dep) = v {
                            if let Some(n) = clean_name(alias) {
                                p.deps.entry(n).or_default().push(dep)
                            }
                        } else if let Some(n) = clean_name(alias) {
                            p.blocked_external.insert(n);
                        }
                    }
                }
            }
            out.manifests.insert(d.clone(), p);
        }
        Ok(out)
    }
    pub fn external(&self, package: &str, root: &str, name: &str) -> Option<String> {
        let p = self.manifests.get(package)?;
        if p.blocked_external.contains(name) {
            return None;
        }
        let mut candidates = BTreeSet::new();
        if let Some((n, r)) = &p.library {
            if n == name && r != root {
                candidates.insert(r.clone());
            }
        }
        for (alias, poss) in &p.deps {
            for dep in poss {
                if dep.dev && !p.dev_roots.contains(root) {
                    continue;
                }
                let Some(target) = self.manifests.get(&dep.dir) else {
                    continue;
                };
                if target.package != dep.package {
                    continue;
                }
                let Some((lib, root)) = &target.library else {
                    continue;
                };
                let exposed = if dep.rename { alias } else { lib };
                if exposed == name {
                    candidates.insert(root.clone());
                }
            }
        }
        (candidates.len() == 1).then(|| candidates.pop_first().unwrap())
    }
}
