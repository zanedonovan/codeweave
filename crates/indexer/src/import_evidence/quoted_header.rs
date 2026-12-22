//! A literal C-family quote include first consults the including file's
//! directory on conventional toolchains. We index this source relationship,
//! not the actual compiler invocation or its include path/header maps.
use super::*;

#[derive(Default)]
pub(super) struct Evidence {
    headers: BTreeMap<String, Option<Target>>,
    includes: Vec<(String, Site)>,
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
        src.contains("include") && src.contains('"')
    }
    pub fn scan(&mut self, f: &GraphFile, root: Node<'_>, src: &str) {
        let refs = References::of(f, "imports", src);
        for n in children(root).filter(|n| n.kind() == "preproc_include") {
            let Some(path) = n
                .child_by_field_name("path")
                .filter(|p| p.kind() == "string_literal")
            else {
                continue;
            };
            let Some(name) = text(path, src)
                .strip_prefix('"')
                .and_then(|x| x.strip_suffix('"'))
            else {
                continue;
            };
            if name.is_empty()
                || name.starts_with('.')
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
            {
                continue;
            }
            let Some(r) = refs.at(n, name) else { continue };
            let sibling = Path::new(&f.path).with_file_name(name);
            if let Some(s) = sibling.to_str() {
                self.includes.push((s.to_owned(), Site::new(f, r)));
            }
        }
    }
    pub fn link(self, covered: &Covered<'_>, out: &mut Links) {
        for (path, site) in self.includes {
            if let Some(Some(target)) = self.headers.get(&path) {
                site.emit(
                    target,
                    "imports",
                    "c-family-literal-sibling-header",
                    covered,
                    out,
                );
            }
        }
    }
}
