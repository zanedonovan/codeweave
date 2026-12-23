//! Root-confined source discovery. Ignore files are data, never executed.
mod workspace;
use anyhow::{bail, Context, Result};
use cap_std::{ambient_authority, fs::Dir};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;
use workspace::{add_rules, excluded, hard_dir, portable, Discovery};
pub use workspace::{scope, Scope};
pub(crate) const SOURCE_LIMIT: u64 = 4 * 1024 * 1024;
const SETTINGS: u64 = 1024 * 1024;
const BUILTIN: &[&str] = &[
    ".angular",
    ".bloop",
    ".build",
    ".cache",
    ".codegraph",
    ".cxx",
    ".dart_tool",
    ".docusaurus",
    ".eggs",
    ".externalNativeBuild",
    ".git",
    ".gradle",
    ".hg",
    ".hypothesis",
    ".idea",
    ".ipynb_checkpoints",
    ".luarocks",
    ".metals",
    ".mypy_cache",
    ".netlify",
    ".next",
    ".nitro",
    ".nox",
    ".nuxt",
    ".nyc_output",
    ".output",
    ".parcel-cache",
    ".pdm-build",
    ".pixi",
    ".pnpm-store",
    ".pub-cache",
    ".pytest_cache",
    ".ruff_cache",
    ".spannercg",
    ".svelte-kit",
    ".svn",
    ".swiftpm",
    ".tox",
    ".turbo",
    ".venv",
    ".vercel",
    ".vinxi",
    ".vite",
    ".wrangler",
    ".yarn",
    "Carthage",
    "DerivedData",
    "Pods",
    "__history",
    "__pycache__",
    "__pypackages__",
    "__recovery",
    "bower_components",
    "build",
    "coverage",
    "dist",
    "jspm_packages",
    "lua_modules",
    "node_modules",
    "obj",
    "out",
    "out-tsc",
    "storybook-static",
    "target",
    "vcpkg_installed",
    "vendor",
    "venv",
    "web_modules",
];
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Config {
    value_references: Option<bool>,
    exclude: Vec<String>,
    include: Vec<String>,
    extensions: BTreeMap<String, String>,
    include_ignored: Vec<String>,
}
#[derive(Default, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Census {
    pub total_files: usize,
    pub indexable_files: usize,
    pub total_code: usize,
    pub total_fixture: usize,
    pub total_generated: usize,
    pub total_test: usize,
    pub languages: BTreeMap<String, usize>,
    pub recommended_excludes: Vec<String>,
    pub existing_excludes: Vec<String>,
    pub skipped_unsupported: usize,
    pub skipped_oversized: usize,
    pub warnings: Vec<String>,
}
pub(crate) struct Entry {
    pub path: String,
    pub language: String,
}
pub(crate) struct Corpus {
    pub value_references: bool,
    pub dir: Dir,
    pub aux_paths: BTreeMap<String, AuxIdentity>,
    pub files: Vec<Entry>,
    pub report: Census,
}
fn matcher(root: &Path, lines: &[String]) -> Result<Gitignore> {
    let mut b = GitignoreBuilder::new(root);
    for l in lines {
        b.add_line(None, l)?;
    }
    Ok(b.build()?)
}
/// Validate only the scanner's known settings and its ignore syntax, without
/// reading a source file. Configuration values never appear in errors.
pub fn validate_project_settings(text: &str) -> Result<()> {
    anyhow::ensure!(text.len() <= 1024 * 1024, "project configuration too large");
    let config: Config = serde_json::from_str(text)
        .map_err(|_| anyhow::anyhow!("invalid project configuration types or JSON"))?;
    for rules in [&config.include, &config.exclude, &config.include_ignored] {
        matcher(Path::new("."), rules)
            .map_err(|_| anyhow::anyhow!("invalid project ignore pattern"))?;
    }
    Ok(())
}
pub(crate) fn read(dir: &Dir, path: &Path, limit: u64) -> Result<Vec<u8>> {
    let f = dir
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let m = f.metadata()?;
    if !m.is_file() || m.len() > limit {
        bail!("not a regular file within size limit: {}", path.display());
    }
    let mut bytes = Vec::new();
    f.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        bail!("file grew beyond limit: {}", path.display());
    }
    Ok(bytes)
}
pub(crate) fn optional_text(dir: &Dir, path: &Path) -> Result<Option<String>> {
    match dir.symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(String::from_utf8(read(dir, path, SETTINGS)?)?)),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub(crate) fn scan(root: &Path, extra: &[String]) -> Result<Corpus> {
    let root = root
        .canonicalize()
        .with_context(|| format!("open repository {}", root.display()))?;
    let dir = Dir::open_ambient_dir(&root, ambient_authority())?;
    Ok(scan_with(&root, dir, extra, Discovery::default(), None)?.0)
}
pub(super) fn scan_pinned(root: &Path, dir: Dir, extra: &[String]) -> Result<Corpus> {
    Ok(scan_with(root, dir, extra, Discovery::default(), None)?.0)
}
fn scan_with(
    root: &Path,
    dir: Dir,
    extra: &[String],
    mut discovery: Discovery,
    probe: Option<&str>,
) -> Result<(Corpus, Scope)> {
    let cfg = optional_text(&dir, Path::new("spannercg.json"))?
        .map(|t| serde_json::from_str::<Config>(&t))
        .transpose()
        .context("invalid spannercg.json; no changes published")?
        .unwrap_or_default();
    let patterns: Vec<_> = cfg
        .exclude
        .into_iter()
        .chain(extra.iter().cloned())
        .collect();
    let report = Census {
        existing_excludes: patterns.clone(),
        ..Default::default()
    };
    discovery.configured = !cfg.include_ignored.is_empty();
    let mut s = Scanner {
        discovery,
        root,
        dir: &dir,
        exclude: matcher(root, &patterns)?,
        include: matcher(root, &cfg.include)?,
        force_roots: workspace::include_roots(&cfg.include),
        embedded: matcher(root, &cfg.include_ignored)?,
        extensions: cfg
            .extensions
            .into_iter()
            .map(|(k, v)| (k.trim_start_matches('.').to_ascii_lowercase(), v))
            .collect(),
        files: vec![],
        aux_paths: BTreeMap::new(),
        report,
        recommend: BTreeSet::new(),
    };
    s.walk(Path::new(""), &mut vec![], false, 0)?;
    if let Some(name) = probe {
        s.discovery.report.ignored = Some(s.ignores(name)?);
    }
    if s.discovery.report.truncated {
        s.report
            .warnings
            .push("embedded repository discovery reached its limit".into());
    }
    let Scanner {
        discovery,
        mut files,
        aux_paths,
        mut report,
        recommend,
        ..
    } = s;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    report.recommended_excludes = recommend.into_iter().collect();
    report.indexable_files = files.len();
    Ok((
        Corpus {
            value_references: cfg.value_references.unwrap_or(true),
            dir,
            files,
            report,
            aux_paths,
        },
        discovery.report,
    ))
}
struct Scanner<'a> {
    discovery: Discovery,
    root: &'a Path,
    dir: &'a Dir,
    exclude: Gitignore,
    include: Gitignore,
    force_roots: BTreeSet<std::path::PathBuf>,
    embedded: Gitignore,
    extensions: BTreeMap<String, String>,
    files: Vec<Entry>,
    aux_paths: BTreeMap<String, AuxIdentity>,
    report: Census,
    recommend: BTreeSet<String>,
}
/// Inspect only the marker entry. Never resolve a gitdir pointer or invoke git.
enum GitRoot {
    Embedded,
    Worktree,
    Plain,
}
fn classify_repo(dir: &Dir, path: &Path) -> Result<GitRoot> {
    let marker = path.join(".git");
    match dir.symlink_metadata(&marker) {
        Ok(m) if m.is_dir() => Ok(GitRoot::Embedded),
        Ok(m) if m.is_file() => {
            let text = optional_text(dir, &marker)?.unwrap_or_default();
            let Some(pointer) = text.lines().find_map(|s| s.strip_prefix("gitdir:")) else {
                return Ok(GitRoot::Plain);
            };
            let clean = pointer.trim().replace('\\', "/");
            let parts: Vec<_> = clean.split('/').collect();
            if parts.windows(2).any(|p| p == [".git", "worktrees"])
                || parts
                    .windows(4)
                    .any(|p| p[0] == ".git" && p[1] == "modules" && p[3] == "worktrees")
            {
                Ok(GitRoot::Worktree)
            } else {
                Ok(GitRoot::Embedded)
            }
        }
        Ok(_) => Ok(GitRoot::Plain),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(GitRoot::Plain),
        Err(e) => Err(e.into()),
    }
}
// Android resource qualifiers are separate dash-delimited tokens; a source
// directory such as res/layoutEngine must not be discarded by prefix alone.
fn android_asset_dir(parent: &Path, name: &std::ffi::OsStr) -> bool {
    if parent.file_name() != Some(std::ffi::OsStr::new("res")) {
        return false;
    }
    let Some(name) = name.to_str() else {
        return false;
    };
    let mut parts = name.split('-');
    matches!(
        parts.next(),
        Some(
            "anim"
                | "animator"
                | "color"
                | "drawable"
                | "font"
                | "layout"
                | "menu"
                | "mipmap"
                | "navigation"
                | "transition"
                | "values"
                | "xml"
        )
    ) && parts.all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'+')
    })
}
impl Scanner<'_> {
    fn walk(
        &mut self,
        rel: &Path,
        stack: &mut Vec<Gitignore>,
        inherited: bool,
        depth: usize,
    ) -> Result<()> {
        if depth > 256 {
            bail!("directory nesting limit exceeded; snapshot unchanged");
        }
        let before = stack.len();
        add_rules(stack, self.dir, self.root, rel)?;
        let mut entries = self
            .dir
            .read_dir(if rel.as_os_str().is_empty() {
                Path::new(".")
            } else {
                rel
            })?
            .collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let ft = e.file_type()?;
            if ft.is_symlink() || !(ft.is_dir() || ft.is_file()) {
                continue;
            }
            let name = e.file_name();
            let p = rel.join(&name);
            let abs = self.root.join(&p);
            if ft.is_dir() && hard_dir(&p) {
                continue;
            }
            if self
                .exclude
                .matched_path_or_any_parents(&abs, ft.is_dir())
                .is_ignore()
            {
                continue;
            }
            let android_asset = ft.is_dir() && android_asset_dir(rel, &name);
            let ignored = excluded(stack, &abs, ft.is_dir(), inherited, android_asset);
            // A typed asset root can be restored by an explicit ignore-file negation,
            // not by force-including an otherwise ignored parent.
            if android_asset && ignored {
                continue;
            }
            let force = self
                .include
                .matched_path_or_any_parents(&abs, ft.is_dir())
                .is_ignore();
            if ft.is_dir() {
                if ignored && !inherited {
                    for root in self.find_hidden(&p)? {
                        self.discovery
                            .report
                            .embedded_roots
                            .insert(portable(&root)? + "/");
                        self.walk(&root, &mut vec![], false, depth + 1)?;
                    }
                }
                // A pruned subtree must not incur another marker read after bounded discovery.
                if ignored && !self.can_force_below(&p) {
                    continue;
                }
                let prefix = portable(&p)? + "/";
                if ignored && self.discovery.report.embedded_roots.contains(&prefix) {
                    continue;
                }
                match classify_repo(self.dir, &p)? {
                    GitRoot::Worktree => (),
                    GitRoot::Embedded if !ignored => {
                        self.discovery.report.embedded_roots.insert(prefix);
                        self.walk(&p, &mut vec![], false, depth + 1)?;
                    }
                    _ => self.walk(&p, stack, ignored, depth + 1)?,
                }
                continue;
            }
            if self.discovery.only_scope {
                continue;
            }
            if ignored && !force {
                continue;
            }
            let s = p
                .to_str()
                .context("non-UTF8 source path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if e.metadata()?.len() > SOURCE_LIMIT {
                self.report.skipped_oversized += 1;
                continue;
            }
            let mut head = Vec::new();
            if ext == "h" && !self.extensions.contains_key("h") {
                self.dir.open(&p)?.take(32768).read_to_end(&mut head)?;
            }
            let sample = String::from_utf8_lossy(&head);
            let Some(lang) = self
                .extensions
                .get(&ext)
                .map(String::as_str)
                .or_else(|| cg_extract::detect_language(&s, &sample))
            else {
                #[cfg(unix)]
                if ext == "def" && self.aux_paths.len() < 16_384 {
                    use cap_std::fs::MetadataExt;
                    let m = e.metadata()?;
                    if m.is_file() && m.len() <= AUX_LIMIT {
                        self.aux_paths.insert(
                            s,
                            AuxIdentity {
                                dev: m.dev(),
                                ino: m.ino(),
                                len: m.len(),
                            },
                        );
                    }
                }
                self.report.skipped_unsupported += 1;
                continue;
            };
            self.report.total_files += 1;
            *self.report.languages.entry(lang.into()).or_default() += 1;
            let mut parts = s.rsplit('/');
            let file = parts.next().unwrap();
            if let Some(d) = parts.clone().find(|d| {
                matches!(
                    *d,
                    "__fixtures__" | "__snapshots__" | "__mocks__" | "fixtures"
                ) || d.eq_ignore_ascii_case("testdata")
                    || d.eq_ignore_ascii_case("testfixtures")
            }) {
                self.report.total_fixture += 1;
                self.recommend.insert(format!("**/{d}/"));
            } else if [
                ".pb.go",
                "_pb2.py",
                "_grpc.pb.go",
                ".generated.rs",
                ".g.dart",
                ".g.cs",
                ".min.js",
                ".pb.ts",
                "_mocks.go",
                "Grpc.java",
            ]
            .iter()
            .any(|x| file.ends_with(x))
                || file.contains(".generated.")
            {
                self.report.total_generated += 1;
            } else if file.contains(".test.")
                || file.contains(".spec.")
                || file.ends_with("_test.go")
                || file.starts_with("test_")
                || file.ends_with("_test.py")
                || file.ends_with("Test.java")
                || parts.any(|d| matches!(d, "tests" | "__tests__"))
            {
                self.report.total_test += 1;
            } else {
                self.report.total_code += 1;
            }
            self.files.push(Entry {
                path: s,
                language: lang.into(),
            });
        }
        stack.truncate(before);
        Ok(())
    }
}
pub fn census(root: &Path, excludes: &[String]) -> Result<Census> {
    Ok(scan(root, excludes)?.report)
}
pub fn repo_id(root: &Path) -> Result<Option<String>> {
    let dir = Dir::open_ambient_dir(root, ambient_authority())?;
    repo_id_from(&dir)
}
/// Read just the repository selector through an already approved directory handle.
pub fn repo_id_held(fd: std::fs::File) -> Result<Option<String>> {
    repo_id_from(&Dir::from_std_file(fd))
}
fn repo_id_from(dir: &Dir) -> Result<Option<String>> {
    let data = optional_text(dir, Path::new("spannercg.json"))?;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Identity {
        repo_id: Option<String>,
    }
    data.map(|s| serde_json::from_str::<Identity>(&s))
        .transpose()
        .context("invalid spannercg.json")
        .map(|v| v.and_then(|i| i.repo_id))
}

