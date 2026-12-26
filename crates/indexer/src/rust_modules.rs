//! Conservative, non-executing Rust name resolution inside declared local Cargo targets.
//! Cargo identity without a declared module path is not a dependency edge.
mod associated;
mod lifetime_scope;
mod manifest;
mod rocket;
pub(crate) use rocket::Plan as RocketPlan;
pub(crate) use lifetime_scope::SourceStamp;
mod standalone;
mod syntax;
use super::resolution::ident;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Reference};
use manifest::{join, Projects};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vis {
    Private,
    Parent,
    Crate,
    Public,
    Unknown,
}
#[derive(Clone)]
struct Def {
    ordinary_arity: Option<usize>,
    id: String,
    kind: String,
}
enum Item {
    Decl(Def),
    Use(Vec<String>),
    Module,
    Opaque,
}
struct Entry {
    vis: Vis,
    item: Item,
}
struct Site {
    kind: String,
    src: String,
    path: Vec<String>,
    line: u32,
    col: u32,
    direct: bool,
    argc: Option<usize>,
}
impl Site {
    fn from_ref(r: &Reference, path: Vec<String>, direct: bool) -> Self {
        Self {
            kind: r.reference_kind.clone(),
            src: r.from_node_id.clone(),
            path,
            line: r.line,
            col: r.column,
            direct,
            argc: None,
        }
    }
}
#[derive(Default)]
struct Unit {
    standalone_opaque: bool,
    lifetime_opaque: bool,
    lifetime_sites: Vec<Site>,
    exact_free_arity: BTreeMap<String, usize>,
    entries: BTreeMap<String, Vec<Entry>>,
    members: Vec<associated::Member>,
    sites: Vec<Site>,
    opaque: bool,
}
#[derive(Default)]
pub(super) struct Bridge {
    units: BTreeMap<String, Unit>,
    projects: Projects,
    standalone: standalone::Tree,
    source_stamps: BTreeMap<String, SourceStamp>,
    lifetime: lifetime_scope::Scope,
    rocket: rocket::Authority,
}
type Addr = (String, Vec<String>);
struct Map<'a> {
    bridge: &'a Bridge,
    at: BTreeMap<Addr, &'a str>,
    addresses: BTreeMap<String, Vec<Addr>>,
    covered: &'a BTreeSet<&'a str>,
}
fn parent(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |t| t.0)
}
fn allowed(v: Vis, owner: &Addr, request: &Addr) -> bool {
    match v {
        Vis::Public => true,
        Vis::Unknown => false,
        Vis::Crate => owner.0 == request.0,
        Vis::Private | Vis::Parent => {
            let n = owner.1.len().saturating_sub(usize::from(v == Vis::Parent));
            owner.0 == request.0 && request.1.starts_with(&owner.1[..n])
        }
    }
}
impl Bridge {
    pub(crate) fn new(dir: &Dir, rocket_root_admitted: bool) -> Self {
        Self { rocket: rocket::Authority::new(dir, rocket_root_admitted), ..Self::default() }
    }
    pub(crate) fn rocket_plan(&self, dir: &Dir, covered: &BTreeSet<&str>) -> RocketPlan {
        rocket::prepare(self, dir, covered)
    }
    pub(super) fn read(dir: &Dir, path: &str) -> Option<(Vec<u8>, SourceStamp)> {
        lifetime_scope::read(dir, path)
    }
    pub fn scan(
        &mut self,
        graph: &GraphFile,
        src: &str,
        tree: tree_sitter::Node,
        stamp: Option<SourceStamp>,
    ) {
        let held = stamp.is_some();
        if let Some(stamp) = stamp {
            self.source_stamps.insert(graph.path.clone(), stamp);
        }
        self.rocket.scan(graph, src, tree, held);
        self.units
            .insert(graph.path.clone(), syntax::scan(graph, src, tree));
    }
    pub fn manifests(&mut self, dir: &Dir) -> anyhow::Result<&BTreeMap<String, String>> {
        self.projects = Projects::read(dir, self.units.keys().cloned())?;
        self.standalone = standalone::Tree::read(dir, &self.units, &self.projects)?;
        self.lifetime = lifetime_scope::Scope::plan(self, dir)?;
        if let Some(signature) = self.lifetime.signature() {
            self.projects
                .hashes
                .insert("\0rust-lifetime-crate-physical-v1".into(), signature);
        }
        if let Some(signature) = self.standalone.signature() {
            self.projects
                .hashes
                .insert("\0rustc-explicit-lib-tree".into(), signature);
        }
        Ok(&self.projects.hashes)
    }
    pub fn recheck_lifetime(&self, dir: &Dir) -> anyhow::Result<()> {
        self.lifetime.recheck(dir)
    }
    pub fn managed(&self) -> BTreeSet<&str> {
        self.projects.owner.keys().map(String::as_str).collect()
    }
    /// Expose exactly one declared Cargo module path for each supported root item.
    /// The display alias is not a new symbol ID, export, or proof of visibility.
    pub fn annotate_declarations(&self, covered: &BTreeSet<&str>, files: &mut [GraphFile]) {
        let map = Map::new(self, covered, false);
        for f in files.iter_mut().filter(|f| f.language == "rust") {
            let Some([addr]) = map.addresses.get(&f.path).map(Vec::as_slice) else {
                continue;
            };
            let (root, modules) = addr;
            // Do not infer through an authoritative compiler-owned ancestor.
            if !(0..=modules.len()).all(|i| {
                map.at
                    .get(&(root.clone(), modules[..i].to_vec()))
                    .is_some_and(|p| !covered.contains(*p))
            }) {
                continue;
            }
            let Some(unit) = self.units.get(&f.path) else {
                continue;
            };
            let module = modules.join("::");
            for n in &mut f.nodes {
                let Some(
                    [Entry {
                        item: Item::Decl(def),
                        ..
                    }],
                ) = unit.entries.get(&n.name).map(Vec::as_slice)
                else {
                    continue;
                };
                if def.id != n.id || !(n.metadata.is_null() || n.metadata.is_object()) {
                    continue;
                }
                let path = if module.is_empty() {
                    n.name.clone()
                } else {
                    format!("{module}::{}", n.name)
                };
                n.metadata["declaredRustPath"] = path.into();
            }
        }
    }
    pub fn apply(&self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let map = Map::new(self, covered, true);
        let methods = associated::Index::new(&map);
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (file, u) in &self.units {
            let Some([a]) = map.addresses.get(file).map(Vec::as_slice) else {
                continue;
            };
            if covered.contains(file.as_str()) {
                continue;
            }
            let source_only = self.standalone.root.as_ref() == Some(&a.0);
            if source_only
                && !(0..=a.1.len()).all(|i| {
                    map.at
                        .get(&(a.0.clone(), a.1[..i].to_vec()))
                        .is_some_and(|p| !covered.contains(*p))
                })
            {
                continue;
            }
            // The new explicit crate-root profile does not use ordinary alias,
            // associated, external, or name-based fallback.
            if !source_only && !u.lifetime_opaque && map.lifetime_chain(a) {
                for site in &u.lifetime_sites {
                    if let Some((dest, d)) = map.direct_crate_target(a, site) {
                        if dest == file || covered.contains(dest) {
                            continue;
                        }
                        out.entry(file.clone()).or_default().push(Edge {
                            source:site.src.clone(),target:d.id.clone(),kind:site.kind.clone(),
                            line:Some(site.line),column:Some(site.col),provenance:"heuristic".into(),
                            metadata:serde_json::json!({"basis":"rust-lifetime-impl-explicit-crate","runtimeVerified":false}),
                        });
                    }
                }
            }
            for site in &u.sites {
                if source_only
                    && (site.kind != "calls" || site.path.len() < 2 || site.argc.is_none())
                {
                    continue;
                }
                let mut examined = BTreeSet::new();
                let target = map
                    .follow(a, &site.path, &mut examined, 0)
                    .filter(|(_, d)| {
                        (site.direct || d.kind == "function")
                            && (!source_only || d.ordinary_arity == site.argc)
                    })
                    .map(|(p, d)| (p, d, "rust-declared-binding"))
                    .or_else(|| {
                        if source_only {
                            return None;
                        }
                        methods
                            .target(&map, a, site)
                            .map(|(p, d)| (p, d, "rust-inherent-function"))
                    });
                if let Some((dest, d, basis)) = target {
                    if dest == file || covered.contains(dest) {
                        continue;
                    }
                    out.entry(file.clone()).or_default().push(Edge {
                        source: site.src.clone(),
                        target: d.id.clone(),
                        kind: site.kind.clone(),
                        line: Some(site.line),
                        column: Some(site.col),
                        provenance: "heuristic".into(),
                        metadata: if source_only {serde_json::json!({"basis":"rust-declared-module-tree","conditionalRoot":a.0,"buildVerified":false,"runtimeVerified":false})}else{serde_json::json!({"basis":basis,"runtimeVerified":false})},
                    });
                }
            }
        }
        out
    }
}
impl<'a> Map<'a> {
    fn new(bridge: &'a Bridge, covered: &'a BTreeSet<&'a str>, standalone: bool) -> Self {
        Self::new_inner(bridge, covered, standalone, false)
    }
    /// A separate Rocket-only address map; the ordinary map does not split
    /// opaque macro/type namespace entries or admit attributed handlers.
    fn new_rocket(bridge: &'a Bridge, covered: &'a BTreeSet<&'a str>) -> Self {
        Self::new_inner(bridge, covered, false, true)
    }
    fn new_inner(bridge: &'a Bridge, covered: &'a BTreeSet<&'a str>, standalone: bool, rocket_only: bool) -> Self {
        let mut m = Self {
            bridge,
            at: BTreeMap::new(),
            addresses: BTreeMap::new(),
            covered,
        };
        let mut q = VecDeque::new();
        for (dir, p) in &bridge.projects.manifests {
            for root in &p.roots {
                if rocket_only && (!dir.is_empty() || root != "src/lib.rs" || p.library.as_ref().is_none_or(|(_, lib)|lib != root)) {
                    continue;
                }
                if bridge.units.contains_key(root) {
                    q.push_back((
                        Some(dir.as_str()),
                        (root.clone(), vec![]),
                        root.clone(),
                        parent(root).to_string(),
                    ))
                }
            }
        }
        if let Some(root) = bridge.standalone.root.as_ref().filter(|_| standalone) {
            q.push_back((
                None,
                (root.clone(), vec![]),
                root.clone(),
                parent(root).into(),
            ));
        }
        while let Some((pkg, a, path, child_dir)) = q.pop_front() {
            let Some((p, u)) = bridge.units.get_key_value(&path) else {
                continue;
            };
            if u.opaque
                || bridge.projects.owner.get(&path).map(String::as_str) != pkg
                || (pkg.is_none() && (u.standalone_opaque || covered.contains(path.as_str())))
                || m.at.contains_key(&a)
                || a.1.len() > 64
            {
                continue;
            }
            m.at.insert(a.clone(), p);
            m.addresses.entry(path).or_default().push(a.clone());
            for (name, entries) in &u.entries {
                if rocket_only {
                    if bridge.rocket.module_entry(p, &a, name, entries).is_none() {
                        continue;
                    }
                } else if !matches!(
                    entries.as_slice(),
                    [Entry {
                        item: Item::Module,
                        ..
                    }]
                ) {
                    continue;
                }
                let Some(base) = join(&child_dir, name) else {
                    continue;
                };
                let cands = [format!("{base}.rs"), format!("{base}/mod.rs")];
                let found: Vec<_> = cands
                    .iter()
                    .filter(|p| bridge.units.contains_key(*p))
                    .collect();
                if let [target] = found.as_slice() {
                    if pkg.is_none() && !bridge.standalone.children.contains(*target) {
                        continue;
                    }
                    let mut next = a.clone();
                    next.1.push(name.clone());
                    q.push_back((pkg, next, target.to_string(), base));
                }
            }
        }
        m
    }
    fn lifetime_chain(&self, addr: &Addr) -> bool {
        (0..=addr.1.len()).all(|i| {
            let a = (addr.0.clone(), addr.1[..i].to_vec());
            self.at.get(&a).is_some_and(|p| {
                !self.covered.contains(*p)
                    && self.bridge.lifetime.admits(&a, p)
                    && self
                        .bridge
                        .units
                        .get(*p)
                        .is_some_and(|u| !u.opaque && !u.lifetime_opaque)
            })
        })
    }

