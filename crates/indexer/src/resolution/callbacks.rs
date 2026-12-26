//! Resolve values, never calls. Each positive has a lexical owner or an
//! admitted import. Even a repository-unique spelling is not an import.
use super::{ident, unique, Binding, Lookup};
use crate::{es_modules::Modules, project_paths::Paths};
use cg_core::{Edge, GraphFile, Node, Reference};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn values_enabled() -> bool {
    std::env::var_os("CODEWEAVE_VALUE_REFS")
        .or_else(|| std::env::var_os("SPANNERCG_VALUE_REFS"))
        .as_deref()
        != Some(std::ffi::OsStr::new("0"))
}
pub(crate) fn key(r: &Reference) -> String {
    // All identity fields, including the candidate set, without copying the
    // raw candidate text or an arbitrary value into the derived edge.
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(r).expect("reference serializes"))
    )
}
pub(crate) fn drain(f: &mut GraphFile, edges: &[Edge]) {
    let keys: BTreeSet<_> = edges
        .iter()
        .filter(|e| e.kind == "references" && e.metadata["fnRef"] == true)
        .filter_map(|e| e.metadata["refKey"].as_str())
        .collect();
    if !keys.is_empty() {
        f.references
            .retain(|r| r.reference_kind != "function_ref" || !keys.contains(key(r).as_str()));
    }
}
/// Scope the JVM name census to a single source directory and declared package.
/// We do not infer module ownership across checkout roots by a global suffix.
#[derive(Default)]
pub(super) struct Scope<'a> {
    files: BTreeMap<&'a str, &'a GraphFile>,
    jvm: BTreeMap<(&'a str, &'a str, &'a str, &'a str), Vec<&'a Node>>,
}
fn class(n: &Node) -> bool {
    matches!(n.kind.as_str(), "class" | "struct" | "interface" | "object")
}
fn namespace(f: &GraphFile) -> Option<&str> {
    let mut ns = f
        .nodes
        .iter()
        .filter(|n| n.kind == "namespace" && n.name == n.qualified_name);
    let first = ns.next().map(|n| n.name.as_str()).unwrap_or("");
    ns.next().is_none().then_some(first)
}
impl<'a> Scope<'a> {
    pub(super) fn new(files: &'a [GraphFile]) -> Self {
        let mut s = Self::default();
        for f in files {
            s.files.insert(&f.path, f);
            if matches!(f.language.as_str(), "kotlin" | "java") {
                if let Some(pkg) = namespace(f) {
                    for n in f.nodes.iter().filter(|n| class(n)) {
                        if (pkg.is_empty() && n.qualified_name == n.name)
                            || n.qualified_name == format!("{pkg}::{}", n.name)
                        {
                            s.jvm
                                .entry((&f.language, super::parent(&f.path), pkg, &n.name))
                                .or_default()
                                .push(n);
                        }
                    }
                }
            }
        }
        s
    }
}
pub(super) struct Site<'a, 'b> {
    pub(super) lookup: &'b Lookup<'a>,
    pub(super) scope: &'b Scope<'a>,
    pub(super) f: &'a GraphFile,
    pub(super) bs: &'b [Binding],
    pub(super) pkgs: &'b BTreeMap<String, String>,
    pub(super) es: &'b Modules,
    pub(super) paths: &'b Paths,
    pub(super) covered: &'b BTreeSet<&'b str>,
}
impl<'a> Site<'a, '_> {
    fn owner(&self, from: &str) -> Option<&'a Node> {
        let mut at = *self.lookup.nodes.get(from)?;
        for _ in 0..96 {
            if class(at) {
                return Some(at);
            }
            at = *self
                .lookup
                .nodes
                .get(self.lookup.parents.get(at.id.as_str())?)?;
        }
        None
    }
    fn type_named(&self, f: &GraphFile, r: &Reference, name: &str) -> Option<&'a Node> {
        if !ident(name) {
            return None;
        }
        // A Java/Kotlin duplicate FQN is ambiguous even if one of the declarations
        // is in this file. Don't route around conflicting simple-name imports.
        if matches!(f.language.as_str(), "java" | "kotlin") {
            let pkg = namespace(f)?;
            let wanted = if pkg.is_empty() {
                name.into()
            } else {
                format!("{pkg}.{name}")
            };
            if f.nodes.iter().filter(|n| n.kind == "import").any(|n| {
                let p = n
                    .signature
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .trim_start_matches("import ")
                    .trim_end_matches(';');
                p.ends_with(".*") || (p.rsplit('.').next() == Some(name) && p != wanted)
            }) {
                return None;
            }
            let [owner] = self
                .scope
                .jvm
                .get(&(f.language.as_str(), super::parent(&f.path), pkg, name))?
                .as_slice()
            else {
                return None;
            };
            return Some(owner);
        }
        let q = Reference {
            reference_kind: "instantiates".into(),
            reference_name: name.into(),
            ..r.clone()
        };
        let (id, _) = self
            .lookup
            .target(f, &q, self.bs, self.pkgs, false, false, self.es, self.paths)?;
        self.lookup
            .nodes
            .get(id.as_str())
            .copied()
            .filter(|n| class(n))
    }
    fn members(&self, ty: &Node, name: &str) -> Vec<&'a Node> {
        self.lookup
            .files
            .get(ty.file_path.as_str())
            .and_then(|ns| ns.get(name))
            .into_iter()
            .flatten()
            .copied()
            .filter(|n| {
                n.kind == "method"
                    && !n.is_ts_interface_signature()
                    && self.lookup.parents.get(n.id.as_str()) == Some(&ty.id.as_str())
            })
            .collect()
    }
    fn member(&self, ty: &Node, name: &str, inherit: bool) -> Option<String> {
        if self.covered.contains(ty.file_path.as_str()) {
            return None;
        }
        let mut hits = self.members(ty, name);
        if inherit {
            let f = *self.scope.files.get(ty.file_path.as_str())?;
            let parents: Vec<_> = f
                .references
                .iter()
                .filter(|r| r.from_node_id == ty.id && r.reference_kind == "extends")
                .collect();
            // The raw grammar can normalize super:: and this:: alike. If both
            // parent and child implement the name, don't pick the wrong body.
            match parents.as_slice() {
                [] => (),
                [r] => {
                    let base = self.type_named(f, r, &r.reference_name)?;
                    if base.id == ty.id || self.covered.contains(base.file_path.as_str()) {
                        return None;
                    }
                    hits.extend(self.members(base, name));
                }
                _ => return None,
            }
        }
        let [n] = hits.as_slice() else { return None };
        Some(n.id.clone())
    }
    pub(super) fn target(&self, r: &Reference, blocked: bool) -> Option<(String, &'static str)> {
        if blocked || r.scip_symbol.is_some() {
            return None;
        }
        let f = self.f;
        let word = r.reference_name.as_str();
        let (id, basis) = if let Some(member) = word.strip_prefix("this.").filter(|s| ident(s)) {
            (
                self.member(self.owner(&r.from_node_id)?, member, true)?,
                "enclosing-callback-member",
            )
        } else if let Some((ty, name)) = word.split_once("::").filter(|(t, n)| ident(t) && ident(n))
        {
            (
                self.member(self.type_named(f, r, ty)?, name, false)?,
                "qualified-callback-member",
            )
        } else if ident(word) {
            let mut ids = Vec::new();
            if let Some((id, _)) = self
                .lookup
                .target(f, r, self.bs, self.pkgs, false, false, self.es, self.paths)
            {
                let n = *self.lookup.nodes.get(id.as_str())?;
                if n.kind == "function"
                    || (f.language == "swift"
                        && n.kind == "method"
                        && self
                            .owner(&r.from_node_id)
                            .is_some_and(|ty| self.members(ty, word).as_slice() == [n]))
                {
                    ids.push(id)
                }
            }
            if f.language == "python" {
                let q = Reference {
                    reference_kind: "instantiates".into(),
                    ..r.clone()
                };
                if let Some((id, _)) = self
                    .lookup
                    .target(f, &q, self.bs, self.pkgs, false, false, self.es, self.paths)
                {
                    if self
                        .lookup
                        .nodes
                        .get(id.as_str())
                        .is_some_and(|n| n.kind == "class")
                    {
                        ids.push(id)
                    }
                }
            }
            (unique(ids)?, "lexical-callback-value")
        } else {
            return None;
        };
        let n = *self.lookup.nodes.get(id.as_str())?;
        (id != r.from_node_id && !self.covered.contains(n.file_path.as_str()))
            .then_some((id, basis))
    }
}
