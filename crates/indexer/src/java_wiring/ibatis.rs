//! iBATIS2 fragment registration is not MyBatis3 mapper binding. With no
//! deployment namespace-mode configuration assume neither setting: require
//! both modes to identify the same earlier local source fragment.
use super::edge;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Catalog {
    entries: Vec<Entry>,
    opaque: bool,
}
struct Entry {
    path: String,
    namespace: String,
    id: String,
    fragment: bool,
    at: usize,
    node: Option<String>,
    includes: Vec<Include>,
}
struct Include {
    name: String,
    line: u32,
    column: u32,
}

fn literal(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 512
        && s.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
}
fn qualified(namespace: &str, id: &str) -> String {
    if namespace.is_empty() || id.contains('.') {
        id.to_owned()
    } else {
        format!("{namespace}.{id}")
    }
}
fn raw_name(namespace: &str, id: &str) -> (String, String) {
    if !namespace.is_empty() {
        (id.to_owned(), format!("{namespace}::{id}"))
    } else if let Some((prefix, name)) = id.rsplit_once('.') {
        (name.to_owned(), format!("{prefix}::{name}"))
    } else {
        (id.to_owned(), id.to_owned())
    }
}
fn raw_reference(namespace: &str, id: &str) -> String {
    if id.contains('.') {
        id.replace('.', "::")
    } else if namespace.is_empty() {
        id.to_owned()
    } else {
        format!("{namespace}::{id}")
    }
}

struct Anchors<'a> {
    nodes: BTreeMap<usize, Vec<(&'a Node, usize)>>,
    ids: BTreeMap<&'a str, usize>,
    contained: BTreeMap<&'a str, usize>,
    references: BTreeMap<usize, Vec<&'a cg_core::Reference>>,
}

impl<'a> Anchors<'a> {
    fn new(f: &'a GraphFile, source: &str) -> Self {
        let mut ids = BTreeMap::<&str, usize>::new();
        for n in &f.nodes {
            *ids.entry(&n.id).or_default() += 1;
        }
        let roots: Vec<_> = f
            .nodes
            .iter()
            .filter(|n| n.kind == "file" && n.file_path == f.path && n.language == "xml")
            .collect();
        let mut contained = BTreeMap::new();
        if let [root] = roots.as_slice() {
            if ids.get(root.id.as_str()) == Some(&1) {
                for e in f
                    .edges
                    .iter()
                    .filter(|e| e.kind == "contains" && e.source == root.id)
                {
                    *contained.entry(e.target.as_str()).or_default() += 1;
                }
            }
        }
        let offsets: BTreeMap<_, _> = crate::lexical::positioned_offsets(
            source,
            f.nodes.iter().enumerate().flat_map(|(i, n)| {
                [
                    (2 * i, n.start_line, n.start_column),
                    (2 * i + 1, n.end_line, n.end_column),
                ]
            }),
        )
        .into_iter()
        .collect();
        let mut nodes = BTreeMap::<usize, Vec<(&Node, usize)>>::new();
        for (i, n) in f.nodes.iter().enumerate() {
            if let (Some(&start), Some(&end)) = (offsets.get(&(2 * i)), offsets.get(&(2 * i + 1))) {
                nodes.entry(start).or_default().push((n, end));
            }
        }
        let mut references = BTreeMap::<usize, Vec<&cg_core::Reference>>::new();
        for (i, at) in crate::lexical::reference_positions(source, f.references.iter().enumerate())
        {
            references.entry(at).or_default().push(&f.references[i]);
        }
        Self {
            nodes,
            ids,
            contained,
            references,
        }
    }
    fn node(
        &self,
        f: &GraphFile,
        decl: &cg_extract::LegacyDeclaration<'_>,
        ns: &str,
        id: &str,
    ) -> Option<&'a Node> {
        let (name, qualified_name) = raw_name(ns, id);
        let mut candidates = self.nodes.get(&decl.span.start)?.iter().filter(|(n, end)| {
            n.kind == "method"
                && n.language == "xml"
                && n.file_path == f.path
                && n.name == name
                && n.qualified_name == qualified_name
                && *end == decl.span.end
                && n.scip_symbol.is_none()
                && n.signature
                    .as_deref()
                    .is_some_and(|sig| (sig == "<sql>") == decl.fragment)
        });
        let (node, _) = candidates.next()?;
        if candidates.next().is_some()
            || self.ids.get(node.id.as_str()) != Some(&1)
            || self.contained.get(node.id.as_str()) != Some(&1)
        {
            return None;
        }
        Some(*node)
    }
    fn include(
        &self,
        f: &GraphFile,
        owner: &Node,
        ns: &str,
        site: &cg_extract::LegacyInclude<'_>,
    ) -> Option<Include> {
        if !literal(site.refid) {
            return None;
        }
        let expected = raw_reference(ns, site.refid);
        let mut candidates = self.references.get(&site.at)?.iter().filter(|r| {
            r.reference_kind == "references"
                && r.from_node_id == owner.id
                && r.reference_name == expected
                && r.scip_symbol.is_none()
                && r.source_file_path.as_ref().is_none_or(|p| p == &f.path)
        });
        let r = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        Some(Include {
            name: site.refid.to_owned(),
            line: r.line,
            column: r.column,
        })
    }
}

