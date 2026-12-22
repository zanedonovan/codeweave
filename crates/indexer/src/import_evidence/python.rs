//! Python `from . import sibling`: only an explicit, unambiguous source
//! file in a package whose empty initializer cannot supply that attribute.
use super::*;

#[derive(Default)]
pub(super) struct Evidence {
    files: BTreeMap<String, Target>,
    inert: BTreeSet<String>,
    sites: Vec<(Site, String)>,
}
impl Evidence {
    pub(super) fn file(&mut self, f: &GraphFile) -> bool {
        if let Some(n) = f.nodes.iter().find(|n| n.kind == "file") {
            self.files.insert(
                f.path.clone(),
                Target {
                    path: f.path.clone(),
                    id: n.id.clone(),
                },
            );
        }
        file_name(&f.path) == "__init__.py"
            || f.nodes.iter().any(|n| n.kind == "import" && n.name == ".")
    }
    pub(super) fn scan(&mut self, f: &GraphFile, root: Node<'_>, s: &str) {
        if file_name(&f.path) == "__init__.py"
            && children(root).all(|n| n.kind() == "pass_statement")
        {
            self.inert.insert(f.path.clone());
        }
        let refs = References::of(f, "imports", s);
        // Top-level explicit imports only. No inference from installer paths,
        // __getattr__, star imports, or a call to an unindexed re-export.
        for stmt in children(root).filter(|n| n.kind() == "import_from_statement") {
            if !stmt
                .child_by_field_name("module_name")
                .is_some_and(|n| text(n, s) == ".")
            {
                continue;
            }
            let mut cursor = stmt.walk();
            for entry in stmt.children_by_field_name("name", &mut cursor) {
                let (Some(name), Some(local)) = (
                    if entry.kind() == "aliased_import" {
                        entry.child_by_field_name("name")
                    } else {
                        Some(entry)
                    },
                    if entry.kind() == "aliased_import" {
                        entry.child_by_field_name("alias")
                    } else {
                        Some(entry)
                    },
                ) else {
                    continue;
                };
                if !ident(text(name, s)) || !ident(text(local, s)) {
                    continue;
                }
                if let Some(r) = refs.at(local, text(local, s)) {
                    self.sites.push((Site::new(f, r), text(name, s).into()));
                }
            }
        }
    }
    pub(super) fn link(self, covered: &Covered<'_>, out: &mut Links) {
        for (site, member) in self.sites {
            let parent = dir(&site.path);
            if parent.is_empty() {
                continue;
            }
            let init = format!("{parent}/__init__.py");
            if !self.inert.contains(&init) || covered.contains(init.as_str()) {
                continue;
            }
            let prefix = format!("{parent}/{member}");
            let variants = [
                format!("{prefix}.py"),
                format!("{prefix}/__init__.py"),
                format!("{prefix}.pyi"),
                format!("{prefix}/__init__.pyi"),
            ];
            let mut found = variants.iter().filter_map(|p| self.files.get(p));
            let (Some(t), None) = (found.next(), found.next()) else {
                continue;
            };
            if t.path.ends_with(".py") {
                site.emit(t, "imports", "python-explicit-sibling-module", covered, out)
            }
        }
    }
}
