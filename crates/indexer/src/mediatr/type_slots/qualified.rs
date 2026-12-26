//! Strict source-only explicit nominal type slots. A qualified spelling is not
//! a global name until the admitted scope rules out a nearer namespace/type.
use super::{f, kids, prefix, t, Node, N};
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};

const MAX_FILE_FACTS: usize = 4096;
const MAX_SCOPE_FACTS: usize = 32768;
const MAX_SCOPE_FILES: usize = 1024;
const MAX_ACTIVE_SCOPES: usize = 64;
const MAX_ADMITTED: usize = 8192;
const MAX_ALL_FACTS: usize = 65536;

fn word(s: &str) -> bool {
    let mut chars = s.bytes();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn dotted(n: N<'_>, s: &str) -> Option<String> {
    let mut at = n;
    let mut parts = Vec::new();
    while at.kind() == "qualified_name" {
        if parts.len() >= 16 {
            return None;
        }
        let name = f(at, "name")?;
        if name.kind() != "identifier" || !word(t(name, s)) {
            return None;
        }
        parts.push(t(name, s));
        at = f(at, "qualifier")?;
    }
    if at.kind() != "identifier" || !word(t(at, s)) {
        return None;
    }
    parts.push(t(at, s));
    parts.reverse();
    let path = parts.join(".");
    (parts.len() >= 2 && path == t(n, s)).then_some(path)
}

#[derive(Default)]
pub(super) struct Unit {
    pub opaque: bool,
    pub namespaces: BTreeSet<String>,
    pub targets: BTreeMap<String, String>,
    pub sites: Vec<Use>,
}

impl Unit {
    pub fn namespace(&mut self, ns: &str) {
        if ns.is_empty() {
            return;
        }
        if !ns.split('.').all(word) || ns.len() > 1024 {
            self.opaque = true;
            return;
        }
        for ns in std::iter::successors(Some(ns), |n| n.rsplit_once('.').map(|(p, _)| p)) {
            if self.namespaces.len() >= MAX_FILE_FACTS {
                self.opaque = true;
                return;
            }
            self.namespaces.insert(ns.to_owned());
        }
    }
}

/// One direct, distinct compilation-unit alias and no other using/extern
/// directives in a consumer file. More general C# imports remain unproven here.
pub(super) struct Profile {
    alias: Option<(String, String)>,
}
impl Profile {
    pub fn from(root: N<'_>, s: &str) -> Option<Self> {
        let mut alias = None;
        let mut cursor = root.walk();
        let mut visited = 0usize;
        loop {
            let n = cursor.node();
            visited += 1;
            if visited > 100_000
                || n.kind().starts_with("preproc_")
                || n.kind() == "extern_alias_directive"
            {
                return None;
            }
            if n.kind() == "using_directive" {
                if n.parent() != Some(root) || alias.is_some() {
                    return None;
                }
                let name = f(n, "name")?;
                let dest = kids(n).last()?;
                if name.kind() != "identifier"
                    || !word(t(name, s))
                    || (0..n.child_count())
                        .filter_map(|i| n.child(i))
                        .any(|x| matches!(x.kind(), "global" | "static" | "unsafe"))
                {
                    return None;
                }
                let path = dotted(dest, s)?;
                if path.split('.').next() == Some(t(name, s)) {
                    return None;
                }
                alias = Some((t(name, s).to_owned(), path));
            }
            if cursor.goto_first_child() {
                continue;
            }
            loop {
                if cursor.goto_next_sibling() {
                    break;
                }
                if !cursor.goto_parent() {
                    return Some(Self { alias });
                }
            }
        }
    }
    pub fn site(
        &self,
        ty: N<'_>,
        s: &str,
        r: &Reference,
    ) -> Option<(String, Option<String>, u32, u32)> {
        let (path, alias, terminal) = match ty.kind() {
            "qualified_name" if self.alias.is_none() => {
                let name = f(ty, "name")?;
                (dotted(ty, s)?, None, name)
            }
            "identifier" => {
                let (alias, dest) = self.alias.as_ref()?;
                if t(ty, s) != alias.as_str() {
                    return None;
                }
                (dest.clone(), Some(alias.clone()), ty)
            }
            _ => return None,
        };
        if t(terminal, s) != r.reference_name {
            return None;
        }
        let (row, col) = super::super::position(terminal, s);
        Some((path, alias, row, col))
    }
}

/// Exact native graph owner/declaration identities, without reading code again.
pub(in crate::mediatr) struct Rows<'a> {
    graph: &'a GraphFile,
    nodes: BTreeMap<&'a str, Option<&'a Node>>,
    parents: BTreeMap<&'a str, Option<&'a str>>,
    refs_at: BTreeMap<(u32, u32), usize>,
}
impl<'a> Rows<'a> {
    pub fn from(graph: &'a GraphFile) -> Option<Self> {
        if graph.nodes.len() > MAX_FILE_FACTS
            || graph.references.len() > MAX_FILE_FACTS
            || graph.edges.len() > MAX_FILE_FACTS * 4
            || !graph.diagnostics.is_empty()
        {
            return None;
        }
        let mut rows = Self {
            graph,
            nodes: BTreeMap::new(),
            parents: BTreeMap::new(),
            refs_at: BTreeMap::new(),
        };
        for node in &graph.nodes {
            rows.nodes
                .entry(node.id.as_str())
                .and_modify(|r| *r = None)
                .or_insert(Some(node));
        }
        for e in graph.edges.iter().filter(|e| e.kind == "contains") {
            rows.parents
                .entry(e.target.as_str())
                .and_modify(|r| *r = None)
                .or_insert(Some(e.source.as_str()));
        }
        for r in &graph.references {
            *rows.refs_at.entry((r.line, r.column)).or_default() += 1;
        }
        Some(rows)
    }
    pub(in crate::mediatr) fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id).copied().flatten().filter(|r| {
            r.file_path == self.graph.path && r.language == "csharp" && r.scip_symbol.is_none()
        })
    }
    pub(in crate::mediatr) fn parent(&self, id: &str) -> Option<&Node> {
        self.node(self.parents.get(id).copied().flatten()?)
    }
    pub fn exact(&self, id: &str, n: N<'_>, s: &str) -> bool {
        let Some(row) = self.node(id) else {
            return false;
        };
        let (line, col) = super::super::position(n, s);
        let end = n.end_position();
        let end_col = s[n.end_byte() - end.column..n.end_byte()]
            .encode_utf16()
            .count() as u32;
        (
            row.start_line,
            row.start_column,
            row.end_line,
            row.end_column,
        ) == (line, col, end.row as u32 + 1, end_col)
    }
    pub fn declaration(&self, id: &str, decl: N<'_>, ns: &str, s: &str) -> bool {
        let kind = match decl.kind() {
            "class_declaration" => "class",
            "struct_declaration" => "struct",
            "interface_declaration" => "interface",
            "enum_declaration" => "enum",
            "record_declaration"
                if (0..decl.child_count())
                    .filter_map(|i| decl.child(i))
                    .any(|x| x.kind() == "struct") =>
            {
                "struct"
            }
            "record_declaration" => "class",
            _ => return false,
        };
        let modifiers: Vec<_> = kids(decl)
            .filter(|n| n.kind() == "modifier")
            .map(|n| t(n, s))
            .collect();
        let ordinary = modifiers.as_slice() == ["public"]
            || kind == "class"
                && matches!(
                    modifiers.as_slice(),
                    ["public", "sealed"]
                        | ["sealed", "public"]
                        | ["public", "abstract"]
                        | ["abstract", "public"]
                );
        if !ordinary || !self.node(id).is_some_and(|r| r.kind == kind) {
            return false;
        }
        self.exact(id, decl, s)
            && self.parent(id).is_some_and(|p| {
                if ns.is_empty() {
                    p.kind == "file"
                } else {
                    p.kind == "namespace" && p.name == ns && p.qualified_name == ns
                }
            })
    }
    pub fn owner(&self, id: &str, owner: N<'_>, decl_id: &str, s: &str) -> bool {
        self.exact(id, owner, s)
            && (id == decl_id || self.parent(id).is_some_and(|p| p.id == decl_id))
    }
    pub fn reference(&self, r: &Reference) -> bool {
        r.scip_symbol.is_none()
            && r.candidates.is_empty()
            && r.source_file_path
                .as_ref()
                .is_none_or(|p| p == &self.graph.path)
            && self.refs_at.get(&(r.line, r.column)) == Some(&1)
    }
}

