//! A literal C-family quote include first consults the including file's
//! directory on conventional toolchains. We index this source relationship,
//! not the actual compiler invocation or its include path/header maps.
use super::*;
use crate::cpp_includes::{directive, Configuration, Include, Metadata};

#[derive(Default)]
pub(super) struct Evidence {
    headers: BTreeMap<String, Option<Target>>,
    includes: Vec<(Include, Site)>,
    selected: Vec<Option<String>>,
    pub(super) default_scope: BTreeSet<(String, String)>,
}
impl Evidence {
    pub fn file(&mut self, f: &GraphFile, src: &str) -> bool {
        if f.diagnostics.is_empty()
            && matches!(
                Path::new(&f.path).extension().and_then(|x| x.to_str()),
                Some("h" | "hh" | "hpp" | "hxx")
            )
        {
            let mut rows = f
                .nodes
                .iter()
                .filter(|n| n.kind == "file" && n.file_path == f.path);
            if let Some(n) = rows.next().filter(|_| rows.next().is_none()) {
                self.headers
                    .entry(f.path.clone())
                    .and_modify(|v| *v = None)
                    .or_insert(Some(Target {
                        path: f.path.clone(),
                        id: n.id.clone(),
                    }));
            }
        }
        src.contains("include")
    }
    pub fn scan(&mut self, f: &GraphFile, root: Node<'_>, src: &str) {
        let refs = References::of(f, "imports", src);
        for n in children(root).filter(|n| n.kind() == "preproc_include") {
            let Some(inc) = directive(n, src) else {
                continue;
            };
            let Some(r) = refs.at(n, &inc.spelling) else {
                continue;
            };
            self.includes.push((inc, Site::new(f, r)));
        }
    }
    pub fn prepare(&mut self, root: &cap_std::fs::Dir, abs: &Path) -> Vec<Option<String>> {
        if self.includes.is_empty() {
            return vec![];
        }
        let cfg = Configuration::load(root, abs);
        let mut meta = Metadata::default();
        let indexed = self.headers.keys().map(String::as_str).collect();
        self.selected = self
            .includes
            .iter()
            .map(|(i, site)| cfg.resolve(&site.path, i, &indexed, root, &mut meta))
            .collect();
        self.default_scope = self
            .includes
            .iter()
            .zip(&self.selected)
            .filter(|((_, site), _)| !cfg.has_explicit_tu(&site.path))
            .filter_map(|((_, site), target)| Some((site.path.clone(), target.clone()?)))
            .collect();
        self.selected.clone()
    }
    pub fn link(self, covered: &Covered<'_>, out: &mut Links) {
        for ((inc, site), selected) in self.includes.into_iter().zip(self.selected) {
            let Some(path) = selected else { continue };
            if let Some(Some(target)) = self.headers.get(&path) {
                site.emit(
                    target,
                    "imports",
                    if inc.quoted
                        && !inc.spelling.contains('/')
                        && Path::new(&site.path).with_file_name(&inc.spelling) == Path::new(&path)
                    {
                        "c-family-literal-sibling-header"
                    } else {
                        "c-family-tu-header"
                    },
                    covered,
                    out,
                );
            }
        }
    }
}
