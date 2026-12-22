//! A Java annotation use is a dependency on its *annotation type*, not a
//! constructor invocation. Restrict to direct declarations in one package/dir.
use super::*;

#[derive(Default)]
pub(super) struct Evidence {
    defs: BTreeMap<(String, String), Vec<Option<Target>>>,
    uses: Vec<(Site, String, String)>,
}
fn kind(k: &str) -> bool {
    matches!(
        k,
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "annotation_type_declaration"
    )
}
impl Evidence {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Node<'_>, s: &str) {
        let Some(p) = children(root).find(|n| n.kind() == "package_declaration") else {
            return;
        };
        let Some(pkg) = children(p)
            .find(|n| matches!(n.kind(), "identifier" | "scoped_identifier"))
            .map(|n| text(n, s))
        else {
            return;
        };
        if !pkg.split('.').all(ident) {
            return;
        }
        let declared = Declared::of(f, &["interface"]);
        for decl in children(root).filter(|n| kind(n.kind())) {
            let Some(name) = decl.child_by_field_name("name").map(|n| text(n, s)) else {
                continue;
            };
            let target = declared
                .single(decl.start_position().row, name)
                .filter(|n| {
                    decl.kind() == "annotation_type_declaration"
                        && n.qualified_name == format!("{pkg}::{name}")
                })
                .map(|n| Target {
                    path: f.path.clone(),
                    id: n.id.clone(),
                });
            self.defs
                .entry((pkg.into(), name.into()))
                .or_default()
                .push(target);
        }
        if !f.references.iter().any(|r| r.reference_kind == "decorates")
            || children(root).any(|n| n.kind() == "import_declaration")
        {
            return;
        }
        let refs = References::of(f, "decorates", s);
        let mut blocked = BTreeSet::new();
        let mut inherited = false;
        let mut sites = Vec::new();
        walk(root, |n| {
            if matches!(
                n.kind(),
                "superclass" | "super_interfaces" | "extends_interfaces"
            ) {
                inherited = true
            }
            if kind(n.kind()) && n.parent() != Some(root) {
                if let Some(id) = n.child_by_field_name("name") {
                    blocked.insert(text(id, s));
                }
            }
            if n.kind() == "type_parameter" {
                if let Some(id) = children(n).next() {
                    blocked.insert(text(id, s));
                }
            }
            if !matches!(n.kind(), "annotation" | "marker_annotation") {
                return;
            }
            let Some(name) = n
                .child_by_field_name("name")
                .filter(|n| n.kind() == "identifier")
                .map(|n| text(n, s))
            else {
                return;
            };
            if let Some(r) = refs.at(n, name) {
                sites.push((Site::new(f, r), name));
            }
        });
        if !inherited {
            for (site, name) in sites {
                if !blocked.contains(name) {
                    self.uses.push((site, pkg.into(), name.into()));
                }
            }
        }
    }
    pub(super) fn link(self, covered: &Covered<'_>, out: &mut Links) {
        for (site, pkg, name) in self.uses {
            let Some([Some(t)]) = self.defs.get(&(pkg, name)).map(Vec::as_slice) else {
                continue;
            };
            if dir(&t.path) == dir(&site.path) {
                site.emit(t, "decorates", "java-same-package-annotation", covered, out)
            }
        }
    }
}