/// Non-source initializer fragments are never indexed themselves. The (device,
/// inode) snapshot gates the opened handle; a swap after admission cannot
/// expose a previously ignored file. Non-Unix currently abstains.
pub(crate) const AUX_LIMIT: u64 = 512 * 1024;
#[derive(Clone, Copy)]
pub(crate) struct AuxIdentity {
    #[cfg(unix)]
    dev: u64,
    #[cfg(unix)]
    ino: u64,
    #[cfg(unix)]
    len: u64,
}
impl AuxIdentity {
    pub(crate) fn len(self) -> u64 {
        #[cfg(unix)]
        {
            self.len
        }
        #[cfg(not(unix))]
        {
            0
        }
    }
    pub(crate) fn read(self, dir: &Dir, path: &Path) -> Result<Option<Vec<u8>>> {
        #[cfg(not(unix))]
        {
            let _ = (self, dir, path);
            Ok(None)
        }
        #[cfg(unix)]
        {
            use cap_std::fs::{MetadataExt, OpenOptions, OpenOptionsExt};
            if !dir.symlink_metadata(path)?.is_file() {
                return Ok(None);
            }
            let mut opts = OpenOptions::new();
            opts.read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
            let f = dir.open_with(path, &opts)?;
            let m = f.metadata()?;
            if !m.is_file()
                || m.dev() != self.dev
                || m.ino() != self.ino
                || m.len() != self.len
                || m.len() > AUX_LIMIT
            {
                return Ok(None);
            }
            let mut bytes = Vec::new();
            f.take(AUX_LIMIT + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 != self.len {
                return Ok(None);
            }
            Ok(Some(bytes))
        }
    }
}

pub(crate) fn hard_scope_dir(parent: &Path, piece: &str) -> bool {
    hard_dir(&parent.join(piece)) || android_asset_dir(parent, std::ffi::OsStr::new(piece))
}
