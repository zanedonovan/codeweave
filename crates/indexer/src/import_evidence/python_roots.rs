//! Declared Python flat-module source layout, not a sys.path or installed
//! environment model. Bind exact ordinary module import observations to
//! indexed declared source files; never infer member/call targets.
use super::{children, text, Covered, References};
mod manifest_capture;
use cg_core::{Edge, GraphFile, Node as Symbol, Reference};
pub(crate) use manifest_capture::{Admission, Capture};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use toml_edit::{DocumentMut, TableLike};
use tree_sitter::Node;

pub(crate) const MAX_MANIFEST: usize = 64 * 1024;
pub(crate) const MAX_MODULES: usize = 64;
const MAX_SOURCE: usize = 256 * 1024;
const MAX_SITES: usize = 512;

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub(crate) struct Manifest {
    root: String,
    modules: BTreeSet<String>,
}
fn exact(table: &dyn TableLike, names: &[&str]) -> bool {
    table.len() == names.len() && table.iter().all(|(k, _)| names.contains(&k))
}
fn table<'a>(parent: &'a dyn TableLike, name: &str) -> Option<&'a dyn TableLike> {
    parent.get(name)?.as_table_like()
}
fn version(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
}
fn project_name(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}
fn word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.as_bytes()
            .first()
            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn module(s: &str) -> bool {
    // Exact portable names in the first profile; ambiguity from casefolding
    // is never a reason to choose one of two declared modules.
    word(s)
        && s.bytes().all(|c| !c.is_ascii_uppercase())
        && !matches!(s, "__init__" | "__main__" | "__pycache__")
        && !matches!(
            s,
            "and"
                | "as"
                | "assert"
                | "async"
                | "await"
                | "break"
                | "class"
                | "continue"
                | "def"
                | "del"
                | "elif"
                | "else"
                | "except"
                | "finally"
                | "for"
                | "from"
                | "global"
                | "if"
                | "import"
                | "in"
                | "is"
                | "lambda"
                | "nonlocal"
                | "not"
                | "or"
                | "pass"
                | "raise"
                | "return"
                | "try"
                | "while"
                | "with"
                | "yield"
        )
}
fn root_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s != "src"
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
        && !crate::corpus::hard_scope_dir(Path::new(""), s)
}
fn setuptools_requirement(s: &str) -> bool {
    s == "setuptools"
        || s.strip_prefix("setuptools==")
            .or_else(|| s.strip_prefix("setuptools>="))
            .is_some_and(version)
}
impl Manifest {
    pub(crate) fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_MANIFEST {
            return None;
        }
        let d = std::str::from_utf8(bytes)
            .ok()?
            .parse::<DocumentMut>()
            .ok()?;
        let top = d.as_table();
        if !exact(top, &["build-system", "project", "tool"]) {
            return None;
        }
        let build = table(top, "build-system")?;
        if !exact(build, &["requires", "build-backend"])
            || build.get("build-backend")?.as_str()? != "setuptools.build_meta"
        {
            return None;
        }
        let req = build.get("requires")?.as_array()?;
        if req.len() != 1 || !setuptools_requirement(req.get(0)?.as_str()?) {
            return None;
        }
        let project = table(top, "project")?;
        if !exact(project, &["name", "version"])
            || !project_name(project.get("name")?.as_str()?)
            || !version(project.get("version")?.as_str()?)
        {
            return None;
        }
        let tool = table(top, "tool")?;
        if !exact(tool, &["setuptools"]) {
            return None;
        }
        let config = table(tool, "setuptools")?;
        if !exact(config, &["package-dir", "py-modules"]) {
            return None;
        }
        let mapping = table(config, "package-dir")?;
        if !exact(mapping, &[""]) {
            return None;
        }
        let root = mapping.get("")?.as_str()?.to_owned();
        if !root_name(&root) {
            return None;
        }
        let items = config.get("py-modules")?.as_array()?;
        if !(2..=MAX_MODULES).contains(&items.len()) {
            return None;
        }
        let mut modules = BTreeSet::new();
        for item in items.iter() {
            let name = item.as_str()?;
            if !module(name) || !modules.insert(name.to_owned()) {
                return None;
            }
        }
        Some(Self { root, modules })
    }
    pub(crate) fn root(&self) -> &str {
        &self.root
    }
    pub(crate) fn modules(&self) -> impl Iterator<Item = &str> {
        self.modules.iter().map(String::as_str)
    }
    pub(crate) fn path(&self, name: &str) -> Option<String> {
        self.modules
            .contains(name)
            .then(|| format!("{}/{}.py", self.root, name))
    }
    /// Only the ordinary admitted graph domain is considered. This is not a
    /// Python runtime search-order claim about hidden or installed modules.
    pub(crate) fn admitted(&self, entries: &[crate::corpus::Entry]) -> bool {
        let mut found = BTreeSet::new();
        for entry in entries {
            let p = entry.path.as_str();
            if let Some(name) = self.module_for_path(p) {
                if entry.language != "python" || !found.insert(name) {
                    return false;
                }
                continue;
            }
            // Veto admitted same-stem files/packages and case aliases within
            // the declared root, checkout root, or conventional src root.
            let lower = p.to_ascii_lowercase();
            let (top, child) = lower.split_once('/').unwrap_or((&lower, ""));
            let rel = if top == self.root || top == "src" {
                child
            } else {
                lower.as_str()
            };
            let stem = rel.split(['/', '.']).next().unwrap_or("");
            if self.modules.contains(stem) {
                return false;
            }
        }
        found.len() == self.modules.len()
    }
    pub(crate) fn module_for_path<'a>(&self, path: &'a str) -> Option<&'a str> {
        let (root, leaf) = path.split_once('/')?;
        let stem = leaf.strip_suffix(".py")?;
        (root == self.root && self.modules.contains(stem)).then_some(stem)
    }
}

