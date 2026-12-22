//! A parenthesized dereference may be a type conversion or a call through a
//! function pointer. Record only the declaration of a unique same-directory
//! package type; do not claim a type-correct conversion or a callable edge.
use super::*;

#[derive(Default)]
pub(super) struct Evidence {
    // All candidate package declarations participate, even in conditionally
    // built/SCIP-covered files. Only usable concrete type records have an ID.
    defs: BTreeMap<(String, String, String), Vec<Option<Target>>>,
    uses: Vec<(Site, String, String)>,
}
fn plain_file(f: &GraphFile, src: &str) -> bool {
    !file_name(&f.path).trim_end_matches(".go").contains('_')
        && !src.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with("//go:build") || l.starts_with("// +build")
        })
}
impl Evidence {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Node<'_>, src: &str) {
        let Some(pkg) = children(root)
            .find(|n| n.kind() == "package_clause")
            .and_then(|n| children(n).next())
            .map(|n| text(n, src))
        else {
            return;
        };
        if !ident(pkg) {
            return;
        }
        let declared = Declared::of(f, &["struct", "type_alias", "interface"]);
        let eligible = plain_file(f, src);
        for decl in children(root) {
            let mut add = |id: Node<'_>, ty: bool| {
                let name = text(id, src);
                let candidate = declared
                    .single(id.start_position().row, name)
                    .filter(|_| eligible && ty)
                    .map(|n| Target {
                        path: f.path.clone(),
                        id: n.id.clone(),
                    });
                self.defs
                    .entry((dir(&f.path).into(), pkg.into(), name.into()))
                    .or_default()
                    .push(candidate);
            };
            match decl.kind() {
                "function_declaration" => {
                    if let Some(id) = decl.child_by_field_name("name") {
                        add(id, false)
                    }
                }
                "type_declaration" | "const_declaration" | "var_declaration" => walk(decl, |n| {
                    if !matches!(
                        n.kind(),
                        "type_spec" | "type_alias" | "var_spec" | "const_spec"
                    ) {
                        return;
                    }
                    let mut c = n.walk();
                    for id in n.children_by_field_name("name", &mut c) {
                        add(id, matches!(n.kind(), "type_spec" | "type_alias"));
                    }
                }),
                _ => (),
            }
        }
        if !eligible
            || !src.contains("(*")
            || children(root).any(|n| n.kind() == "import_declaration")
        {
            return;
        }
        let refs = References::of(f, "calls", src);
        let mut counts = BTreeMap::<&str, usize>::new();
        let mut sites = Vec::new();
        walk(root, |n| {
            if matches!(
                n.kind(),
                "identifier" | "type_identifier" | "package_identifier"
            ) {
                *counts.entry(text(n, src)).or_default() += 1;
            }
            if n.kind() != "call_expression" {
                return;
            }
            let Some(recv) = n
                .child_by_field_name("function")
                .filter(|n| n.kind() == "parenthesized_expression")
            else {
                return;
            };
            let mut ch = children(recv);
            let (Some(unary), None) = (ch.next(), ch.next()) else {
                return;
            };
            if unary.kind() != "unary_expression"
                || !unary
                    .child_by_field_name("operator")
                    .is_some_and(|n| n.kind() == "*")
            {
                return;
            }
            let Some(id) = unary
                .child_by_field_name("operand")
                .filter(|n| n.kind() == "identifier")
            else {
                return;
            };
            let name = text(id, src);
            if !ident(name) {
                return;
            }
            if let Some(r) = refs.at(recv, name) {
                sites.push((Site::new(f, r), name));
            }
        });
        // A second use can be an import/local/parameter/type parameter shadow.
        // Leave richer scope resolution to the Go compiler/SCIP.
        for (site, name) in sites {
            if counts.get(name) == Some(&1) {
                self.uses.push((site, pkg.into(), name.into()));
            }
        }
    }
    pub(super) fn link(self, covered: &Covered<'_>, out: &mut Links) {
        for (site, pkg, name) in self.uses {
            let Some([Some(target)]) = self
                .defs
                .get(&(dir(&site.path).into(), pkg, name))
                .map(Vec::as_slice)
            else {
                continue;
            };
            site.emit(
                target,
                "references",
                "go-parenthesized-pointer-type",
                covered,
                out,
            );
        }
    }
}
