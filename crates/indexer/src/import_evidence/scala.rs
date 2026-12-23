//! An explicit generic type head in a single-package source unit. No inferred
//! runtime selection, implicit search or import expansion.
use super::*;
type Key = (String, String, String); // physical directory, declared package, type name
#[derive(Default)]
pub(super) struct Evidence {
    fqn_counts: BTreeMap<(String, String), usize>,
    opaque_names: BTreeSet<String>,
    targets: BTreeMap<Key, Vec<Option<(usize, Target)>>>,
    sites: Vec<(Key, usize, &'static str, Site)>,
}
impl Evidence {
    pub fn opaque(&mut self, f: &GraphFile) {
        self.opaque_names.extend(
            f.nodes
                .iter()
                .filter(|n| matches!(n.kind.as_str(), "trait" | "class" | "enum" | "type_alias"))
                .map(|n| n.name.clone()),
        );
    }
    pub fn scan(&mut self, f: &GraphFile, root: Node, s: &str) {
        let Some(p) = children(root)
            .next()
            .filter(|n| n.kind() == "package_clause")
        else {
            self.opaque(f);
            return;
        };
        let Some(pkg) = p
            .child_by_field_name("name")
            .filter(|n| n.kind() == "package_identifier")
            .map(|n| text(n, s))
        else {
            self.opaque(f);
            return;
        };
        if !pkg.split('.').all(ident)
            || children(p).count() != 1
            || children(root).skip(1).any(|n| n.kind() == "package_clause")
        {
            self.opaque(f);
            return;
        }
        let key = |name: &str| (dir(&f.path).to_owned(), pkg.to_owned(), name.to_owned());
        let declared = Declared::of(f, &["trait"]);
        let mut transparent = true;
        let mut shadows = BTreeSet::new();
        let mut type_uses = vec![];
        for top in children(root).skip(1) {
            if !matches!(
                top.kind(),
                "trait_definition"
                    | "object_definition"
                    | "class_definition"
                    | "type_definition"
                    | "enum_definition"
            ) {
                transparent = false;
                continue;
            }
            if let Some(name) = top.child_by_field_name("name").map(|n| text(n, s)) {
                *self
                    .fqn_counts
                    .entry((pkg.to_owned(), name.to_owned()))
                    .or_default() += 1;
                let target = (top.kind() == "trait_definition")
                    .then(|| declared.single(top.start_position().row, name))
                    .flatten()
                    .and_then(|n| {
                        let params = top.child_by_field_name("type_parameters")?;
                        let xs = children(params).collect::<Vec<_>>();
                        (!xs.is_empty() && xs.iter().all(|v| v.kind() == "identifier")).then(|| {
                            (
                                xs.len(),
                                Target {
                                    path: f.path.clone(),
                                    id: n.id.clone(),
                                },
                            )
                        })
                    });
                self.targets.entry(key(name)).or_default().push(target);
            }
            walk(top, |n| match n.kind() {
                "import_declaration" | "export_declaration" | "package_clause" => {
                    transparent = false
                }
                "type_parameters" => {
                    for c in children(n) {
                        if c.kind() == "identifier" {
                            shadows.insert(text(c, s));
                        } else {
                            transparent = false;
                        }
                    }
                }
                "class_definition" | "trait_definition" | "object_definition"
                | "type_definition" | "enum_definition"
                    if n != top =>
                {
                    if let Some(id) = n.child_by_field_name("name") {
                        shadows.insert(text(id, s));
                    } else {
                        transparent = false
                    }
                }
                "generic_type" => {
                    let Some(id) = n
                        .child_by_field_name("type")
                        .filter(|v| v.kind() == "type_identifier")
                    else {
                        return;
                    };
                    let Some(parent) = n
                        .parent()
                        .filter(|v| v.child_by_field_name("type") == Some(n))
                    else {
                        return;
                    };
                    let relation = match parent.kind() {
                        "extends_clause"
                            if top.kind() == "trait_definition" && parent.parent() == Some(top) =>
                        {
                            "extends"
                        }
                        "parameter" | "val_definition"
                            if top.kind() == "object_definition"
                                && top.child_by_field_name("extend").is_none() =>
                        {
                            let mut owner = parent;
                            while !matches!(owner.kind(), "function_definition" | "val_definition")
                            {
                                let Some(next) = owner.parent() else { return };
                                if next == top {
                                    return;
                                }
                                owner = next;
                            }
                            if owner.parent().and_then(|b| b.parent()) != Some(top) {
                                return;
                            }
                            "references"
                        }
                        _ => return,
                    };
                    if let Some(args) = n.child_by_field_name("type_arguments") {
                        type_uses.push((id, children(args).count(), relation));
                    }
                }
                _ => {}
            });
        }
        if !transparent {
            return;
        }
        let refs = References::of(f, "references", s);
        let ext = References::of(f, "extends", s);
        for (id, arity, kind) in type_uses {
            let name = text(id, s);
            let lookup = if kind == "extends" { &ext } else { &refs };
            if !shadows.contains(name) {
                if let Some(r) = lookup.at(id, name) {
                    self.sites.push((key(name), arity, kind, Site::new(f, r)));
                }
            }
        }
    }
    pub fn link(self, covered: &Covered, out: &mut Links) {
        for (key, arity, kind, site) in self.sites {
            if self.opaque_names.contains(&key.2)
                || self.fqn_counts.get(&(key.1.clone(), key.2.clone())) != Some(&1)
            {
                continue;
            }
            if let Some([Some((target_arity, target))]) = self.targets.get(&key).map(Vec::as_slice)
            {
                if *target_arity != arity {
                    continue;
                }
                site.emit(
                    target,
                    kind,
                    "scala-same-package-generic-trait",
                    covered,
                    out,
                );
            }
        }
    }
}