/// Only an ordinary direct file owner or its directly contained import node.
fn raw_site(f: &GraphFile, r: &Reference) -> bool {
    if r.scip_symbol.is_some()
        || !r.candidates.is_empty()
        || r.reference_kind != "imports"
        || r.source_file_path.as_deref().is_some_and(|p| p != f.path)
    {
        return false;
    }
    let mut files = f
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == f.path && n.language == "python");
    let Some(file) = files.next() else {
        return false;
    };
    if files.next().is_some() {
        return false;
    }
    let mut owners = f.nodes.iter().filter(|n| n.id == r.from_node_id);
    let Some(owner) = owners.next() else {
        return false;
    };
    if owners.next().is_some() || owner.file_path != f.path || owner.language != "python" {
        return false;
    }
    owner.id == file.id
        || owner.kind == "import"
            && f.edges
                .iter()
                .filter(|e| e.kind == "contains" && e.target == owner.id)
                .count()
                == 1
            && f.edges
                .iter()
                .any(|e| e.kind == "contains" && e.source == file.id && e.target == owner.id)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ImportSite {
    caller_path: String,
    owner: String,
    module: String,
    line: u32,
    column: u32,
}
#[derive(Default)]
pub(crate) struct Evidence {
    sites: Vec<ImportSite>,
    clean_files: BTreeSet<String>,
    observations: usize,
    exhausted: bool,
}
impl Evidence {
    /// Call from the existing parsed import-evidence pass on the same captured bytes.
    /// Nondeclared files, relative and dotted imports, nested code, star imports,
    /// and uncertain raw sites retain their existing handling only.
    pub(crate) fn scan(&mut self, manifest: &Manifest, f: &GraphFile, src: &str, root: Node<'_>) {
        if self.exhausted
            || f.language != "python"
            || manifest.module_for_path(&f.path).is_none()
            || src.len() > MAX_SOURCE
            || f.nodes.len() > 4096
            || f.references.len() > 4096
            || f.edges.len() > 8192
            || root.has_error()
            || !f.diagnostics.is_empty()
        {
            return;
        }
        self.clean_files.insert(f.path.clone());
        let refs = References::of(f, "imports", src);
        for stmt in children(root).filter(|n| n.kind() == "import_from_statement") {
            self.observations += 1;
            if self.observations > MAX_SITES {
                self.exhausted = true;
                self.sites.clear();
                return;
            }
            let Some(name) = stmt
                .child_by_field_name("module_name")
                .map(|n| text(n, src))
            else {
                continue;
            };
            let Some(target) = manifest.path(name) else {
                continue;
            };
            if !module(name) || target == f.path {
                continue;
            }
            // Every imported item must be an ordinary explicit identifier
            // (optionally aliased), with its own exact current raw location.
            let mut cursor = stmt.walk();
            let mut locals = BTreeSet::new();
            let mut supported = true;
            for entry in stmt.children_by_field_name("name", &mut cursor) {
                let names = match entry.kind() {
                    "aliased_import" => entry
                        .child_by_field_name("name")
                        .zip(entry.child_by_field_name("alias")),
                    "dotted_name" | "identifier" => Some((entry, entry)),
                    _ => None,
                };
                let Some((imported, local)) = names else {
                    supported = false;
                    break;
                };
                let a = text(imported, src);
                let b = text(local, src);
                if !word(a) || !word(b) || !locals.insert(b) || locals.len() > 32 {
                    supported = false;
                    break;
                }
                if !refs.at(local, b).is_some_and(|r| raw_site(f, r)) {
                    supported = false;
                    break;
                }
            }
            if !supported || locals.is_empty() {
                continue;
            }
            // The extractor separately records the module spelling at the
            // whole import statement. Bind that one observation to a file;
            // imported values and aliases keep their ordinary interpretation.
            let Some(r) = refs.at(stmt, name).filter(|r| raw_site(f, r)) else {
                continue;
            };
            // The public unresolved counter keys by owner and coordinate.
            // Do not resolve a different raw record sharing that coordinate.
            if f.references
                .iter()
                .filter(|other| {
                    other.from_node_id == r.from_node_id
                        && other.line == r.line
                        && other.column == r.column
                })
                .count()
                != 1
            {
                continue;
            }
            self.sites.push(ImportSite {
                caller_path: f.path.clone(),
                owner: r.from_node_id.clone(),
                module: name.into(),
                line: r.line,
                column: r.column,
            });
        }
    }
}

