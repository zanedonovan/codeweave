//! Declaration-level navigation, not a PHP autoloader or a runtime dispatch tracer.
mod syntax;
use super::*;
use std::path::Path;
type Refs = BTreeMap<String, Vec<Edge>>;
#[derive(Default)]
pub(super) struct Batch {
    types: BTreeMap<String, Decl>,
    calls: Vec<Call>,
    scopes: BTreeMap<String, String>,
    types_used: Vec<(String, String, Reference)>,
    files: BTreeMap<String, String>,
    includes: Vec<(String, String, Edge)>,
}
struct Decl {
    path: String,
    id: String,
    parent: Option<String>,
    methods: BTreeMap<String, Option<String>>,
    new_without_args: bool,
}
struct Call {
    path: String,
    owner: String,
    ty: String,
    member: String,
    site: Reference,
    basis: &'static str,
    requires_new: bool,
}
/// Classify a PHP import reference's spelling, not its resolved location.
/// Qualified namespace identifiers never qualify as filesystem evidence.
pub fn is_php_include_path_ref(lang: &str, kind: &str, name: &str) -> bool {
    lang == "php"
        && kind == "imports"
        && !name.is_empty()
        && name.len() <= 1024
        && !name.contains(['\\', '\0', ':'])
        && (name.contains('/') || Path::new(name).extension().is_some())
}

fn same_tree(a: &str, b: &str) -> bool {
    let dir = |s: &str| s.rfind('/').map_or(0, |i| i + 1);
    if a[..dir(a)] == b[..dir(b)] {
        return true;
    }
    let src = |s: &str| {
        s.match_indices("src/")
            .filter(|(i, _)| *i == 0 || s.as_bytes()[i - 1] == b'/')
            .last()
            .map(|(i, _)| i + 4)
    };
    matches!((src(a),src(b)),(Some(i),Some(j)) if a[..i]==b[..j])
}
impl Batch {
    pub(super) fn scopes(
        &mut self,
        root: &cap_std::fs::Dir,
    ) -> anyhow::Result<&BTreeMap<String, String>> {
        let mut markers = BTreeMap::new();
        for path in self.files.keys() {
            let parent = Path::new(path).parent().unwrap_or(Path::new(""));
            for dir in parent.ancestors() {
                let key = dir.join("composer.json");
                // Presence only, never inspect Composer configuration or execute an autoloader.
                if !markers.contains_key(&key) {
                    let m = match root.symlink_metadata(&key) {
                        Ok(m) => Some(m.is_file()),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                        Err(e) => return Err(e.into()),
                    };
                    markers.insert(key.clone(), m);
                }
                if let Some(regular) = markers[&key] {
                    if regular {
                        self.scopes
                            .insert(path.clone(), format!("composer:{}", dir.display()));
                    }
                    break;
                }
                if dir.as_os_str().is_empty() {
                    self.scopes.insert(path.clone(), "unconfigured".into());
                    break;
                }
            }
        }
        Ok(&self.scopes)
    }
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node) {
        if !f.diagnostics.is_empty() {
            return;
        }
        if let Some(n) = exact_one(
            f.nodes
                .iter()
                .filter(|n| n.kind == "file" && n.file_path == f.path),
        ) {
            self.files.insert(f.path.clone(), n.id.clone());
            syntax::anchored_includes(self, f, s, root, &n.id);
        }
        let Some(scope) = syntax::Names::of(root, s) else {
            return;
        };
        let sites = Sites::new(f, s);
        let mut owners = BTreeMap::new();
        for n in children(root)
            .filter(|n| matches!(n.kind(), "class_declaration" | "interface_declaration"))
        {
            let Some((fq, d, info)) = syntax::declaration(n, s, &scope, &sites, &f.path) else {
                continue;
            };
            self.types.insert(fq.clone(), d);
            owners.insert(n.id(), (fq, info));
        }
        sites.calls(f, s, root, "member_call_expression", false, |n, r| {
            let Some(call) = syntax::caller(n, r, s, &sites, &scope, &owners, &f.path) else {
                return;
            };
            self.calls.push(call);
        });
        let slots = crate::lexical::reference_positions(
            s,
            f.references
                .iter()
                .enumerate()
                .filter(|(_, r)| matches!(r.reference_kind.as_str(), "imports" | "references")),
        );
        for (idx, offset) in slots {
            let r = &f.references[idx];
            if let Some(ty) = syntax::type_at(root, offset, r, s, &scope) {
                self.types_used.push((f.path.clone(), ty, r.clone()));
            }
        }
    }
    pub(super) fn apply(
        self,
        covered: &BTreeSet<&str>,
        census: &BTreeMap<String, usize>,
        uncertain: &BTreeSet<String>,
    ) -> Refs {
        let clean = |q: &str| {
            census.get(q) == Some(&1) && !uncertain.contains(q.rsplit('\\').next().unwrap_or(q))
        };
        let target = |fq: &str, source: &str| {
            self.types.get(fq).filter(|d| {
                clean(fq)
                    && same_tree(source, &d.path)
                    && self
                        .scopes
                        .get(source)
                        .is_some_and(|g| self.scopes.get(&d.path) == Some(g))
                    && !covered.contains(d.path.as_str())
            })
        };
        let mut out = Refs::new();
        for (p, q, r) in self.types_used {
            if covered.contains(p.as_str()) {
                continue;
            }
            let Some(d) = target(&q, &p) else { continue };
            let mut e = edge(&r, &d.id, "php-declared-type-binding");
            e.kind = r.reference_kind.clone();
            out.entry(p).or_default().push(e);
        }
        for c in self.calls {
            if covered.contains(c.path.as_str()) || !clean(&c.owner) {
                continue;
            }
            let mut ty = c.ty.as_str();
            let mut seen = BTreeSet::new();
            // One declared class-parent chain, with unknown/invalid overrides barring fallback.
            for _ in 0..8 {
                if !seen.insert(ty) {
                    break;
                }
                let Some(d) = target(ty, &c.path) else { break };
                if ty == c.ty && c.requires_new && !d.new_without_args {
                    break;
                }
                if let Some(m) = d.methods.get(&c.member) {
                    if let Some(id) = m {
                        let mut e = edge(&c.site, id, c.basis);
                        e.metadata["dispatch"] = "possible-virtual".into();
                        out.entry(c.path).or_default().push(e);
                    }
                    break;
                }
                let Some(parent) = d.parent.as_deref() else {
                    break;
                };
                ty = parent;
            }
        }
        for (p, rel, mut e) in self.includes {
            if covered.contains(p.as_str()) || covered.contains(rel.as_str()) {
                continue;
            }
            if let Some(id) = self.files.get(&rel) {
                e.target = id.clone();
                out.entry(p).or_default().push(e)
            }
        }
        out
    }
}
