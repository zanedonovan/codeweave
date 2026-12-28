//! Root-confined source discovery. Ignore files are data, never executed.
pub mod analysis;
pub(crate) mod held_names;
mod csharp_authority;
mod cfml_authority;
pub(crate) use cfml_authority::Authority as CfmlAuthority;
mod razor_authority;
pub(crate) use razor_authority::{Authority as RazorAuthority, MAX_SOURCES as MAX_RAZOR_SOURCES};
pub(crate) use csharp_authority::Authority as CsharpAuthority;
mod settings;
mod workspace;
use anyhow::{bail, Context, Result};
use cap_std::{ambient_authority, fs::Dir};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Serialize;
pub use settings::ProjectPolicy;
pub(crate) use settings::{read_project_leaf, ProjectLeaf};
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
    pub roles_by_language: BTreeMap<String, analysis::RoleCounts>,
    pub recommended_excludes: Vec<String>,
    pub existing_excludes: Vec<String>,
    pub skipped_unsupported: usize,
    pub skipped_oversized: usize,
    pub warnings: Vec<String>,
}
pub(crate) struct Entry {
    pub path: String,
    pub language: String,
    pub express_stamp: Option<held_names::Observation>,
    pub swift_stamp: Option<held_names::Observation>,
}
/// Metadata already observed by admission; never open an omitted source merely
/// to decide completeness of a source-only project certificate.
#[derive(Default)]
pub(crate) struct SourceOmissions {
    entries: BTreeSet<(std::path::PathBuf, bool)>,
    incomplete: bool,
}
impl SourceOmissions {
    pub(super) fn record(&mut self, path: &Path, subtree: bool) {
        if self.entries.len() >= 4096 || path.to_str().is_none_or(|p| p.len() > 4096) {
            self.incomplete = true;
        } else {
            self.entries.insert((path.into(), subtree));
        }
    }