    fn direct_crate_target(&self, access: &Addr, site: &Site) -> Option<(&'a str, &'a Def)> {
        if site.path.first()?.as_str() != "crate" || site.kind != "calls" || site.path.len() < 2 {
            return None;
        }
        let argc = site.argc?;
        let mut at = (access.0.clone(), vec![]);
        for (i, name) in site.path[1..].iter().enumerate() {
            let p = *self.at.get(&at)?;
            if self.covered.contains(p) || !self.bridge.lifetime.admits(&at, p) {
                return None;
            }
            let u = self.bridge.units.get(p)?;
            if u.opaque || u.lifetime_opaque {
                return None;
            }
            let [entry] = u.entries.get(name)?.as_slice() else {
                return None;
            };
            if !allowed(entry.vis, &at, access) {
                return None;
            }
            let last = i + 2 == site.path.len();
            match (&entry.item, last) {
                (Item::Module, false) => at.1.push(name.clone()),
                (Item::Decl(d), true)
                    if d.kind == "function" && u.exact_free_arity.get(&d.id) == Some(&argc) =>
                {
                    return Some((p, d))
                }
                _ => return None,
            }
        }
        None
    }
    fn follow(
        &self,
        context: &Addr,
        path: &[String],
        seen: &mut BTreeSet<(Addr, Vec<String>)>,
        n: usize,
    ) -> Option<(&'a str, &'a Def)> {
        if n >= 32
            || path.is_empty()
            || path.len() > 64
            || !seen.insert((context.clone(), path.to_vec()))
        {
            return None;
        }
        let mut at = context.clone();
        let mut rest = path;
        match rest[0].as_str() {
            "crate" => {
                at.1.clear();
                rest = &rest[1..]
            }
            "self" => rest = &rest[1..],
            "super" => {
                while rest.first().is_some_and(|s| s == "super") {
                    at.1.pop()?;
                    rest = &rest[1..];
                }
            }
            name => {
                let p = *self.at.get(&at)?;
                let u = self.bridge.units.get(p)?;
                if !u.entries.contains_key(name) {
                    let pkg = self.bridge.projects.owner.get(p)?;
                    let r = self.bridge.projects.external(pkg, &at.0, name)?;
                    at = (r, vec![]);
                    rest = &rest[1..]
                }
            }
        }
        self.walk(&at, rest, context, seen, n)
    }
    fn walk(
        &self,
        at: &Addr,
        rest: &[String],
        access: &Addr,
        seen: &mut BTreeSet<(Addr, Vec<String>)>,
        n: usize,
    ) -> Option<(&'a str, &'a Def)> {
        if n > 64 {
            return None;
        }
        let (head, tail) = rest.split_first()?;
        let p = *self.at.get(at)?;
        if self.covered.contains(p) {
            return None;
        }
        let unit = self.bridge.units.get(p)?;
        let [entry] = unit.entries.get(head)?.as_slice() else {
            return None;
        };
        if !allowed(entry.vis, at, access) {
            return None;
        }
        match &entry.item {
            Item::Opaque => None,
            Item::Decl(d) if tail.is_empty() => Some((p, d)),
            Item::Decl(_) => None,
            Item::Module => {
                let mut a = at.clone();
                a.1.push(head.clone());
                self.walk(&a, tail, access, seen, n + 1)
            }
            Item::Use(binding) => {
                if self.bridge.standalone.root.as_ref() == Some(&at.0) && at != access {
                    // This finite profile accepts local aliases, not exports whose
                    // effective visibility may differ from that of the final item.
                    return None;
                }
                if at.0 != access.0 && !tail.is_empty() {
                    // A re-export of a namespace needs visibility proof for the namespace
                    // itself, not just for a public function that happens to be beneath it.
                    return None;
                }
                let mut dest = binding.clone();
                dest.extend(tail.iter().cloned());
                let (p, target) = self.follow(at, &dest, seen, n + 1)?;
                // Public re-exports may cross private intermediary modules, never a private final declaration.
                if at.0 != access.0 {
                    let unit = self.bridge.units.get(p)?;
                    let kind = target.kind.as_str();
                    let public = unit.entries.values().flatten().any(|e| {
                        matches!(&e.item,Item::Decl(d) if d.id==target.id && d.kind==kind)
                            && e.vis == Vis::Public
                    });
                    if !public {
                        return None;
                    }
                }
                Some((p, target))
            }
        }
    }
}