/// Candidate on exact captured file facts. Publication additionally joins the
/// held admitted manifest and refuses a competing ordinary edge at the site.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub(crate) struct PendingLink {
    pub source_path: String,
    pub source_id: String,
    pub target_path: String,
    pub target_id: String,
    pub module: String,
    pub line: u32,
    pub column: u32,
}
impl PendingLink {
    pub(crate) fn same_site(&self, edge: &Edge) -> bool {
        edge.source == self.source_id
            && edge.line == Some(self.line)
            && edge.column == Some(self.column)
    }
    pub(crate) fn edge(&self) -> Edge {
        Edge {
            source: self.source_id.clone(),
            target: self.target_id.clone(),
            kind: "possible_module_source_target".into(),
            line: Some(self.line),
            column: Some(self.column),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":"python-explicit-setuptools-py-module","runtimeVerified":false,"packagingDeclared":true}),
        }
    }
}
fn unique_file(f: &GraphFile) -> Option<&Symbol> {
    if f.language != "python" || !f.diagnostics.is_empty() {
        return None;
    }
    let mut nodes = f
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == f.path && n.language == "python");
    let file = nodes.next()?;
    nodes.next().is_none().then_some(file)
}
impl Evidence {
    pub(crate) fn pending(
        &self,
        manifest: &Manifest,
        files: &[GraphFile],
        covered: &Covered<'_>,
    ) -> Vec<PendingLink> {
        if self.exhausted {
            return Vec::new();
        }
        let mut paths = BTreeMap::<&str, Option<&GraphFile>>::new();
        let mut counts = BTreeMap::<&str, usize>::new();
        // Bounded candidate ID census; no global name join or suffix search.
        for f in files
            .iter()
            .filter(|f| manifest.module_for_path(&f.path).is_some())
        {
            paths
                .entry(&f.path)
                .and_modify(|v| *v = None)
                .or_insert(Some(f));
            if let Some(node) = unique_file(f) {
                counts.insert(&node.id, 0);
            }
        }
        for s in &self.sites {
            counts.insert(&s.owner, 0);
        }
        for n in files.iter().flat_map(|f| &f.nodes) {
            if let Some(c) = counts.get_mut(n.id.as_str()) {
                *c += 1;
            }
        }
        let mut out = Vec::new();
        for site in &self.sites {
            let Some(target) = manifest.path(&site.module) else {
                continue;
            };
            if !self.clean_files.contains(&site.caller_path)
                || !self.clean_files.contains(&target)
                || covered.contains(site.caller_path.as_str())
                || covered.contains(target.as_str())
                || counts.get(site.owner.as_str()) != Some(&1)
            {
                continue;
            }
            let Some(Some(from)) = paths.get(site.caller_path.as_str()) else {
                continue;
            };
            let mut refs = from.references.iter().filter(|r| {
                r.from_node_id == site.owner
                    && r.line == site.line
                    && r.column == site.column
                    && r.reference_kind == "imports"
                    && r.reference_name == site.module
            });
            let Some(raw) = refs.next() else { continue };
            if refs.next().is_some() || !raw_site(from, raw) {
                continue;
            }
            let Some(Some(to)) = paths.get(target.as_str()) else {
                continue;
            };
            let Some(node) = unique_file(to) else {
                continue;
            };
            if counts.get(node.id.as_str()) != Some(&1) {
                continue;
            }
            out.push(PendingLink {
                source_path: site.caller_path.clone(),
                source_id: site.owner.clone(),
                target_path: target,
                target_id: node.id.clone(),
                module: site.module.clone(),
                line: site.line,
                column: site.column,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CONFIG:&str="[build-system]\nrequires=['setuptools>=61']\nbuild-backend='setuptools.build_meta'\n[project]\nname='fixture-declared-root'\nversion='0.1.0'\n[tool.setuptools]\npackage-dir={''='pkg'}\npy-modules=['foo','bar']\n";
    #[test]
    fn declared_python_modules_parse_one_literal_package_dir_without_dynamic_build_configuration() {
        let manifest = Manifest::parse(CONFIG.as_bytes()).unwrap();
        assert_eq!(manifest.root(), "pkg");
        assert_eq!(manifest.modules().collect::<Vec<_>>(), ["bar", "foo"]);
        assert_eq!(manifest.path("foo").as_deref(), Some("pkg/foo.py"));
        assert_eq!(manifest.module_for_path("pkg/bar.py"), Some("bar"));
        for invalid in [
            CONFIG.replace("'fixture-declared-root'", "'-fixture'"),
            CONFIG.replace("'fixture-declared-root'", "'fixture.'"),
            CONFIG.replace("'fixture-declared-root'", "'_'"),
            CONFIG.replace("'pkg'", "'../pkg'"),
            CONFIG.replace("'pkg'", "'src'"),
            CONFIG.replace("'pkg'", "'pkg/nested'"),
            CONFIG.replace("'foo','bar'", "'foo','foo'"),
            CONFIG.replace("'foo','bar'", "'foo','Foo'"),
            CONFIG.replace("'foo','bar'", "'foo','bar','__init__'"),
            CONFIG.replace("py-modules=", "packages="),
            CONFIG.replace("setuptools.build_meta", "backend.local"),
            CONFIG.replace("requires=", "backend-path=['.']\nrequires="),
            CONFIG.replace(
                "package-dir={''='pkg'}",
                "package-dir={''='pkg',foo='other'}",
            ),
            CONFIG.replace(
                "py-modules=['foo','bar']",
                "py-modules=['foo','bar']\npy-modules=['foo','bar']",
            ),
            CONFIG.replace("version='0.1.0'", "dynamic=['version']"),
            format!("{CONFIG}\n[tool.setuptools.cmdclass]\nbuild='custom.Build'\n"),
        ] {
            assert!(Manifest::parse(invalid.as_bytes()).is_none(), "{invalid}");
        }
    }
    #[test]
    fn declared_python_module_candidates_keep_exact_raw_import_sites_and_file_identity() {
        let manifest = Manifest::parse(CONFIG.as_bytes()).unwrap();
        let src = "from foo import widget, helper as callback\nregistry = [widget]\n";
        let f = cg_extract::extract("pkg/bar.py", src, "python").unwrap();
        let t = cg_extract::extract(
            "pkg/foo.py",
            "widget = {\"n\": 1}\ndef helper():\n    return 1\n",
            "python",
        )
        .unwrap();
        let decoy = cg_extract::extract("other/foo.py", "widget = 999\n", "python").unwrap();
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&cg_kernel::grammar_for("python").unwrap())
            .unwrap();
        let tree = parser.parse(src, None).unwrap();
        let mut e = Evidence::default();
        e.scan(&manifest, &f, src, tree.root_node());
        let target_src = "widget = {\"n\": 1}\ndef helper():\n    return 1\n";
        let target_tree = parser.parse(target_src, None).unwrap();
        e.scan(&manifest, &t, target_src, target_tree.root_node());
        let files = [f, t, decoy];
        let links = e.pending(&manifest, &files, &BTreeSet::new());
        assert_eq!(links.len(), 1);
        assert!(links.iter().all(|s| s.source_path == "pkg/bar.py"
            && s.target_path == "pkg/foo.py"
            && s.target_id == "file:pkg/foo.py"
            && s.line == 1));
        assert_eq!(links[0].column, 0);
        for path in ["pkg/bar.py", "pkg/foo.py"] {
            assert!(e
                .pending(&manifest, &files, &BTreeSet::from([path]))
                .is_empty());
        }
        assert!(e
            .pending(
                &manifest,
                &[files[0].clone(), files[2].clone()],
                &BTreeSet::new()
            )
            .is_empty());
    }
}