    pub(crate) fn affects(&self, scope: &str) -> bool {
        if self.incomplete {
            return true;
        }
        let (root, project) = if let Some(marker) = scope.strip_prefix("project:") {
            (Path::new(marker).parent().unwrap_or(Path::new("")), true)
        } else if let Some(dir) = scope.strip_prefix("directory:") {
            (Path::new(dir), false)
        } else {
            return true;
        };
        self.entries.iter().any(|(path, subtree)| {
            if project {
                path.starts_with(root) || (*subtree && root.starts_with(path))
            } else {
                path.parent() == Some(root) || (*subtree && root.starts_with(path))
            }
        })
    }
}
pub(crate) type CsharpOmissions = SourceOmissions;
pub(crate) type RazorOmissions = SourceOmissions;
/// Admission-only omissions for a conservative final Java payload certificate.
/// Excluded sources are never opened to prove that a competitor is absent.
#[derive(Default)]
pub(crate) struct JavaOmissions(SourceOmissions);
impl JavaOmissions {
    pub(crate) fn record(&mut self, path: &Path) { self.0.record(path, false); }
    pub(crate) fn affects_directory(&self, directory: &str) -> bool {
        let root = Path::new(directory);
        self.0.incomplete || self.0.entries.iter().any(|(path, subtree)| {
            (*subtree && root.starts_with(path))
                || (path.parent() == Some(root) && (!*subtree || path.extension().is_some()))
        })
    }
    pub(crate) fn affects(&self, root: &str) -> bool {
        let root = Path::new(root);
        self.0.incomplete || self.0.entries.iter().any(|(path, subtree)| {
            path.starts_with(root) || (*subtree && root.starts_with(path))
        })
    }
}
pub(crate) struct Corpus {
    pub value_references: bool,
    pub dir: Dir,
    pub aux_paths: BTreeMap<String, AuxIdentity>,
    pub rank_stamps: crate::project_rank_hints::RootStamps,
    pub rank_admitted: [bool; 2],
    pub python_manifest: Option<crate::import_evidence::python_roots::Capture>,
    pub files: Vec<Entry>,
    pub csharp_omissions: CsharpOmissions,
    pub razor_omissions: RazorOmissions,
    pub java_omissions: JavaOmissions,
    pub csharp_authority: CsharpAuthority,
    pub razor_authority: RazorAuthority,
    pub cfml_authority: CfmlAuthority,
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
    ProjectPolicy::parse(text).map(drop)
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
    scan_mode(root, extra, false)
}
pub(super) fn scan_certified(root: &Path, extra: &[String]) -> Result<Corpus> {
    scan_mode(root, extra, true)
}
fn scan_mode(root: &Path, extra: &[String], capture_csharp: bool) -> Result<Corpus> {
    let root = root
        .canonicalize()
        .with_context(|| format!("open repository {}", root.display()))?;
    let dir = Dir::open_ambient_dir(&root, ambient_authority())?;
    Ok(scan_with(&root, dir, extra, Discovery::default(), None, capture_csharp)?.0)
}
pub(super) fn scan_pinned(root: &Path, dir: Dir, extra: &[String]) -> Result<Corpus> {
    Ok(scan_with(root, dir, extra, Discovery::default(), None, false)?.0)
}
pub(super) fn scan_pinned_certified(root: &Path, dir: Dir, extra: &[String]) -> Result<Corpus> {
    Ok(scan_with(root, dir, extra, Discovery::default(), None, true)?.0)
}
fn scan_with(
    root: &Path,
    dir: Dir,
    extra: &[String],
    mut discovery: Discovery,
    probe: Option<&str>,
    capture_csharp: bool,
) -> Result<(Corpus, Scope)> {
    let rank_stamps = crate::project_rank_hints::stamps(&dir)?;
    let python_manifest = crate::import_evidence::python_roots::Admission::before_walk(&dir, capture_csharp);
    let csharp_authority = CsharpAuthority::new(&dir, capture_csharp);
    let razor_authority = RazorAuthority::new(capture_csharp);
    let cfml_authority = CfmlAuthority::new(&dir, capture_csharp);
    let cfg = ProjectPolicy::load(&dir)?;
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
        extensions: cfg.extensions,
        files: vec![],
        aux_paths: BTreeMap::new(),
        csharp_omissions: CsharpOmissions::default(),
        razor_omissions: RazorOmissions::default(),
        java_omissions: JavaOmissions::default(),
        csharp_authority,
        razor_authority,
        cfml_authority,
        capture_express: capture_csharp && rank_stamps[1].is_some(),
        rank_admitted: [false; 2],
        python_manifest,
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
        csharp_omissions,
        razor_omissions,
        java_omissions,
        csharp_authority,
        razor_authority,
        cfml_authority,
        aux_paths,
        rank_admitted,
        python_manifest,
        mut report,
        recommend,
        ..
    } = s;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let python_manifest = python_manifest.capture(&dir).filter(|capture| {
        capture.manifest.admitted(&files)
            && !discovery.report.embedded_roots.contains(&format!("{}/", capture.manifest.root()))
    });
    report.recommended_excludes = recommend.into_iter().collect();
    report.indexable_files = files.len();
    Ok((
        Corpus {
            value_references: cfg.value_references.unwrap_or(true),
            dir,
            files,
            csharp_omissions,
            razor_omissions,
            java_omissions,
            csharp_authority,
            razor_authority,
            cfml_authority,
            report,
            aux_paths,
            rank_stamps,
            rank_admitted,
            python_manifest,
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
    csharp_omissions: CsharpOmissions,
    razor_omissions: RazorOmissions,
    java_omissions: JavaOmissions,
    csharp_authority: CsharpAuthority,
    razor_authority: RazorAuthority,
    cfml_authority: CfmlAuthority,
    capture_express: bool,
    aux_paths: BTreeMap<String, AuxIdentity>,
    rank_admitted: [bool; 2],
    python_manifest: crate::import_evidence::python_roots::Admission,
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
    fn classify(&mut self, path: &Path) -> Result<GitRoot> {
        self.csharp_authority.classify(self.dir, path);
        classify_repo(self.dir, path)
    }

    fn source_omission(&mut self, path: &Path, subtree: bool) {
        let csharp = path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
            let ext = ext.to_ascii_lowercase();
            ext == "cs"
                || ext == "csproj"
                || self.extensions.get(&format!(".{ext}")).is_some_and(|s| s == "csharp")
        });
        if subtree || csharp || path.to_str().is_none() {
            self.csharp_omissions.record(path, subtree);
        }
        let razor = path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
            let ext = ext.to_ascii_lowercase();
            matches!(ext.as_str(), "razor" | "cshtml")
                || self.extensions.get(&format!(".{ext}")).is_some_and(|s| s == "razor")
        });
        if razor || path.to_str().is_none() {
            self.razor_omissions.record(path, subtree);
        }
        let java = path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
            let ext = ext.to_ascii_lowercase();
            ext == "java" || self.extensions.get(&format!(".{ext}")).is_some_and(|s| s == "java")
        });
        if subtree || java || path.to_str().is_none() {
            self.java_omissions.0.record(path, subtree);
        }
    }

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
        self.csharp_authority.visit(self.dir, rel);
        self.razor_authority.visit(self.dir, rel);
        self.cfml_authority.visit(self.dir, rel);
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
            let name = e.file_name();
            let p = rel.join(&name);
            if ft.is_symlink() || !(ft.is_dir() || ft.is_file()) {
                // A symlink may conceal a participating source subtree. Do not follow it.
                self.source_omission(&p, ft.is_symlink());
                continue;
            }
            let abs = self.root.join(&p);
            if ft.is_dir() && hard_dir(&p) {
                // Repository administrative directories are outside the source domain.
                // Other pruned subtrees may contain generated C# declarations.
                if !matches!(name.to_str(), Some(".git" | ".hg" | ".svn" | ".codegraph")) {
                    self.source_omission(&p, true);
                }
                continue;
            }
            if self
                .exclude
                .matched_path_or_any_parents(&abs, ft.is_dir())
                .is_ignore()
            {
                self.source_omission(&p, ft.is_dir());
                continue;
            }
            let android_asset = ft.is_dir() && android_asset_dir(rel, &name);
            let ignored = excluded(stack, &abs, ft.is_dir(), inherited, android_asset);
            // A typed asset root can be restored by an explicit ignore-file negation,
            // not by force-including an otherwise ignored parent.
            if android_asset && ignored {
                self.source_omission(&p, true);
                continue;
            }
            let force = self
                .include
                .matched_path_or_any_parents(&abs, ft.is_dir())
                .is_ignore();
            if ft.is_dir() {
                if ignored && !inherited {
                    for root in self.find_hidden(&p)? {
                        self.source_omission(&root, true);
                        self.discovery
                            .report
                            .embedded_roots
                            .insert(portable(&root)? + "/");
                        self.walk(&root, &mut vec![], false, depth + 1)?;
                    }
                }
                // A pruned subtree must not incur another marker read after bounded discovery.
                if ignored && !self.can_force_below(&p) {
                    self.source_omission(&p, true);
                    continue;
                }
                let prefix = portable(&p)? + "/";
                if ignored && self.discovery.report.embedded_roots.contains(&prefix) {
                    self.source_omission(&p, true);
                    continue;
                }
                match self.classify(&p)? {
                    GitRoot::Worktree => self.source_omission(&p, true),
                    GitRoot::Embedded if !ignored => {
                        // This existing scanner may index a nested checkout, but
                        // the C# source-only marker resolver cannot equate its scope
                        // to an enclosing checkout's project.
                        self.source_omission(&p, true);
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
                self.source_omission(&p, false);
                continue;
            }
            let s = p
                .to_str()
                .context("non-UTF8 source path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            match s.as_str() {
                "go.mod" => self.rank_admitted[0] = true,
                "package.json" => self.rank_admitted[1] = true,
                _ => {}
            }
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let entry_meta = e.metadata()?;
            if ext == "csproj" { self.razor_authority.admit_project(self.dir, &s, &entry_meta); }
            if entry_meta.len() > SOURCE_LIMIT {
                self.source_omission(&p, false);
                self.report.skipped_oversized += 1;
                continue;
            }
            let mut head = Vec::new();
            let override_key = format!(".{ext}");
            if ext == "h" && !self.extensions.contains_key(&override_key) {
                self.dir.open(&p)?.take(32768).read_to_end(&mut head)?;
            }
            let sample = String::from_utf8_lossy(&head);
            let Some(lang) = analysis::source_language(&s, &sample, &self.extensions)
            else {
                self.python_manifest.observe_admitted(&s, &entry_meta);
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
                if ext != "csproj" {
                    self.source_omission(&p, false);
                }
                self.report.skipped_unsupported += 1;
                continue;
            };
            if ext == "cs" && lang != "csharp" {
                // The .cs spelling already proves an omission. Borrow only
                // this field: lang may borrow the extension overrides.
                self.csharp_omissions.record(&p, false);
            }
            if matches!(ext.as_str(), "razor" | "cshtml") && lang != "razor" {
                self.razor_omissions.record(&p, false);
            }
            if ext == "java" && lang != "java" {
                self.java_omissions.0.record(&p, false);
            }
            if lang == "razor" { self.razor_authority.admit_source(self.dir, &s, &entry_meta); }
            if lang == "cfml" { self.cfml_authority.admit(self.dir, &s, &entry_meta); }
            if lang == "csharp" {
                self.csharp_authority.admit(self.dir, &s, &entry_meta);
            }
            if lang == "python" {
                self.python_manifest.observe_source(&s, &entry_meta);
            }
            self.report.total_files += 1;
            *self.report.languages.entry(lang.into()).or_default() += 1;
            let role = analysis::classify(&s);
            self.report.roles_by_language.entry(lang.into()).or_default().observe(&role);
            match role {
                analysis::Role::Fixture(pattern) => {
                    self.report.total_fixture += 1;
                    self.recommend.insert(pattern);
                }
                analysis::Role::Generated => self.report.total_generated += 1,
                analysis::Role::Test => self.report.total_test += 1,
                analysis::Role::Code => self.report.total_code += 1,
            }
            let express_stamp = if self.capture_express
                && crate::express_publication::root_source(&s, lang)
            {
                let stamp = held_names::observe(self.dir, &s, held_names::Kind::Express);
                stamp.matches_entry(&entry_meta).then_some(stamp)
            } else {
                None
            };
            let swift_stamp = if lang == "swift" && held_names::swift_source_path(&s) {
                let stamp = held_names::observe(self.dir, &s, held_names::Kind::SwiftSource);
                stamp.matches_entry(&entry_meta).then_some(stamp)
            } else {
                None
            };
            self.files.push(Entry {
                path: s,
                language: lang.into(),
                express_stamp,
                swift_stamp,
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
    Ok(ProjectPolicy::load(dir)?.repo_id())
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

/// The repair-only strict census may skip only the shared unconditional hard directories.
#[cfg(unix)]
pub(crate) fn hard_repair_dir(path: &Path) -> bool {
    hard_dir(path)
}

pub(crate) fn hard_scope_dir(parent: &Path, piece: &str) -> bool {
    hard_dir(&parent.join(piece)) || android_asset_dir(parent, std::ffi::OsStr::new(piece))
}
