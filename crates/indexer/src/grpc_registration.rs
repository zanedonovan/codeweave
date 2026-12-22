//! Conservative, non-executing Go gRPC wiring. Generated fallback bodies never call application methods.
mod generated;
mod go;
mod scope;
use super::resolution::GoModules;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Node as Row};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
const GRPC: &str = "google.golang.org/grpc";

#[derive(Clone, Debug, Eq, PartialEq)]
struct Type {
    package: Option<String>,
    name: String,
    pointer: bool,
}
#[derive(Clone)]
struct Rpc {
    name: String,
    request: String,
    response: String,
    adapter: Row,
}
struct Service {
    name: String,
    interface: String,
    entries: Vec<Rpc>,
    descriptor: String,
    trusted_offsets: [usize; 2],
}
struct Method {
    owner: String,
    name: String,
    signature: Option<(Type, Type)>,
    row_id: Option<String>,
}
struct Site {
    registrar_package: String,
    interface: String,
    concrete: Type,
    line: u32,
    col: u32,
}
enum DescriptorOwner {
    Local,
    Import(String),
    Unknown,
}
#[derive(Default)]
struct File {
    pkg: String,
    conditional: bool,
    types: BTreeMap<String, usize>,
    // All non-literal source mentions, including descriptor escapes through helper functions.
    descriptor_uses: Vec<(DescriptorOwner, String, usize)>,
    shadows_builtin: bool,
    structs: BTreeMap<String, Vec<Type>>,
    methods: Vec<Method>,
    services: Vec<Service>,
    sites: Vec<Site>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    docs: BTreeMap<String, File>,
    allowed: BTreeMap<String, bool>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, g: &GraphFile, src: &str, root: Node, pkg: &str) {
        if g.path.ends_with("_test.go") {
            return;
        } // production graph only.
        self.docs
            .insert(g.path.clone(), go::scan(g, src, root, pkg));
    }
    pub(crate) fn project_scopes(
        &mut self,
        dir: &Dir,
        mods: &GoModules,
    ) -> anyhow::Result<BTreeMap<String, bool>> {
        if self
            .docs
            .values()
            .any(|d| !d.sites.is_empty() || !d.services.is_empty())
        {
            self.allowed = scope::checked_modules(dir, mods)?;
        }
        Ok(self.allowed.clone())
    }
    pub(crate) fn apply(
        self,
        mods: &GoModules,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        // Keep all possible declarations in the census; SCIP covering one duplicate must not
        // turn another candidate into a unique package/definition.
        let mut packages: BTreeMap<(&str, String), Vec<(&str, &File)>> = BTreeMap::new();
        for (path, doc) in &self.docs {
            if let Some((root, pkg)) = scope::package(mods, path) {
                if self.allowed.get(root) == Some(&true) {
                    packages.entry((root, pkg)).or_default().push((path, doc));
                }
            }
        }
        let mut candidates: BTreeMap<(&str, &str, &str), Vec<(&str, &str, &Site)>> =
            BTreeMap::new();
        for ((root, pkg), files) in &packages {
            for (p, f) in files {
                for site in &f.sites {
                    candidates
                        .entry((root, &site.registrar_package, &site.interface))
                        .or_default()
                        .push((p, pkg, site));
                }
            }
        }
        let valid = |fs: &Vec<(&str, &File)>| {
            !fs.is_empty()
                && fs
                    .iter()
                    .all(|(_, d)| !d.conditional && !d.shadows_builtin && d.pkg == fs[0].1.pkg)
        };
        for ((root, contract_pkg, iface), choices) in candidates {
            let [(reg_path, reg_pkg, site)] = choices.as_slice() else {
                continue;
            };
            let impl_pkg = site.concrete.package.as_deref().unwrap_or(reg_pkg);
            let (Some(api), Some(app), Some(imp)) = (
                packages.get(&(root, contract_pkg.into())),
                packages.get(&(root, (*reg_pkg).into())),
                packages.get(&(root, impl_pkg.into())),
            ) else {
                continue;
            };
            if !valid(api) || !valid(app) || !valid(imp) || covered.contains(*reg_path) {
                continue;
            }
            let mut services = api.iter().flat_map(|(p, d)| {
                d.services
                    .iter()
                    .filter(|v| v.interface == iface)
                    .map(move |v| (*p, v))
            });
            let Some((srcpath, service)) = services.next() else {
                continue;
            };
            if services.next().is_some() || covered.contains(srcpath) {
                continue;
            }
            // The generator exports a mutable ServiceDesc, not an immutable table. Refuse
            // any other source use, including a pointer escape or a slice copy: either
            // could change the dispatch table before this registration executes.
            let escaped =
                packages
                    .iter()
                    .filter(|((r, _), _)| *r == root)
                    .any(|((_, pkg), docs)| {
                        docs.iter().any(|(path, d)| {
                            d.descriptor_uses.iter().any(|(owner, name, at)| {
                                name == &service.descriptor
                                    && match owner {
                                        DescriptorOwner::Local => pkg == contract_pkg,
                                        DescriptorOwner::Import(p) => p == contract_pkg,
                                        DescriptorOwner::Unknown => true,
                                    }
                                    && !(*path == srcpath && service.trusted_offsets.contains(at))
                            })
                        })
                    });
            if escaped {
                continue;
            }
            let unique = |fs: &Vec<(&str, &File)>, name: &str| {
                fs.iter()
                    .map(|(_, d)| d.types.get(name).copied().unwrap_or(0))
                    .sum::<usize>()
                    == 1
            };
            if !unique(api, iface)
                || !unique(imp, &site.concrete.name)
                || !unique(api, &format!("Unimplemented{iface}"))
            {
                continue;
            }
            let mut st = imp
                .iter()
                .filter_map(|(p, d)| d.structs.get(&site.concrete.name).map(|v| (*p, v)));
            let Some((sp, fields)) = st.next() else {
                continue;
            };
            if st.next().is_some()
                || covered.contains(sp)
                || !fields.iter().any(|ty| {
                    !ty.pointer
                        && ty.name == format!("Unimplemented{iface}")
                        && ty.package.as_deref().unwrap_or(impl_pkg) == contract_pkg
                })
            {
                continue;
            }
            let mut edges = vec![];
            for rpc in &service.entries {
                // Named message types are declared in the contract package. No type alias guessing.
                if [&rpc.request, &rpc.response].iter().any(|n| {
                    !unique(api, n)
                        || !api
                            .iter()
                            .any(|(p, d)| !covered.contains(*p) && d.structs.contains_key(*n))
                }) {
                    break;
                }
                let mut methods = imp.iter().flat_map(|(p, d)| {
                    d.methods
                        .iter()
                        .filter(|m| m.owner == site.concrete.name && m.name == rpc.name)
                        .map(move |m| (*p, m))
                });
                let Some((targetpath, m)) = methods.next() else {
                    break;
                };
                let (Some((req, resp)), Some(to)) = (&m.signature, &m.row_id) else {
                    break;
                };
                if methods.next().is_some()
                    || covered.contains(targetpath)
                    || !req.pointer
                    || !resp.pointer
                    || req.package.as_deref().unwrap_or(impl_pkg) != contract_pkg
                    || resp.package.as_deref().unwrap_or(impl_pkg) != contract_pkg
                    || req.name != rpc.request
                    || resp.name != rpc.response
                {
                    break;
                }
                edges.push(Edge{source:rpc.adapter.id.clone(),target:to.clone(),kind:"registered_implementation".into(),line:Some(rpc.adapter.start_line),column:Some(rpc.adapter.start_column),provenance:"heuristic".into(),
                    metadata:serde_json::json!({"synthesizedBy":"go-grpc-registration","registeredAt":format!("{reg_path}:{}",site.line),"registrationColumn":site.col,"service":service.name,"rpc":rpc.name,"implementationPackage":impl_pkg,"contractPackage":contract_pkg,"dispatch":"registered-unary-implementation","meaning":"possible target for this explicit registration; the generated fallback does not call it"}),..Default::default()});
            }
            if edges.len() == service.entries.len() {
                out.entry(srcpath.into()).or_default().extend(edges);
            }
        }
        out
    }
}