/// Separate statement and fragment registration keys. None means a contested
/// key, not an absent key to which namespace fallback can safely apply.
#[derive(Default)]
struct Keys(BTreeMap<(bool, String), Option<usize>>);
impl Keys {
    fn register(&mut self, e: &Entry, i: usize, namespaced: bool) {
        let key = if namespaced {
            qualified(&e.namespace, &e.id)
        } else {
            e.id.clone()
        };
        self.0
            .entry((e.fragment, key))
            .and_modify(|v| *v = None)
            .or_insert(Some(i));
    }
    fn owned(&self, e: &Entry, i: usize, namespaced: bool) -> bool {
        let key = if namespaced {
            qualified(&e.namespace, &e.id)
        } else {
            e.id.clone()
        };
        self.0.get(&(e.fragment, key)) == Some(&Some(i))
    }
    fn lookup(&self, namespace: &str, id: &str) -> Option<usize> {
        // iBATIS2 XMLSqlSource performs raw refid lookup first, then
        // applyNamespace(refid), including when statement namespaces are off.
        match self.0.get(&(true, id.to_owned())) {
            Some(target) => *target,
            None => self
                .0
                .get(&(true, qualified(namespace, id)))
                .copied()
                .flatten(),
        }
    }
}
impl Catalog {
    pub fn scan(&mut self, f: &GraphFile, source: &str) {
        let map = match cg_extract::legacy_sql_map(source) {
            Ok(Some(map)) => map,
            Ok(None) => return,
            Err(_) => {
                self.opaque = true;
                return;
            }
        };
        let namespace = map.namespace.unwrap_or("");
        if !namespace.is_empty() && !literal(namespace) {
            self.opaque = true;
            return;
        }
        let anchors = Anchors::new(f, source);
        for decl in map.declarations {
            let Some(id) = decl.id.filter(|s| literal(s)) else {
                // Dynamic or unknown registrations could occupy a literal key.
                self.opaque = true;
                continue;
            };
            let node = anchors.node(f, &decl, namespace, id);
            self.entries.push(Entry {
                path: f.path.clone(),
                namespace: namespace.to_owned(),
                id: id.to_owned(),
                fragment: decl.fragment,
                at: decl.span.start,
                node: node.map(|n| n.id.clone()),
                includes: node.map_or_else(Vec::new, |n| {
                    decl.includes
                        .iter()
                        .filter_map(|site| anchors.include(f, n, namespace, site))
                        .collect()
                }),
            });
        }
    }
    pub fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        if self.opaque {
            return out;
        }
        // Scope conservatively to the entire admitted checkout (also for maps
        // without build markers). A second map cannot be ruled out based on
        // directory layout or a guessed deployment/loading order.
        let mut plain = Keys::default();
        let mut namespaced = Keys::default();
        for (i, e) in self.entries.iter().enumerate() {
            plain.register(e, i, false);
            namespaced.register(e, i, true);
        }
        for (i, owner) in self.entries.iter().enumerate() {
            let Some(source) = owner.node.as_deref() else {
                continue;
            };
            if owner.fragment
                || covered.contains(owner.path.as_str())
                || !plain.owned(owner, i, false)
                || !namespaced.owned(owner, i, true)
            {
                continue;
            }
            for inc in &owner.includes {
                let Some(index) = plain.lookup(&owner.namespace, &inc.name) else {
                    continue;
                };
                if namespaced.lookup(&owner.namespace, &inc.name) != Some(index) {
                    continue;
                }
                let candidate = &self.entries[index];
                let Some(target) = candidate.node.as_deref() else {
                    continue;
                };
                if candidate.path != owner.path
                    || candidate.at >= owner.at
                    || !candidate.fragment
                    || target == source
                {
                    continue;
                }
                out.entry(owner.path.clone()).or_default().push(edge(
                    source,
                    target,
                    "references",
                    inc.line,
                    inc.column,
                    "ibatis2:include",
                ));
            }
        }
        out
    }
}
