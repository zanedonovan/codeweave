//! Discovery of opt-in embedded repositories under an otherwise-pruned directory.
use super::*;
use anyhow::ensure;
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::path::PathBuf;

const LEVELS: usize = 4;
const DIRECTORIES: usize = 2000;
const ENTRIES: usize = 50_000;
pub(super) const HINTS: usize = 100;

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    pub embedded_roots: BTreeSet<String>,
    pub skipped_repos: BTreeSet<String>,
    /// A bounded metadata search stopped early; the listing may be incomplete.
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored: Option<bool>,
}
#[derive(Default)]
pub(super) struct Discovery {
    pub exhausted: bool,
    pub examined_dirs: usize,
    pub examined_entries: usize,
    pub only_scope: bool,
    pub list_skipped: bool,
    pub configured: bool,
    pub report: Scope,
}

/// Literal leading directory of an explicit include or an empty prefix for an
/// unconstrained glob. This governs traversal only; the matcher still decides file admission.
pub(super) fn include_roots(patterns: &[String]) -> BTreeSet<PathBuf> {
    let mut roots = BTreeSet::new();
    for pattern in patterns
        .iter()
        .filter(|s| !s.trim().is_empty() && !s.starts_with('#') && !s.starts_with('!'))
    {
        let mut path = PathBuf::new();
        let mut wildcard = false;
        for piece in pattern
            .trim_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
        {
            if piece.bytes().any(|b| b"*?[]{}!\\".contains(&b)) {
                wildcard = true;
                break;
            }
            path.push(piece);
        }
        if !wildcard && !pattern.ends_with('/') {
            path.pop();
        }
        if path.as_os_str().is_empty() {
            return BTreeSet::from([path]);
        }
        roots.insert(path);
    }
    roots
}
pub(super) fn portable(rel: &Path) -> Result<String> {
    Ok(rel
        .to_str()
        .context("non-UTF8 repository path")?
        .replace(std::path::MAIN_SEPARATOR, "/"))
}
pub(super) fn hard_dir(rel: &Path) -> bool {
    let name = rel.file_name().unwrap_or_else(|| OsStr::new(""));
    super::analysis::is_runtime_directory(name)
        || BUILTIN.iter().any(|k| name == *k)
        || name.to_str().is_some_and(|s| {
            s.ends_with(".egg-info") || s.starts_with("cmake-build-") || s.starts_with("bazel-")
        })
}
pub(super) fn excluded(
    stack: &[Gitignore],
    abs: &Path,
    is_dir: bool,
    parent: bool,
    default: bool,
) -> bool {
    let mut result = parent || default;
    for rule in stack {
        let m = rule.matched(abs, is_dir);
        if m.is_ignore() {
            result = true
        } else if m.is_whitelist() && !parent {
            result = false
        }
    }
    result
}
pub(super) fn add_rules(
    stack: &mut Vec<Gitignore>,
    dir: &Dir,
    root: &Path,
    at: &Path,
) -> Result<()> {
    for name in [".gitignore", ".ignore"] {
        if let Some(content) = optional_text(dir, &at.join(name))? {
            let mut builder = GitignoreBuilder::new(root.join(at));
            for line in content.lines() {
                builder.add_line(None, line)?;
            }
            stack.push(builder.build()?);
        }
    }
    Ok(())
}
impl Scanner<'_> {
    pub(super) fn can_force_below(&self, dir: &Path) -> bool {
        self.force_roots
            .iter()
            .any(|root| root.starts_with(dir) || dir.starts_with(root))
    }
    /// May inspect only directory names and Git markers; never load source here.
    pub(super) fn find_hidden(&mut self, top: &Path) -> Result<BTreeSet<PathBuf>> {
        let mut selected = BTreeSet::new();
        if !self.discovery.configured && !self.discovery.list_skipped {
            return Ok(selected);
        }
        let mut pending = VecDeque::from([(top.to_owned(), 0usize)]);

        while let Some((p, depth)) = pending.pop_front() {
            if self.discovery.exhausted
                || self.discovery.examined_dirs >= DIRECTORIES
                || self.discovery.examined_entries >= ENTRIES
            {
                self.discovery.report.truncated = true;
                break;
            }
            self.discovery.examined_dirs += 1;
            if hard_dir(&p)
                || self
                    .exclude
                    .matched_path_or_any_parents(self.root.join(&p), true)
                    .is_ignore()
            {
                continue;
            }
            match classify_repo(self.dir, &p)? {
                GitRoot::Worktree => continue,
                GitRoot::Embedded => {
                    let rel = portable(&p)? + "/";
                    if self
                        .embedded
                        .matched_path_or_any_parents(self.root.join(&p), true)
                        .is_ignore()
                    {
                        selected.insert(p);
                    } else if self.discovery.list_skipped {
                        if self.discovery.report.skipped_repos.len() < HINTS {
                            self.discovery.report.skipped_repos.insert(rel);
                        } else {
                            self.discovery.report.truncated = true;
                        }
                    }
                    continue;
                }
                GitRoot::Plain => (),
            }
            let mut children = Vec::new();
            for entry in self.dir.read_dir(&p)? {
                let entry = entry?;
                if self.discovery.examined_entries >= ENTRIES {
                    self.discovery.exhausted = true;
                    self.discovery.report.truncated = true;
                    break;
                }
                self.discovery.examined_entries += 1;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                let name = entry.file_name();
                let child = p.join(&name);
                if android_asset_dir(&p, &name)
                    || hard_dir(&child)
                    || self
                        .exclude
                        .matched_path_or_any_parents(self.root.join(&child), true)
                        .is_ignore()
                {
                    continue;
                }
                if depth == LEVELS {
                    self.discovery.report.truncated = true;
                    break;
                }
                if children.len() + pending.len() + self.discovery.examined_dirs >= DIRECTORIES {
                    // A partial unsorted directory would make its selected roots depend on readdir order.
                    self.discovery.exhausted = true;
                    self.discovery.report.truncated = true;
                    break;
                }
                children.push(child);
            }
            if self.discovery.exhausted {
                break;
            }
            children.sort();
            pending.extend(children.into_iter().map(|path| (path, depth + 1)));
        }
        Ok(selected)
    }

    /// Check a path under the same known roots, including a not-yet-created file.
    pub(super) fn ignores(&self, raw: &str) -> Result<bool> {
        ensure!(
            !raw.is_empty()
                && raw.len() <= 4096
                && !raw.contains('\\')
                && !raw.chars().any(char::is_control),
            "invalid relative path"
        );
        let is_dir = raw.ends_with('/');
        let raw = raw.strip_suffix('/').unwrap_or(raw);
        let parts: Vec<_> = raw.split('/').collect();
        ensure!(
            parts.len() <= 256
                && !parts.iter().any(|c| matches!(*c, "" | "." | ".."))
                && !raw.as_bytes().get(1).is_some_and(|b| *b == b':'),
            "expected canonical relative path"
        );
        let mut parent = PathBuf::new();
        let mut stack = vec![];
        let mut ignored = false;
        for (index, part) in parts.iter().enumerate() {
            let explicit_dir = index + 1 < parts.len() || is_dir;
            // The marker-only search jumps over ignored ancestors. Do not load their
            // rule files when the index only descends to an explicitly selected root.
            if !ignored || self.can_force_below(&parent) {
                add_rules(&mut stack, self.dir, self.root, &parent)?;
            }
            let child = parent.join(part);
            let abs = self.root.join(&child);
            let meta = match self.dir.symlink_metadata(&child) {
                Ok(m) => Some(m),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
            };
            let dir = explicit_dir || meta.as_ref().is_some_and(|m| m.is_dir());
            if meta.is_some_and(|m| m.is_symlink() || (explicit_dir && !m.is_dir()))
                || (dir && hard_dir(&child))
                || self
                    .exclude
                    .matched_path_or_any_parents(&abs, dir)
                    .is_ignore()
            {
                return Ok(true);
            }
            let asset = dir && android_asset_dir(&parent, OsStr::new(part));
            ignored = excluded(&stack, &abs, dir, ignored, asset);
            if asset && ignored {
                return Ok(true);
            }
            if dir {
                let prefix = portable(&child)? + "/";
                if matches!(classify_repo(self.dir, &child)?, GitRoot::Worktree) {
                    return Ok(true);
                }
                if self.discovery.report.embedded_roots.contains(&prefix) {
                    stack.clear();
                    ignored = false;
                } else {
                    let leads_to_root = self
                        .discovery
                        .report
                        .embedded_roots
                        .iter()
                        .any(|r| r.starts_with(&prefix));
                    if index + 1 == parts.len() && (leads_to_root || self.can_force_below(&child)) {
                        return Ok(false);
                    }
                    if ignored && !self.can_force_below(&child) && !leads_to_root {
                        return Ok(true);
                    }
                }
            }
            if index + 1 == parts.len()
                && self
                    .include
                    .matched_path_or_any_parents(&abs, dir)
                    .is_ignore()
            {
                ignored = false;
            }
            parent = child;
        }
        Ok(ignored)
    }
}
/// List selected embedded repositories; discovery of skipped ignored checkouts is opt-in.
pub fn scope(root: &Path, exclude: &[String], hints: bool, path: Option<&str>) -> Result<Scope> {
    let root = root.canonicalize()?;
    let dir = Dir::open_ambient_dir(&root, ambient_authority())?;
    let list_skipped = hints
        && matches!(
            classify_repo(&dir, Path::new(""))?,
            GitRoot::Embedded | GitRoot::Worktree
        );
    let discovery = Discovery {
        only_scope: true,
        list_skipped,
        ..Default::default()
    };
    Ok(scan_with(&root, dir, exclude, discovery, path)?.1)
}