pub(super) struct Use {
    pub owner: String,
    pub owner_fq: String,
    pub owner_decl: String,
    pub ns: String,
    pub fq: String,
    pub alias: Option<String>,
    pub line: u32,
    pub col: u32,
    pub raw_col: u32,
    pub raw_ordinal: usize,
}

#[derive(Default)]
struct Catalog<'a> {
    namespaces: BTreeSet<&'a str>,
    types: BTreeMap<&'a str, Vec<(&'a str, usize, Option<&'a str>)>>,
    facts: usize,
    files: usize,
    opaque: bool,
}
impl Catalog<'_> {
    fn occupies(&self, name: &str) -> bool {
        self.namespaces.contains(name) || self.types.contains_key(name)
    }
    fn near(&self, ns: &str, name: &str) -> bool {
        std::iter::successors((!ns.is_empty()).then_some(ns), |x| {
            x.rsplit_once('.').map(|(p, _)| p)
        })
        .any(|p| self.occupies(&prefix(p, name)))
    }
    fn exact(&self, fq: &str) -> Option<(&str, &str)> {
        let [(path, 0, Some(id))] = self.types.get(fq)?.as_slice() else {
            return None;
        };
        (!self.namespaces.contains(fq)).then_some((*path, *id))
    }
    fn namespace_chain(&self, ns: &str) -> bool {
        std::iter::successors((!ns.is_empty()).then_some(ns), |x| {
            x.rsplit_once('.').map(|(p, _)| p)
        })
        .all(|prefix| self.namespaces.contains(prefix) && !self.types.contains_key(prefix))
    }

    fn resolves(&self, site: &Use, p: &str) -> Option<(&str, &str)> {
        if !self.namespace_chain(&site.ns)
            || self.exact(&site.owner_fq) != Some((p, site.owner_decl.as_str()))
        {
            return None;
        }
        let (head, _) = site.fq.split_once('.')?;
        // Local alias destinations are looked up at compilation-unit scope.
        // Its use must still be distinct from all nearer namespace/type names.
        if let Some(alias) = &site.alias {
            if self.occupies(alias) || self.near(&site.ns, alias) {
                return None;
            }
        } else if self.near(&site.ns, head) {
            return None;
        }
        if !self.namespace_chain(site.fq.rsplit_once('.')?.0) {
            return None;
        }
        self.exact(&site.fq)
    }
}

