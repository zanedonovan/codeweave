//! Exact source navigation within the admitted checkout. No ColdFusion mapping,
//! runtime class loader, DI registry, last-component matching or method-name join.
mod spelling;
use super::{norm, Edge, GraphFile, Node, Reference};
use spelling::{file_key, ident};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn manages(f: &GraphFile, r: &Reference) -> bool {
    f.language == "cfml"
        && (matches!(r.reference_kind.as_str(), "extends" | "implements")
            || (r.reference_kind == "calls"
                && (r.reference_name.contains('.')
                    || r.candidates.iter().any(|c| c == "cfml-unbound-member"))))
}
pub(super) struct Files<'a> {
    entries: BTreeMap<String, Option<Component<'a>>>,
}
struct Component<'a> {
    path: &'a str,
    class: &'a Node,
    members: BTreeMap<String, Option<&'a Node>>,
}
impl<'a> Component<'a> {
    fn parse(f: &'a GraphFile) -> Option<Self> {
        let mut files = f.nodes.iter().filter(|n| n.kind == "file");
        let file = files.next()?;
        if files.next().is_some() || file.metadata["cfIncomplete"] == true {
            return None;
        }
        let mut decl = f
            .nodes
            .iter()
            .filter(|n| matches!(n.kind.as_str(), "class" | "interface"));
        let class = decl.next()?;
        if decl.next().is_some() || !contains(&f.edges, &file.id, &class.id) {
            return None;
        }
        let direct: BTreeSet<_> = f
            .edges
            .iter()
            .filter(|e| e.kind == "contains" && e.source == class.id)
            .map(|e| e.target.as_str())
            .collect();
        let mut members = BTreeMap::new();
        for n in f
            .nodes
            .iter()
            .filter(|n| n.kind == "method" && direct.contains(n.id.as_str()))
        {
            members
                .entry(n.name.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(n));
        }
        Some(Self {
            path: &f.path,
            class,
            members,
        })
    }
}
fn contains(es: &[Edge], source: &str, target: &str) -> bool {
    es.iter()
        .any(|e| e.kind == "contains" && e.source == source && e.target == target)
}
impl<'a> Files<'a> {
    pub fn new(fs: &'a [GraphFile]) -> Self {
        let mut entries = BTreeMap::new();
        for f in fs.iter().filter(|f| {
            f.path
                .rsplit_once('.')
                .is_some_and(|(_, x)| x.eq_ignore_ascii_case("cfc"))
        }) {
            entries
                .entry(f.path.to_ascii_lowercase())
                .and_modify(|entry| *entry = None)
                .or_insert_with(|| {
                    (f.language == "cfml")
                        .then(|| Component::parse(f))
                        .flatten()
                });
        }
        Self { entries }
    }
    pub fn target(
        &self,
        f: &GraphFile,
        r: &Reference,
        covered: &BTreeSet<&str>,
    ) -> Option<(String, &'static str)> {
        let src = self.entries.get(&f.path.to_ascii_lowercase())?.as_ref()?;
        let (ty, member) = match r.reference_kind.as_str() {
            "extends" | "implements" if r.from_node_id == src.class.id => {
                (r.reference_name.as_str(), None)
            }
            "calls" => {
                let [hint] = r.candidates.as_slice() else {
                    return None;
                };
                let (_, m) = r.reference_name.split_once('.')?;
                if !ident(m) {
                    return None;
                }
                (hint.strip_prefix("cfml-component:")?, Some(m))
            }
            _ => return None,
        };
        let key = file_key(&f.path, ty)?;
        if ty.contains('.') && !ty.contains('/') {
            let neighbor = Path::new(&f.path).parent()?.join(&key);
            let near = norm(&neighbor)?.to_ascii_lowercase();
            // The input alone does not choose webroot vs caller-relative lookup.
            if near != key && self.entries.contains_key(&near) {
                return None;
            }
        }
        let dst = self.entries.get(&key)?.as_ref()?;
        if covered.contains(dst.path) {
            return None;
        }
        if let Some(m) = member {
            let target = dst.members.get(&m.to_ascii_lowercase())?.as_ref()?;
            if target.metadata["cfAccessUnproven"] == true {
                return None;
            }
            if target.metadata["visibility"] == "private" && src.path != dst.path {
                return None;
            }
            if target.metadata["visibility"] == "package"
                && Path::new(src.path).parent() != Path::new(dst.path).parent()
            {
                return None;
            }
            Some((target.id.clone(), "cfml-declared-receiver"))
        } else {
            if src.path == dst.path {
                return None;
            }
            let want = if r.reference_kind == "implements" || src.class.kind == "interface" {
                "interface"
            } else {
                "class"
            };
            (dst.class.kind == want).then(|| (dst.class.id.clone(), "cfml-component-path"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_coverage_and_access_boundaries() {
        let src = cg_extract::extract(
            "caller.cfc",
            "component { function go(required svc.One one) { return one.ping(); } }",
            "cfml",
        )
        .unwrap();
        let receiver = src
            .references
            .iter()
            .find(|r| r.reference_name == "one.ping")
            .unwrap();
        let dst = |access: &str| {
            cg_extract::extract("svc/One.cfc",&format!("<cfcomponent><cffunction name='ping' {access}><cfreturn 1></cffunction></cfcomponent>"),"cfml").unwrap()
        };
        for (access, expected) in [
            ("", true),
            ("access='public'", true),
            ("access='private'", false),
            ("access='package'", false),
            ("access='#scope#'", false),
            ("access='public' access='private'", false),
        ] {
            let fs = [src.clone(), dst(access)];
            let index = Files::new(&fs);
            assert_eq!(
                index.target(&src, receiver, &BTreeSet::new()).is_some(),
                expected,
                "{access}"
            );
            assert!(index
                .target(&src, receiver, &BTreeSet::from(["svc/One.cfc"]))
                .is_none());
        }
    }
}
