//! Complete held-directory authority for the import-free cross-file receiver profile.
use super::{Map, Set, kids, one, text};
use crate::corpus::held_names::{self, Kind, Observation};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Node as GraphNode};
use tree_sitter::Node;

const MAX_FILES: usize = 64;
const MAX_NAMES: usize = 256;
const MAX_TEXT: u64 = 256 * 1024;
const MAX_DECLARATIONS: usize = 256;
const MAX_SITES: usize = 512;
pub(super) const MAX_BINDINGS: usize = 128;

#[derive(Default)]
pub(super) struct Package {
    files: Map<String, File>,
    sites: Vec<Site>,
    overflow: bool,
}
struct File {
    hash: String,
    structs: Map<String, Struct>,
    methods: Map<String, Method>,
}
struct Struct {
    id: String,
    fields: Map<String, Option<String>>,
}
struct Method {
    id: String,
    arity: usize,
}
pub(super) struct Site {
    pub(super) file: String,
    pub(super) source: String,
    pub(super) caller: String,
    pub(super) raw: String,
    pub(super) base: String,
    pub(super) field: Option<String>,
    pub(super) member: String,
    pub(super) arity: usize,
    pub(super) blocked: Set<String>,
    pub(super) line: u32,
    pub(super) column: u32,
}
fn file_name(name: &str) -> bool {
    name.strip_suffix(".go").is_some_and(|stem| {
        !stem.is_empty() && stem.len() <= 128 && stem.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}
pub(crate) fn source_path(path: &str) -> bool {
    path.len() <= 1024
        && path.split('/').count() <= 16
        && file_name(path.rsplit('/').next().unwrap_or(""))
        && path.split('/').all(|c| {
            !c.is_empty()
                && !c.starts_with('.')
                && c.len() <= 128
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
}
pub(super) fn plain_package_file(
    f: &GraphFile,
    s: &str,
    root: Node,
    pkg: &str,
    structs: usize,
    functions: usize,
) -> bool {
    // No implicit import-name resolution, conditional source, or uncounted
    // top-level names. Extend the admitted CST shapes only with their own proof.
    if !source_path(&f.path)
        || s.len() as u64 > MAX_TEXT
        || structs > MAX_DECLARATIONS
        || functions > MAX_DECLARATIONS
        || s.contains('\u{feff}')
        || ["//go:", "// +build", "//+build", "//line ", "/*line "]
            .iter()
            .any(|token| s.contains(*token))
    {
        return false;
    }
    let mut packages = 0;
    let mut types = 0;
    let mut funcs = 0;
    for child in kids(root) {
        match child.kind() {
            "package_clause" => {
                packages += 1;
                if one(child).is_none_or(|n| text(n, s) != pkg) {
                    return false;
                }
            }
            "type_declaration" => {
                for n in kids(child) {
                    if n.kind() != "type_spec" {
                        return false;
                    }
                    types += 1;
                }
            }
            "method_declaration" | "function_declaration" => funcs += 1,
            _ => return false,
        }
    }
    packages == 1 && types == structs && funcs == functions
}
impl Package {
    pub(super) fn admit(
        &mut self,
        f: &GraphFile,
        structs: &Map<&str, Map<&str, Option<&str>>>,
        nodes: &Map<&str, &str>,
        methods: &Map<String, (&str, usize)>,
    ) -> bool {
        if self.files.len() >= MAX_FILES {
            self.overflow = true;
            return false;
        }
        if structs.len() != nodes.len() || !structs.keys().all(|name| nodes.contains_key(name)) {
            return false;
        }
        let structs = structs
            .iter()
            .map(|(name, fields)| {
                (
                    (*name).into(),
                    Struct {
                        id: nodes[name].into(),
                        fields: fields
                            .iter()
                            .map(|(name, ty)| ((*name).into(), ty.map(str::to_owned)))
                            .collect(),
                    },
                )
            })
            .collect();
        let methods = methods
            .iter()
            .map(|(name, (id, arity))| {
                (
                    name.clone(),
                    Method {
                        id: (*id).into(),
                        arity: *arity,
                    },
                )
            })
            .collect();
        if self
            .files
            .insert(
                f.path.clone(),
                File {
                    hash: f.content_hash.clone(),
                    structs,
                    methods,
                },
            )
            .is_some()
        {
            self.overflow = true;
            return false;
        }
        true
    }
    pub(super) fn site(&mut self, site: Site) {
        if self.sites.len() >= MAX_SITES {
            self.overflow = true;
        } else {
            self.sites.push(site);
        }
    }
}

#[derive(Default)]
pub(crate) struct Prepared {
    pub(crate) links: Map<String, Vec<Edge>>,
    stamps: Vec<(String, Kind, Observation)>,
}
impl Prepared {
    pub(crate) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.stamps
                .iter()
                .all(|(p, k, before)| held_names::observe(dir, p, *k) == *before),
            "Go cross-file receiver package authority changed before publication; retry"
        );
        Ok(())
    }
}

pub(super) fn prepare<'a>(
    dir: &Dir,
    files: &[GraphFile],
    covered: &Set<&str>,
    packages: impl Iterator<Item = (&'a str, &'a Map<String, usize>, &'a Package)>,
) -> Prepared {
    let mut out = Prepared::default();
    let by_path: Map<_, _> = files.iter().map(|f| (f.path.as_str(), f)).collect();
    for (parent, declared, pkg) in packages {
        if pkg.overflow || pkg.files.len() < 2 || pkg.sites.is_empty() {
            continue;
        }
        let Some((names, directory)) = held_names::directory_names(dir, parent, MAX_NAMES) else {
            continue;
        };
        // Metadata-only complete census before opening any candidate. An
        // ignored/omitted, conditional, noncanonical or differently packaged
        // sibling makes the whole package uncertain; never read that sibling.
        let siblings: Set<_> = names
            .iter()
            .filter(|n| n.to_ascii_lowercase().ends_with(".go"))
            .map(|n| {
                if parent.is_empty() {
                    n.clone()
                } else {
                    format!("{parent}/{n}")
                }
            })
            .collect();
        if siblings != pkg.files.keys().cloned().collect::<Set<_>>()
            || siblings
                .iter()
                .map(|p| p.to_ascii_lowercase())
                .collect::<Set<_>>()
                .len()
                != siblings.len()
            || siblings.iter().any(|p| covered.contains(p.as_str()))
        {
            continue;
        }
        let mut stamps = vec![(parent.to_string(), Kind::Directory, directory)];
        let mut admitted = Map::new();
        for (path, input) in &pkg.files {
            let Some(f) = by_path
                .get(path.as_str())
                .copied()
                .filter(|f| f.language == "go" && f.content_hash == input.hash)
            else {
                break;
            };
            let Some((bytes, stamp)) = held_names::read_go(dir, path, MAX_TEXT) else {
                break;
            };
            let Some(text) = crate::changes::accepted_text(bytes) else {
                break;
            };
            if crate::changes::digest(&text) != input.hash {
                break;
            }
            stamps.push((path.clone(), Kind::GoSource, stamp));
            admitted.insert(path.as_str(), f);
        }
        if admitted.len() != pkg.files.len()
            || !stamps
                .iter()
                .all(|(p, k, b)| held_names::observe(dir, p, *k) == *b)
        {
            continue;
        }
        let mut added = false;
        for site in &pkg.sites {
            if let Some(e) = selected(pkg, declared, &admitted, site) {
                out.links.entry(site.file.clone()).or_default().push(e);
                added = true;
            }
        }
        if added {
            out.stamps.extend(stamps);
        }
    }
    out
}

fn exact_node<'a>(f: &'a GraphFile, id: &str, qname: &str, kind: &str) -> Option<&'a GraphNode> {
    let mut nodes = f.nodes.iter().filter(|n| n.id == id);
    let n = nodes.next()?;
    (nodes.next().is_none()
        && n.file_path == f.path
        && n.kind == kind
        && n.qualified_name == qname
        && n.scip_symbol.is_none())
    .then_some(n)
}
fn file_owner<'a>(f: &'a GraphFile, node: &GraphNode) -> Option<&'a GraphNode> {
    let mut files = f.nodes.iter().filter(|n| n.kind == "file");
    let file = files.next()?;
    (files.next().is_none()
        && file.file_path == f.path
        && file.scip_symbol.is_none()
        && f.edges
            .iter()
            .filter(|e| {
                e.kind == "contains"
                    && e.source == file.id
                    && e.target == node.id
                    && e.provenance == "tree-sitter"
            })
            .count()
            == 1)
        .then_some(file)
}
fn struct_decl<'a>(
    pkg: &'a Package,
    declared: &Map<String, usize>,
    files: &Map<&str, &GraphFile>,
    name: &str,
) -> Option<(&'a Struct, String)> {
    if declared.get(name) != Some(&1) {
        return None;
    }
    let mut structs = pkg
        .files
        .iter()
        .filter_map(|(p, f)| f.structs.get(name).map(|s| (p, s)));
    let (path, st) = structs.next()?;
    if structs.next().is_some() {
        return None;
    }
    let f = files.get(path.as_str())?;
    let node = exact_node(f, &st.id, name, "struct")?;
    file_owner(f, node)?;
    Some((st, path.clone()))
}
fn owns_method(
    files: &Map<&str, &GraphFile>,
    owner: &Struct,
    owner_path: &str,
    method: &GraphNode,
    method_file: &GraphFile,
) -> bool {
    let Some(file) = file_owner(method_file, method) else {
        return false;
    };
    let mut semantic = files
        .values()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "contains" && e.target == method.id && e.source != file.id);
    let Some(e) = semantic.next() else {
        return false;
    };
    semantic.next().is_none()
        && e.source == owner.id
        && if owner_path == method.file_path {
            e.provenance == "tree-sitter"
        } else {
            e.provenance == "heuristic" && e.metadata["basis"] == "go-package-receiver"
        }
}
fn selected(
    pkg: &Package,
    declared: &Map<String, usize>,
    files: &Map<&str, &GraphFile>,
    site: &Site,
) -> Option<Edge> {
    if declared.get(&site.caller) != Some(&1)
        || site.blocked.contains(&site.base)
        || site.blocked.contains(&site.caller)
    {
        return None;
    }
    let caller_file = files.get(site.file.as_str())?;
    let kind = if site.caller.contains("::") {
        "method"
    } else {
        "function"
    };
    let caller = exact_node(caller_file, &site.source, &site.caller, kind)?;
    file_owner(caller_file, caller)?;
    if let Some((receiver, _)) = site.caller.split_once("::") {
        let (st, path) = struct_decl(pkg, declared, files, receiver)?;
        if !owns_method(files, st, &path, caller, caller_file) {
            return None;
        }
    }
    let (base, _) = struct_decl(pkg, declared, files, &site.base)?;
    let ty = if let Some(field) = &site.field {
        base.fields.get(field)?.as_deref()?
    } else {
        site.base.as_str()
    };
    if site.blocked.contains(ty) || site.arity > 0 && declared.contains_key("string") {
        return None;
    }
    let (target, path) = struct_decl(pkg, declared, files, ty)?;
    if target.fields.contains_key(&site.member) {
        return None;
    }
    let qname = format!("{ty}::{}", site.member);
    if declared.get(&qname) != Some(&1) {
        return None;
    }
    let mut methods = pkg
        .files
        .iter()
        .filter_map(|(p, f)| f.methods.get(&qname).map(|m| (p, m)));
    let (method_path, method) = methods.next()?;
    if methods.next().is_some() || method.arity != site.arity || method_path == &site.file {
        return None;
    }
    let f = files.get(method_path.as_str())?;
    let node = exact_node(f, &method.id, &qname, "method")?;
    if !owns_method(files, target, &path, node, f) {
        return None;
    }
    // Confirm the exact original call remains after overlays and no ambiguous
    // raw observation was substituted; never add a duplicate site.
    let mut refs = caller_file.references.iter().filter(|r| {
        r.from_node_id == site.source
            && r.reference_kind == "calls"
            && r.line == site.line
            && r.column == site.column
    });
    let r = refs.next()?;
    if refs.next().is_some()
        || r.scip_symbol.is_some()
        || !r.candidates.is_empty()
        || r.source_file_path
            .as_deref()
            .is_some_and(|p| p != site.file)
        || r.reference_name != site.raw
    {
        return None;
    }
    Some(Edge {
        source: site.source.clone(),
        target: method.id.clone(),
        kind: "calls".into(),
        line: Some(site.line),
        column: Some(site.column),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"basis":"go-declared-receiver-cross-file","runtimeVerified":false}),
    })
}