pub(super) fn edges(
    units: &BTreeMap<String, super::super::Unit>,
    scopes: &BTreeMap<String, String>,
    admitted: &BTreeSet<String>,
    omissions: &crate::corpus::CsharpOmissions,
    authority: &crate::corpus::CsharpAuthority,
    covered: &BTreeSet<&str>,
) -> BTreeMap<String, Vec<Edge>> {
    if admitted.len() > MAX_ADMITTED {
        return BTreeMap::new();
    }
    let active: BTreeSet<_> = units
        .iter()
        .filter(|(_, u)| !u.slots.qualified.sites.is_empty())
        .filter_map(|(p, _)| scopes.get(p).map(String::as_str))
        .collect();
    if active.is_empty() || active.len() > MAX_ACTIVE_SCOPES {
        return BTreeMap::new();
    }
    // When a C# source did not parse/read or has ambiguous markers, the scope
    // containing that path cannot claim a complete census. No ignored-body scan.
    let uncertain: Vec<_> = admitted
        .iter()
        .filter(|p| !units.contains_key(*p) || !scopes.contains_key(*p))
        .collect();
    let mut catalogs = BTreeMap::<&str, Catalog>::new();
    for scope in active {
        catalogs.insert(
            scope,
            Catalog {
                opaque: !super::super::scopes::qualified_scope_name(scope)
                    || omissions.affects(scope)
                    || !authority.complete(scope, admitted)
                    || uncertain
                        .iter()
                        .any(|q| super::super::scopes::may_participate(scope, q)),
                ..Default::default()
            },
        );
    }
    let mut total = 0usize;
    for (p, u) in units {
        let Some(scope) = scopes.get(p) else { continue };
        let Some(cat) = catalogs.get_mut(scope.as_str()) else {
            continue;
        };
        cat.files += 1;
        let facts = u.slots.declarations.len()
            + u.slots.qualified.namespaces.len()
            + u.slots.qualified.sites.len();
        total = total.saturating_add(facts);
        if total > MAX_ALL_FACTS {
            return BTreeMap::new();
        }
        cat.facts = cat.facts.saturating_add(facts);
        cat.opaque |= cat.files > MAX_SCOPE_FILES
            || cat.facts > MAX_SCOPE_FACTS
            || u.slots.opaque
            || u.slots.qualified.opaque;
        if cat.opaque {
            continue;
        }
        cat.namespaces
            .extend(u.slots.qualified.namespaces.iter().map(String::as_str));
        for (fq, arity, _) in &u.slots.declarations {
            cat.types.entry(fq).or_default().push((
                p,
                *arity,
                u.slots.qualified.targets.get(fq).map(String::as_str),
            ));
        }
    }
    let mut out = BTreeMap::<String, Vec<Edge>>::new();
    for (p, u) in units {
        let Some(scope) = scopes.get(p) else { continue };
        let Some(cat) = catalogs.get(scope.as_str()) else {
            continue;
        };
        if cat.opaque || covered.contains(p.as_str()) {
            continue;
        }
        for site in &u.slots.qualified.sites {
            let Some((target_path, target)) = cat.resolves(site, p) else {
                continue;
            };
            if covered.contains(target_path) {
                continue;
            }
            out.entry(p.clone()).or_default().push(Edge {
                source:site.owner.clone(), target:target.into(), kind:"references".into(), line:Some(site.line), column:Some(site.col), provenance:"heuristic".into(),
                metadata:serde_json::json!({"basis":"csharp-declared-type-slot","qualification":if site.alias.is_some() {"local-alias"} else {"explicit-namespace"},"rawColumn":site.raw_col,"rawOrdinal":site.raw_ordinal,"rawOrdinalDomain":"extractor-references","runtimeVerified":false,"classpathVerified":false}),
            });
        }
    }
    out
}
