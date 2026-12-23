//! File candidates for checked-in JS/TS configurations. Resolution never
//! walks node_modules, consults the user's home, executes config, or opens a
//! pathname from config. Candidates can only select already-indexed files.
mod ohpm;
use super::corpus::optional_text;
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::GraphFile;
use globset::{GlobBuilder, GlobSetBuilder};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

pub fn language(s: &str) -> bool {
    matches!(s, "typescript" | "tsx" | "javascript" | "jsx" | "arkts")
}
pub fn component_language(s: &str) -> bool {
    matches!(s, "astro" | "svelte" | "vue")
}
fn portable(s: &str) -> bool {
    !s.starts_with('/') && !s.contains(['\\', '\0', ':'])
}
fn joined(base: &str, tail: &str) -> Option<String> {
    if !portable(tail) {
        return None;
    }
    let mut result = Vec::new();
    let joined = Path::new(base).join(tail);
    for c in joined.components() {
        match c {
            Component::Normal(s) => result.push(s.to_str()?),
            Component::ParentDir => {
                result.pop()?;
            }
            Component::CurDir => (),
            _ => return None,
        }
    }
    Some(result.join("/"))
}
fn jsonc(s: &str) -> Option<Value> {
    // Preserve strings/escapes while discarding comments and trailing commas.
    let mut b = s.as_bytes().to_vec();
    let (mut i, mut quoted) = (0, false);
    while i < b.len() {
        if quoted {
            match b[i] {
                b'\\' => {
                    i += 2;
                    continue;
                }
                b'"' => quoted = false,
                _ => (),
            }
        } else {
            match b[i] {
                b'"' => quoted = true,
                b'/' if b.get(i + 1) == Some(&b'/') => {
                    while i < b.len() && b[i] != b'\n' {
                        b[i] = b' ';
                        i += 1
                    }
                    continue;
                }
                b'/' if b.get(i + 1) == Some(&b'*') => {
                    let end = b[i + 2..].windows(2).position(|w| w == b"*/")? + i + 4;
                    b[i..end].fill(b' ');
                    i = end;
                    continue;
                }
                _ => (),
            }
        }
        i += 1
    }
    i = 0;
    quoted = false;
    while i < b.len() {
        if quoted {
            match b[i] {
                b'\\' => {
                    i += 2;
                    continue;
                }
                b'"' => quoted = false,
                _ => (),
            }
        } else if b[i] == b'"' {
            quoted = true
        } else if b[i] == b','
            && b[i + 1..]
                .iter()
                .find(|c| !c.is_ascii_whitespace())
                .is_some_and(|c| matches!(c, b'}' | b']'))
        {
            b[i] = b' ';
        }
        i += 1
    }
    serde_json::from_slice(&b).ok()
}
#[derive(Default, Serialize)]
pub struct Paths {
    base: String,
    aliases: Vec<(String, Vec<String>)>,
    packages: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip_serializing_if = "ohpm::Scope::is_empty")]
    ohpm: ohpm::Scope,
    #[serde(skip)]
    known: BTreeSet<String>,
}
fn pattern<'a>(rule: &str, spelling: &'a str) -> Option<&'a str> {
    if let Some((a, b)) = rule.split_once('*') {
        if b.contains('*') {
            return None;
        }
        spelling.strip_prefix(a)?.strip_suffix(b)
    } else {
        (rule == spelling).then_some("")
    }
}
impl Paths {
    /// A certified manifest-free workspace admits only relative ordinary-module imports.
    pub fn relative(files: &[GraphFile]) -> Self {
        Self::inventory(files.iter().map(|f| f.path.clone()))
    }
    pub(crate) fn inventory(paths: impl Iterator<Item = String>) -> Self {
        Self {
            known: paths.collect(),
            ..Self::default()
        }
    }
    pub fn load(dir: &Dir, files: &[GraphFile]) -> Result<Self> {
        let mut p = Self::default();
        p.known = files
            .iter()
            .filter(|f| language(&f.language) || component_language(&f.language))
            .map(|f| f.path.clone())
            .collect();
        if p.known.is_empty() {
            return Ok(p);
        }
        p.ohpm = ohpm::Scope::load(dir, &p.known);
        for name in ["tsconfig.json", "jsconfig.json"] {
            let Some(cfg) = optional_text(dir, Path::new(name))?.and_then(|t| jsonc(&t)) else {
                continue;
            };
            let opts = &cfg["compilerOptions"];
            let Some(base) = joined("", opts["baseUrl"].as_str().unwrap_or(".")) else {
                break;
            };
            p.base = base;
            if let Some(paths) = opts["paths"].as_object() {
                for (pattern, list) in paths {
                    if pattern.is_empty() || pattern.matches('*').count() > 1 {
                        continue;
                    }
                    if let Some(list) = list.as_array() {
                        let targets = list
                            .iter()
                            .filter_map(Value::as_str)
                            .filter(|s| portable(s) && s.matches('*').count() <= 1)
                            .map(str::to_string)
                            .collect::<Vec<_>>();
                        if !targets.is_empty() {
                            p.aliases.push((pattern.clone(), targets));
                        }
                    }
                }
            }
            break;
        }
        p.aliases.sort_by_key(|(a, _)| {
            (
                a.contains('*'),
                std::cmp::Reverse(a.split('*').next().unwrap_or("").len()),
                a.clone(),
            )
        });
        let mut pats = vec![];
        if let Some(doc) = optional_text(dir, Path::new("package.json"))?.and_then(|t| jsonc(&t)) {
            let w = &doc["workspaces"];
            if let Some(ws) = w.as_array().or_else(|| w["packages"].as_array()) {
                pats.extend(ws.iter().filter_map(Value::as_str).map(str::to_string));
            }
        }
        if let Some(yaml) = optional_text(dir, Path::new("pnpm-workspace.yaml"))? {
            let mut list = false;
            for raw in yaml.lines() {
                let line = raw.split('#').next().unwrap_or("").trim_end();
                if line.is_empty() {
                    continue;
                }
                if !line.starts_with(char::is_whitespace) {
                    list = line.trim() == "packages:";
                    continue;
                }
                if list {
                    if let Some(x) = line.trim().strip_prefix("- ") {
                        pats.push(x.trim().trim_matches(['\'', '"']).into());
                    }
                }
            }
        }
        let (mut includes, mut excludes) = (GlobSetBuilder::new(), GlobSetBuilder::new());
        for x in pats {
            let (negative, x) = x.strip_prefix('!').map_or((false, &x[..]), |s| (true, s));
            if !portable(x) {
                continue;
            }
            if let Ok(g) = GlobBuilder::new(x.trim_start_matches("./").trim_end_matches('/'))
                .literal_separator(true)
                .build()
            {
                if negative {
                    excludes.add(g);
                } else {
                    includes.add(g);
                }
            }
        }
        let (includes, excludes) = (includes.build()?, excludes.build()?);
        let mut visited = BTreeSet::new();
        for file in &p.known {
            for d in Path::new(file).ancestors().skip(1) {
                let path = d.to_str().unwrap_or("");
                if !visited.insert(path) || !includes.is_match(path) || excludes.is_match(path) {
                    continue;
                }
                if let Some(manifest) =
                    optional_text(dir, &d.join("package.json"))?.and_then(|t| jsonc(&t))
                {
                    if let Some(name) = manifest["name"].as_str().filter(|s| !s.is_empty()) {
                        p.packages
                            .entry(name.to_string())
                            .or_default()
                            .insert(path.to_string());
                    }
                }
            }
        }
        Ok(p)
    }
    fn file(&self, base: &str) -> Option<String> {
        if self.known.contains(base) {
            return Some(base.into());
        }
        // NodeNext TS source references often spell the JS extension emitted at build time.
        for (from, to) in [
            (".mjs", &[".mts"][..]),
            (".cjs", &[".cts"][..]),
            (".js", &[".ts", ".tsx"][..]),
            (".jsx", &[".tsx"][..]),
        ] {
            if let Some(stem) = base.strip_suffix(from) {
                for ext in to {
                    let f = format!("{stem}{ext}");
                    if self.known.contains(&f) {
                        return Some(f);
                    }
                }
            }
        }
        for ext in ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "ets"] {
            let f = format!("{base}.{ext}");
            if self.known.contains(&f) {
                return Some(f);
            }
        }
        let dir = if base.is_empty() {
            String::new()
        } else {
            format!("{base}/")
        };
        for ext in ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "ets"] {
            let f = format!("{dir}index.{ext}");
            if self.known.contains(&f) {
                return Some(f);
            }
        }
        None
    }
    pub(super) fn ohpm_dependency(&self, from: &str, spec: &str) -> Option<String> {
        if spec.starts_with('.') {
            return None;
        }
        self.ohpm.module(from,spec,&self.known).flatten()
    }
    pub fn module(&self, from: &str, spec: &str) -> Option<String> {
        if !portable(spec) || spec.is_empty() {
            return None;
        }
        if let Some(scoped) = self.ohpm.module(from, spec, &self.known) {
            return scoped;
        }
        if spec.starts_with('.') {
            let parent = from.rsplit_once('/').map_or("", |p| p.0);
            return self.file(&joined(parent, spec)?);
        }
        for (rule, targets) in &self.aliases {
            let Some(capture) = pattern(rule, spec) else {
                continue;
            };
            // Most-specific pattern, then first existing target in declared order.
            for r in targets {
                let r = r.replace('*', capture);
                if let Some(f) = joined(&self.base, &r).and_then(|p| self.file(&p)) {
                    return Some(f);
                }
            }
            break;
        }
        let (pkg, dirs) = self
            .packages
            .iter()
            .filter(|(p, _)| {
                spec == p.as_str()
                    || spec
                        .strip_prefix(p.as_str())
                        .is_some_and(|s| s.starts_with('/'))
            })
            .max_by_key(|(p, _)| p.len())?;
        if dirs.len() != 1 {
            return None;
        }
        let suffix = spec.strip_prefix(pkg)?.trim_start_matches('/');
        // A module subpath cannot climb out of its package.
        let rel = joined("", suffix)?;
        self.file(&joined(dirs.first()?, &rel)?)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comment_and_traversal_boundaries() {
        assert_eq!(
            jsonc("{\"a\":\"https://a/*?x=,}\",/* x */\"b\":[1,],// hey\n}").unwrap()["a"],
            "https://a/*?x=,}"
        );
        assert!(jsonc("{/* unterminated").is_none());
        assert_eq!(joined("src", "../api/x").as_deref(), Some("api/x"));
        assert!(joined("", "../wrong").is_none());
        assert!(joined("", "/abs").is_none());
        assert!(joined("", "a\\b").is_none());
    }
}
