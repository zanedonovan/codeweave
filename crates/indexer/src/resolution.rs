//! Evidence-based fallback resolution (deliberately less aggressive than
//! upstream's name matcher). No graph-wide lookup by unqualified name.
mod callbacks;
mod cfml;
mod pascal_constants;
use crate::corpus::optional_text;
use anyhow::Result;
pub(crate) use callbacks::{drain as drain_callbacks, key as callback_key, values_enabled};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Node, Reference};
pub(crate) use pascal_constants::reads as pascal_constant_reads;
pub(crate) const PYTHON_SCRIPT_MODULE_BASIS: &str = "python-local-script-module";
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
pub fn go_package(src: &str) -> Option<&str> {
    // Build tags and package comments precede the declaration. Never select
    // a line that only looks like "package decoy" inside a multiline comment.
    let mut code = src.trim_start_matches('\u{feff}');
    loop {
        code = code.trim_start();
        if let Some(comment) = code.strip_prefix("//") {
            code = comment.split_once('\n')?.1;
            continue;
        }
        if let Some(comment) = code.strip_prefix("/*") {
            code = comment.split_once("*/")?.1;
            continue;
        }
        break;
    }
    let rest = code.strip_prefix("package")?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    if !rest
        .chars()
        .next()
        .is_some_and(|c| c == '_' || c.is_alphabetic())
    {
        return None;
    }
    let end = rest
        .find(|c: char| c != '_' && !c.is_alphanumeric())
        .unwrap_or(rest.len());
    (end > 0).then_some(&rest[..end])
}
pub struct GoModules(pub BTreeMap<String, String>);
impl GoModules {
    pub fn load(dir: &Dir, fs: &[GraphFile]) -> Result<Self> {
        let mut seen = BTreeSet::new();
        let mut modules = BTreeMap::new();
        for f in fs.iter().filter(|f| f.language == "go") {
            for root in Path::new(&f.path).ancestors().skip(1) {
                if !seen.insert(root.to_owned()) {
                    continue;
                }
                if let Some(text) = optional_text(dir, &root.join("go.mod"))? {
                    if let Some(m) = text
                        .lines()
                        .find_map(|s| s.trim_start().strip_prefix("module ").map(str::trim))
                        .and_then(|s| s.split_whitespace().next())
                    {
                        modules.insert(
                            root.to_str()
                                .unwrap_or("")
                                .replace(std::path::MAIN_SEPARATOR, "/"),
                            m.trim_matches('"').into(),
                        );
                    }
                }
            }
        }
        Ok(Self(modules))
    }
}
pub(crate) fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c == '_' || c == '$' || c.is_alphanumeric())
}
pub(crate) fn norm(path: &Path) -> Option<String> {
    let mut out = vec![];
    for c in path.components() {
        match c {
            Component::Normal(s) => out.push(s.to_str()?),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop()?;
            }
            _ => return None,
        }
    }
    Some(out.join("/"))
}
fn parent(s: &str) -> &str {
    s.rsplit_once('/').map_or("", |(d, _)| d)
}
fn any_name(n: &Node, r: &str) -> bool {
    // Bodyless interface contracts are navigation declarations, not ordinary
    // invocation/value targets. The native source graph never infers dispatch.
    if n.is_ts_interface_signature() {
        return false;
    }
    if matches!(
        n.kind.as_str(),
        "import" | "export" | "file" | "parameter" | "native_registration_site"
    ) {
        return false;
    }
    match r {
        "calls" | "function_ref" => matches!(n.kind.as_str(), "function" | "method"),
        "instantiates" => matches!(n.kind.as_str(), "class" | "struct" | "enum" | "component"),
        _ => true,
    }
}
#[derive(Clone, Debug)]
struct Binding {
    module: String,
    local: String,
    exported: Option<String>,
}
fn named(module: &str, items: &str, out: &mut Vec<Binding>) {
    for pair in items.trim_matches(['(', ')', '{', '}']).split(',') {
        let p: Vec<_> = pair.split_whitespace().collect();
        let p = if p.first() == Some(&"type") {
            &p[1..]
        } else {
            &p[..]
        };
        let (origin, alias) = match p {
            [a] => (*a, *a),
            [a, "as", b] => (*a, *b),
            _ => continue,
        };
        if ident(origin) && ident(alias) {
            out.push(Binding {
                module: module.into(),
                local: alias.into(),
                exported: Some(origin.into()),
            })
        }
    }
}
/// `from m import m` produces two imports with the same spelling: the module
/// occupies the statement origin, the explicit member its actual name site.
/// Preserve those distinct dependencies. An unindexed external module must not
/// fall through to a same-named local function or a file in a different package.
fn module_import_sites(f: &GraphFile) -> BTreeMap<&str, Vec<&Node>> {
    let mut sites = BTreeMap::<&str, Vec<&Node>>::new();
    if f.language == "python" {
        for n in f.nodes.iter().filter(|n| n.kind == "import") {
            sites.entry(n.name.as_str()).or_default().push(n);
        }
    }
    sites
}
fn is_module_site(r: &Reference, sites: &BTreeMap<&str, Vec<&Node>>) -> bool {
    r.reference_kind == "imports"
        && sites.get(r.reference_name.as_str()).is_some_and(|nodes| {
            nodes.iter().any(|n| match n.signature.as_deref() {
                Some(sig) if sig.starts_with("from ") => {
                    (r.line, r.column) == (n.start_line, n.start_column)
                }
                Some(sig) if sig.starts_with("import ") => {
                    (n.start_line, n.start_column) <= (r.line, r.column)
                        && (r.line, r.column) < (n.end_line, n.end_column)
                }
                _ => false,
            })
        })
}
fn bindings(f: &GraphFile) -> Vec<Binding> {
    let mut out = vec![];
    for n in f.nodes.iter().filter(|n| n.kind == "import") {
        let sig = n
            .signature
            .as_deref()
            .unwrap_or("")
            .trim()
            .trim_end_matches(';');
        match f.language.as_str() {
            "python" => {
                if let Some((module, items)) = sig
                    .strip_prefix("from ")
                    .and_then(|s| s.split_once(" import "))
                {
                    named(module, items.trim(), &mut out)
                } else if let Some(items) = sig.strip_prefix("import ") {
                    for item in items.split(',') {
                        let v: Vec<_> = item.split_whitespace().collect();
                        match v.as_slice() {
                            [module] => out.push(Binding {
                                module: module.to_string(),
                                local: module.to_string(),
                                exported: None,
                            }),
                            [module, "as", name] => out.push(Binding {
                                module: module.to_string(),
                                local: name.to_string(),
                                exported: None,
                            }),
                            _ => {}
                        }
                    }
                }
            }
            "typescript" | "javascript" | "tsx" | "jsx" | "arkts" => {
                if let Some((_, tail)) = sig.split_once('{') {
                    if let Some((items, _)) = tail.split_once('}') {
                        named(&n.name, items, &mut out);
                    }
                }
                if let Some((_, t)) = sig.split_once("* as ") {
                    if let Some(a) = t.split_whitespace().next().filter(|a| ident(a)) {
                        out.push(Binding {
                            module: n.name.clone(),
                            local: a.into(),
                            exported: None,
                        });
                    }
                }
            }
            "rust" => {
                if let Some(p) = sig.strip_prefix("pub ").unwrap_or(sig).strip_prefix("use ") {
                    if let Some((m, t)) = p.split_once("::{") {
                        if let Some(items) = t.strip_suffix('}') {
                            named(m, items, &mut out);
                        }
                    } else if let Some((m, i)) = p.rsplit_once("::") {
                        named(m, i, &mut out);
                    }
                }
            }
            _ => {}
        }
    }
    out
}
pub(crate) fn python_mappings(f: &GraphFile) -> Vec<crate::import_catalog::ImportMapping> {
    bindings(f)
        .into_iter()
        .map(|b| {
            let local = if b.exported.is_none() && b.local == b.module {
                b.local.split('.').next().unwrap_or(&b.local).to_owned()
            } else {
                b.local
            };
            crate::import_catalog::ImportMapping {
                local_name: local,
                specifier: b.module,
                imported_name: b.exported,
                type_only: false,
            }
        })
        .collect()
}
pub(crate) fn module_paths(file: &GraphFile, module: &str) -> Vec<String> {
    let here = Path::new(parent(&file.path));
    let mut roots = vec![];
    let exts: &[&str];
    let entries: &[&str];
    match file.language.as_str() {
        "typescript" | "javascript" | "tsx" | "jsx" | "arkts" => {
            if !module.starts_with('.') {
                return vec![];
            }
            roots.push(here.join(module));
            exts = &["ts", "tsx", "js", "jsx", "mts", "mjs", "cts", "cjs"];
            entries = &["index.ts", "index.tsx", "index.js", "index.jsx"];
        }
        "python" => {
            let dots = module.bytes().take_while(|c| *c == b'.').count();
            let suffix = module[dots..].replace('.', "/");
            if dots > 0 {
                let mut r = here.to_owned();
                for _ in 1..dots {
                    if !r.pop() {
                        return vec![];
                    }
                }
                roots.push(r.join(&suffix));
            } else {
                roots.push(Path::new("").join(&suffix));
                if let Some(base) = here
                    .ancestors()
                    .find(|p| p.file_name().is_some_and(|n| n == "src"))
                {
                    roots.push(base.join(&suffix));
                }
            }
            exts = &["py", "pyi"];
            entries = &["__init__.py"];
        }
        "rust" => {
            let mut seg = module.split("::");
            let first = seg.next().unwrap_or("");
            let crate_root = here
                .ancestors()
                .find(|p| p.file_name().is_some_and(|n| n == "src"))
                .unwrap_or(Path::new(""));
            let mut base;
            match first {
                "crate" => base = crate_root.to_owned(),
                "self" | "super" => {
                    base = here.to_owned();
                    if !matches!(
                        Path::new(&file.path).file_name().and_then(|s| s.to_str()),
                        Some("lib.rs" | "main.rs" | "mod.rs")
                    ) {
                        if let Some(stem) = Path::new(&file.path).file_stem() {
                            base.push(stem);
                        }
                    }
                    if first == "super" && (base == crate_root || !base.pop()) {
                        return vec![];
                    }
                }
                _ => return vec![],
            }
            let mut parents = first == "super";
            for part in seg {
                if part == "super" {
                    if !parents || base == crate_root || !base.pop() {
                        return vec![];
                    }
                } else if ident(part) {
                    parents = false;
                    base.push(part);
                } else {
                    return vec![];
                }
            }
            roots.push(base);
            exts = &["rs"];
            entries = &["mod.rs"];
        }
        _ => return vec![],
    }
    let mut paths = BTreeSet::new();
    for root in roots {
        if let Some(base) = norm(&root) {
            paths.insert(base.clone());
            if matches!(file.language.as_str(), "typescript" | "tsx") && base.ends_with(".js") {
                let stem = base.trim_end_matches(".js");
                paths.insert(format!("{stem}.ts"));
                paths.insert(format!("{stem}.tsx"));
            }
            for ext in exts {
                paths.insert(format!("{base}.{ext}"));
            }
            for entry in entries {
                paths.insert(if base.is_empty() {
                    entry.to_string()
                } else {
                    format!("{base}/{entry}")
                });
            }
        }
    }
    paths.into_iter().collect()
}
type Directory<'a> = BTreeMap<&'a str, BTreeMap<&'a str, Vec<&'a Node>>>;
fn find<'a>(lookup: &Directory<'a>, p: &str, name: &str, kind: &str) -> Vec<&'a Node> {
    lookup
        .get(p)
        .and_then(|m| m.get(name))
        .into_iter()
        .flatten()
        .copied()
        .filter(|n| any_name(n, kind))
        .collect()
}
fn unique<T: Ord>(mut v: Vec<T>) -> Option<T> {
    v.sort();
    v.dedup();
    (v.len() == 1).then(|| v.pop().unwrap())
}
struct Lookup<'a> {
    files: Directory<'a>,
    parents: BTreeMap<&'a str, &'a str>,
    nodes: BTreeMap<&'a str, &'a Node>,
    python_by_module_leaf: BTreeMap<&'a str, Vec<(&'a GraphFile, &'a Node)>>,
    go: BTreeMap<(String, String), Vec<String>>,
    pkg_dirs: BTreeMap<(String, String), Vec<String>>,
}
impl<'a> Lookup<'a> {
    fn new(files: &'a [GraphFile], pkgs: &BTreeMap<String, String>, mods: &GoModules) -> Self {
        let mut lookup = Self {
            files: BTreeMap::new(),
            parents: BTreeMap::new(),
            nodes: BTreeMap::new(),
            python_by_module_leaf: BTreeMap::new(),
            go: BTreeMap::new(),
            pkg_dirs: BTreeMap::new(),
        };
        for f in files {
            let names = lookup.files.entry(&f.path).or_default();
            for e in f.edges.iter().filter(|e| e.kind == "contains") {
                lookup.parents.insert(&e.target, &e.source);
            }
            for n in &f.nodes {
                if n.is_ts_interface_signature() { continue; }
                lookup.nodes.insert(&n.id, n);
                names.entry(n.name.as_str()).or_default().push(n);
                if f.language == "python" && n.kind == "file" && n.file_path == f.path {
                    let leaf = f.path.rsplit('/').next().unwrap_or(&f.path);
                    let module_leaf = if leaf == "__init__.py" {
                        parent(&f.path).rsplit('/').next()
                    } else {
                        leaf.strip_suffix(".py")
                    };
                    if let Some(key) = module_leaf.filter(|key| !key.is_empty()) {
                        lookup.python_by_module_leaf.entry(key).or_default().push((f, n));
                    }
                }
            }
            if let Some(pkg) = pkgs.get(&f.path) {
                let d = parent(&f.path);
                lookup
                    .pkg_dirs
                    .entry((d.into(), pkg.clone()))
                    .or_default()
                    .push(f.path.clone());
                if let Some((root, m)) = mods
                    .0
                    .iter()
                    .filter(|(root, _)| {
                        root.is_empty()
                            || d == *root
                            || d.strip_prefix(root.as_str())
                                .is_some_and(|p| p.starts_with('/'))
                    })
                    .max_by_key(|(r, _)| r.len())
                {
                    let rel = d.strip_prefix(root).unwrap_or("").trim_start_matches('/');
                    let key = if rel.is_empty() {
                        m.clone()
                    } else {
                        format!("{m}/{rel}")
                    };
                    lookup
                        .go
                        .entry((key, pkg.clone()))
                        .or_default()
                        .push(f.path.clone());
                }
            }
        }
        lookup
    }
    fn python_import_file(
        &self, f: &GraphFile, module: &str, covered: &BTreeSet<&str>,
    ) -> Option<(String, &'static str)> {
        let package_only = module.trim_matches('.').is_empty();
        let candidates: Vec<String> = module_paths(f, module)
            .into_iter()
            .filter(|p| {
                p.ends_with(".py") && (!package_only || p.rsplit('/').next() == Some("__init__.py"))
            })
            .filter_map(|path| {
                self.files
                    .get(path.as_str())?
                    .values()
                    .flatten()
                    .find(|n| n.kind == "file")
                    .map(|n| n.id.clone())
            })
            .collect();
        if !candidates.is_empty() {
            return unique(candidates).map(|id| (id, "python-import-file"));
        }

        // A standalone script's directory can be its import root, even when
        // it is not the checkout root or src/. The upstream suffix lookup
        // recovers this dependency; keep it source-only and never guess a
        // callable or a competing package from the spelling.
        let dir = parent(&f.path);
        if dir.is_empty()
            || !f.diagnostics.is_empty()
            || self.files.contains_key(format!("{dir}/__init__.py").as_str())
            || !module.split('.').all(|part| {
                part.chars().next().is_some_and(|c| c == '_' || c.is_alphabetic())
                    && part.chars().all(|c| c == '_' || c.is_alphanumeric())
            })
        {
            return None;
        }
        let suffix = module.replace('.', "/");
        let file_suffix = format!("{suffix}.py");
        let package_suffix = format!("{suffix}/__init__.py");
        let leaf = module.rsplit('.').next()?;
        let ends_with = |path: &str, tail: &str| {
            path == tail || path.strip_suffix(tail).is_some_and(|prefix| prefix.ends_with('/'))
        };
        let mut matches = self.python_by_module_leaf.get(leaf).into_iter().flatten()
            .filter(|(candidate, _)| {
                ends_with(&candidate.path, &file_suffix)
                    || ends_with(&candidate.path, &package_suffix)
            });
        let (candidate, node) = matches.next()?;
        if matches.next().is_some()
            || candidate.path == f.path
            || covered.contains(candidate.path.as_str())
            || !candidate.diagnostics.is_empty()
            || node.language != "python"
            || node.scip_symbol.is_some()
            || (candidate.path != format!("{dir}/{file_suffix}")
                && candidate.path != format!("{dir}/{package_suffix}"))
        {
            return None;
        }
        Some((node.id.clone(), PYTHON_SCRIPT_MODULE_BASIS))
    }
    fn visible(&self, target: &Node, from: &Reference, external: bool) -> bool {
        let Some(&parent) = self.parents.get(target.id.as_str()) else {
            return false;
        };
        if self.nodes.get(parent).is_some_and(|n| n.kind == "file") {
            return true;
        }
        if external {
            return false;
        }
        let mut current = from.from_node_id.as_str();
        for _ in 0..96 {
            if current == parent {
                return true;
            }
            let Some(&up) = self.parents.get(current) else {
                break;
            };
            current = up;
        }
        false
    }
    fn imported(&self, path: &str, name: &str, r: &Reference) -> Vec<&'a Node> {
        find(&self.files, path, name, &r.reference_kind)
            .into_iter()
            .filter(|n| self.visible(n, r, true))
            .collect()
    }
    fn typed_member(&self, file: &GraphFile, r: &Reference, type_name: &str) -> Option<String> {
        let (_, member) = r.reference_name.split_once('.')?;
        let file_symbols = self.files.get(file.path.as_str())?;
        let classes: Vec<_> = file_symbols
            .get(type_name)?
            .iter()
            .copied()
            .filter(|n| n.kind == "class")
            .collect();
        let [class] = classes.as_slice() else {
            return None;
        };
        if !self.visible(class, r, false) {
            return None;
        }
        unique(
            file_symbols
                .get(member)?
                .iter()
                .copied()
                .filter(|n| {
                    n.kind=="method" && self.parents.get(n.id.as_str())==Some(&class.id.as_str())
                // A synthetic contains edge for an extension outside the class
                // is not evidence that the class actually declares this method.
                && (class.start_line,class.start_column)<(n.start_line,n.start_column)
                && (n.end_line,n.end_column)<=(class.end_line,class.end_column)
                })
                .map(|n| n.id.clone())
                .collect(),
        )
    }
    fn target(
        &self,
        f: &GraphFile,
        r: &Reference,
        bs: &[Binding],
        pkgs: &BTreeMap<String, String>,
        import_blocked: bool,
        rust_managed: bool,
        es: &crate::es_modules::Modules,
        paths: &crate::project_paths::Paths,
    ) -> Option<(String, &'static str)> {
        let k = r.reference_kind.as_str();
        let word = r.reference_name.as_str();
        if k == "imports" && matches!(f.language.as_str(), "lua" | "luau" | "r") {
            // A package label is not a function/variable in this source file.
            // A separate checkout-bound Lua layout may supply a file edge.
            return None;
        }
        if matches!(k, "contains" | "exports")
            || (import_blocked && f.language == "csharp" && k == "references")
        {
            return None;
        }
        if ident(word) && !crate::project_paths::component_language(&f.language) {
            let local: Vec<_> = find(&self.files, &f.path, word, k)
                .into_iter()
                .filter(|n| self.visible(n, r, false))
                .collect();
            if !local.is_empty() {
                return unique(local.into_iter().map(|n| n.id.clone()).collect())
                    .map(|t| (t, "same-file"));
            }
        }
        // A C++ namespace-qualified free function is distinct from a
        // class method. Only resolve a literal qualified identity in this TU;
        // never compare its trailing name across translation units.
        if f.language == "cpp" && k == "calls" && word.contains("::") {
            let from = self.nodes.get(r.from_node_id.as_str())?;
            if !from.qualified_name.contains("::") || word.starts_with("::") {
                let qualified = word.trim_start_matches("::");
                if qualified.split("::").all(ident) {
                    if let Some((_, leaf)) = qualified.rsplit_once("::") {
                        return unique(
                            find(&self.files, &f.path, leaf, k)
                                .into_iter()
                                .filter(|n| n.kind == "function" && n.qualified_name == qualified)
                                .map(|n| n.id.clone())
                                .collect(),
                        )
                        .map(|id| (id, "qualified-free-function"));
                    }
                }
            }
        }
        if import_blocked || (rust_managed && matches!(k, "imports" | "calls")) {
            return None;
        }
        if let Some(current) = es.0.get(&f.path) {
            if k == "imports" {
                // A reference to the module itself is a dependency on its
                // indexed file, regardless of how its declarations are named.
                if let Some(path) = paths.module(&f.path, word) {
                    return self
                        .files
                        .get(path.as_str())?
                        .values()
                        .flatten()
                        .find(|n| n.kind == "file")
                        .map(|n| (n.id.clone(), "esm-file"));
                }
            }
            let component_use = current.template_use(r);
            if component_use == Some(false) {
                return None;
            }
            if let Some((p, name)) = es.target(
                paths,
                &f.path,
                r,
                component_use == Some(true)
                    || matches!(k, "calls" | "instantiates" | "function_ref"),
            ) {
                if let Some(id) = es.0.get(&p).and_then(|module| module.component_id()) {
                    let component = self.nodes.get(id)?;
                    if component.name == name && matches!(k, "references" | "instantiates") {
                        return Some((id.into(), "esm-component-export"));
                    }
                    return None;
                }
                return unique(
                    self.imported(&p, &name, r)
                        .iter()
                        .map(|n| n.id.clone())
                        .collect(),
                )
                .map(|id| (id, "esm-export"));
            }
            // Do not fall back to treating an unexported ES module binding as public.
            return None;
        }
        let mut matches = vec![];
        for b in bs {
            if f.language == "python" {
                // In `from pkg import module as m; m.f()`, "module"
                // names a file only if no conflicting package attribute is
                // present. Resolve relative members in their own package root.
                if let (Some(item), Some(rest)) =
                    (&b.exported, word.strip_prefix(&format!("{}.", b.local)))
                {
                    if ident(rest)
                        && !module_paths(f, &b.module).iter().any(|p| {
                            self.files
                                .get(p.as_str())
                                .is_some_and(|m| m.contains_key(item.as_str()))
                        })
                    {
                        let sep = if b.module.ends_with('.') { "" } else { "." };
                        let sub = format!("{}{sep}{item}", b.module);
                        for path in module_paths(f, &sub) {
                            matches.extend(
                                self.imported(&path, rest, r)
                                    .into_iter()
                                    .map(|n| n.id.clone()),
                            );
                        }
                    }
                }
            }
            let exported = match &b.exported {
                Some(name) if b.local == word => name.as_str(),
                None => match word.strip_prefix(&format!("{}.", b.local)) {
                    Some(x) if ident(x) => x,
                    _ => continue,
                },
                _ => continue,
            };
            for p in module_paths(f, &b.module) {
                matches.extend(self.imported(&p, exported, r).iter().map(|n| n.id.clone()));
            }
        }
        if f.language == "rust" && word.contains("::") {
            let (m, name) = word.rsplit_once("::")?;
            for p in module_paths(f, m) {
                matches.extend(self.imported(&p, name, r).iter().map(|n| n.id.clone()));
            }
        }
        if f.language == "go" {
            if let Some((qual, name)) = word.split_once('.') {
                if ident(name) {
                    for n in f.nodes.iter().filter(|n| n.kind == "import") {
                        let alias = n
                            .signature
                            .as_deref()
                            .and_then(|s| s.split_once('"'))
                            .map(|(a, _)| a.trim())
                            .unwrap_or("");
                        for ((module, pkg), paths) in self
                            .go
                            .range((n.name.clone(), String::new())..)
                            .take_while(|((m, _), _)| m == &n.name)
                        {
                            let _ = module;
                            if (alias.is_empty() && pkg == qual)
                                || (!alias.is_empty() && alias == qual)
                            {
                                for p in paths {
                                    matches.extend(
                                        self.imported(p, name, r).iter().map(|n| n.id.clone()),
                                    );
                                }
                            }
                        }
                    }
                }
            } else if ident(word) {
                if let Some(pkg) = pkgs.get(&f.path) {
                    if let Some(paths) = self.pkg_dirs.get(&(parent(&f.path).into(), pkg.clone())) {
                        for p in paths {
                            matches.extend(self.imported(p, word, r).iter().map(|n| n.id.clone()));
                        }
                    }
                }
            }
        }
        unique(matches).map(|id| (id, "import-or-package"))
    }
}
/// Attach Go methods declared outside their owner's file without reusing a
/// same-named type from another directory/package or choosing a build variant.
pub fn go_owners(fs: &mut [GraphFile], pkgs: &BTreeMap<String, String>) {
    type Key = (String, String, String);
    let mut owners: BTreeMap<Key, Vec<(usize, String)>> = BTreeMap::new();
    let mut methods = Vec::new();
    for (i, f) in fs.iter().enumerate() {
        let Some(pkg) = pkgs.get(&f.path) else {
            continue;
        };
        let key = |name: &str| (parent(&f.path).to_owned(), pkg.clone(), name.to_owned());
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "struct" | "type_alias") && n.qualified_name == n.name {
                owners
                    .entry(key(&n.name))
                    .or_default()
                    .push((i, n.id.clone()));
            }
            if n.kind == "method" {
                if let Some((ty, name)) = n.qualified_name.split_once("::") {
                    if name == n.name && ident(ty) {
                        methods.push((i, key(ty), n.id.clone()));
                    }
                }
            }
        }
    }
    for (i, k, m) in methods {
        let Some(candidates) = owners.get(&k) else {
            continue;
        };
        let [(owner_file, owner)] = candidates.as_slice() else {
            continue;
        };
        if *owner_file == i {
            continue;
        }
        fs[*owner_file].edges.push(Edge {
            source: owner.clone(),
            target: m,
            kind: "contains".into(),
            provenance: "heuristic".into(),
            metadata: json!({"basis":"go-package-receiver"}),
            ..Default::default()
        });
    }
}
pub(crate) fn mapped_cfml_links(
    fs: &[GraphFile], covered: &BTreeSet<&str>, authority: &crate::corpus::CfmlAuthority,
) -> BTreeMap<String, Vec<Edge>> {
    cfml::mapped_links(fs, covered, authority)
}
pub fn resolve(
    fs: &[GraphFile],
    covered: &BTreeSet<&str>,
    pkgs: &BTreeMap<String, String>,
    mods: &GoModules,
    receiver_hints: &BTreeMap<String, super::receivers::Hints>,
    shadowed: &BTreeMap<String, BTreeSet<usize>>,
    local_call_vetoes: &BTreeMap<String, super::lexical::local_calls::Guard>,
    es: &crate::es_modules::Modules,
    paths: &crate::project_paths::Paths,
    iac_attrs: &crate::iac_links::Attrs,
    factories: &crate::factories::Groups,
    rust_managed: &BTreeSet<&str>,
) -> (Vec<Vec<Edge>>, usize) {
    let mut attempted = 0;
    let infrastructure = crate::iac_links::Context::new(fs);
    let cfml = cfml::Files::new(fs);
    let lookup = Lookup::new(fs, pkgs, mods);
    let scope = callbacks::Scope::new(fs);
    let result = fs
        .iter()
        .map(|f| {
            if covered.contains(f.path.as_str()) {
                return vec![];
            }
            let bs = bindings(f);
            let python_modules = module_import_sites(f);
            let callback = callbacks::Site {
                lookup: &lookup,
                scope: &scope,
                f,
                bs: &bs,
                pkgs,
                es,
                paths,
                covered,
            };
            let mut out = vec![];
            let mut dedup = BTreeSet::new();
            for (i, r) in f.references.iter().enumerate() {
                attempted += 1;
                // The XML extractor emits references only for SQL-map includes.
                // All such sites belong to the source-certified Java/XML bridge;
                // bare-name fallback would otherwise bypass its authority census.
                if f.language == "xml" && r.reference_kind == "references" {
                    continue;
                }
                let local_guard = local_call_vetoes.get(&f.path).and_then(|sites| sites.get(&i));
                if local_guard.is_some_and(Option::is_none) {
                    continue;
                }
                let import_blocked = shadowed.get(&f.path).is_some_and(|v| v.contains(&i));
                let celery = || {
                    if f.language != "python" || r.reference_kind != "calls" || import_blocked {
                        return None;
                    }
                    let recv = r
                        .reference_name
                        .strip_suffix(".delay")
                        .or_else(|| r.reference_name.strip_suffix(".apply_async"))?;
                    if !recv.split('.').all(ident) {
                        return None;
                    }
                    let task = Reference {
                        reference_name: recv.to_string(),
                        ..r.clone()
                    };
                    let (id, _) = lookup.target(f, &task, &bs, pkgs, false, false, es, paths)?;
                    let n = lookup.nodes.get(id.as_str())?;
                    (n.kind == "function" && n.metadata["celeryTask"] == true)
                        .then_some((id, "celery-dispatch"))
                };
                let reexport = es.0.get(&f.path).and_then(|module| module.reexport_binding(r));
                // An export-from specifier is an explicit remote source occurrence,
                // not a use of the local value environment. Only this exact site
                // may bypass local-name/lexical import vetoes; a failed remote
                // lookup must never fall back to another origin.
                let target = if let Some(binding) = reexport {
                    binding.as_ref()
                        .filter(|_| r.scip_symbol.is_none() && r.candidates.is_empty()
                            && r.source_file_path.as_ref().is_none_or(|p| p == &f.path))
                        .and_then(|b| es.reexport_target(paths, &f.path, b, covered))
                        .filter(|(path, _)| path != &f.path)
                        .and_then(|(path, name)| unique(lookup.imported(&path, &name, r)
                            .iter().filter(|n| n.scip_symbol.is_none())
                            .map(|n| n.id.clone()).collect()))
                        .map(|id| (id, "esm-named-reexport"))
                } else if f.language == "liquid"
                    && f.path.ends_with(".json")
                    && r.reference_kind == "references"
                {
                    cg_extract::shopify_section_target(&f.path, &r.reference_name)
                        .filter(|path| !covered.contains(path.as_str()))
                        .and_then(|path| {
                            let name = path.rsplit('/').next()?;
                            let mut files = lookup.files.get(path.as_str())?.get(name)?.iter()
                                .filter(|n| n.kind == "file" && n.language == "liquid");
                            let candidate = files.next()?;
                            files.next().is_none().then(|| (candidate.id.clone(), "shopify-template-section"))
                        })
                } else if cfml::manages(f, r) {
                    cfml.target(f, r, covered)
                } else if r.reference_kind == "function_ref" {
                    callback.target(r, import_blocked)
                } else if is_module_site(r, &python_modules) {
                    lookup.python_import_file(f, &r.reference_name, covered)
                } else {
                    infrastructure
                        .target(f, r, iac_attrs, covered)
                        .map(|id| {
                            let basis = if f.language == "terraform" && r.reference_name.contains(":remote-output.") {
                                "terraform-remote-output-candidate"
                            } else { "infrastructure-scope" };
                            (id, basis)
                        })
                        .or_else(celery)
                        .or_else(|| {
                            factories
                                .target(f, r, covered)
                                .filter(|id| {
                                    lookup
                                        .nodes
                                        .get(id.as_str())
                                        .is_some_and(|n| !covered.contains(n.file_path.as_str()))
                                })
                                .map(|id| (id, "scoped-factory-result"))
                        })
                        .or_else(|| {
                            receiver_hints
                                .get(&f.path)
                                .and_then(|h| h.get(&i))
                                .and_then(|ty| lookup.typed_member(f, r, ty))
                                .map(|t| (t, "local-static-receiver"))
                        })
                        .or_else(|| {
                            lookup.target(
                                f,
                                r,
                                &bs,
                                pkgs,
                                import_blocked,
                                rust_managed.contains(f.path.as_str()),
                                es,
                                paths,
                            )
                        })
                };
                if let Some((target, basis)) = target {
                    if let Some(Some(expected)) = local_guard {
                        if *expected != target {
                            continue;
                        }
                    }
                    let kind = if basis == PYTHON_SCRIPT_MODULE_BASIS {
                        "possible_module_source_target"
                    } else if r.reference_kind == "function_ref" {
                        "references"
                    } else {
                        &r.reference_kind
                    };
                    let ref_key = (r.reference_kind == "function_ref").then(|| callbacks::key(r));
                    if !dedup.insert((
                        r.from_node_id.clone(),
                        target.clone(),
                        kind.to_string(),
                        ref_key.clone(),
                        r.line,
                        r.column,
                    )) {
                        continue;
                    }
                    out.push(Edge {
                        source: r.from_node_id.clone(),
                        target,
                        kind: kind.into(),
                        line: Some(r.line),
                        column: Some(r.column),
                        provenance: "heuristic".into(),
                        metadata: if r.reference_kind == "function_ref" {
                            json!({"basis":basis,"fnRef":true,"refKey":ref_key})
                        } else if basis == "terraform-remote-output-candidate" {
                            json!({"basis":basis,"stateVerified":false,"inputsEvaluated":false})
                        } else if basis == PYTHON_SCRIPT_MODULE_BASIS || basis == "esm-named-reexport" || basis.starts_with("cfml-") {
                            json!({"basis":basis,"runtimeVerified":false})
                        } else if basis == "celery-dispatch" {
                            json!({"basis":basis,"synthesizedBy":basis,"dispatchVerified":false})
                        } else {
                            json!({"basis":basis})
                        },
                    });
                }
            }
            out
        })
        .collect();
    (result, attempted)
}

#[cfg(test)]
mod bounds;
