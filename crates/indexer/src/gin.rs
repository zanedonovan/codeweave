//! Gin route declarations and possible HandlerFunc executions. Never synthesize framework
//! functions absent from the checked-out sources or join unrelated packages by a bare name.
use super::resolution::GoModules;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;
mod syntax;
use syntax::Imports;
const GIN: &str = "github.com/gin-gonic/gin";
#[derive(Default)]
pub(crate) struct Bridge {
    files: BTreeMap<String, File>,
}
#[derive(Default)]
struct File {
    pkg: String,
    imports: Imports,
    markers: BTreeMap<String, Vec<bool>>,
    functions: BTreeMap<String, Vec<Function>>,
    methods: BTreeMap<(String, String), Vec<Option<String>>>,
    drivers: Vec<Option<(String, u32)>>,
    sites: Vec<Site>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Local,
    Canonical,
}
struct Function {
    id: String,
    context: Option<Origin>,
}
struct Site {
    origin: Origin,
    router: String,
    method: String,
    caller: String,
    route: Option<Node>,
    handlers: Vec<Option<(Option<String>, String)>>,
    line: u32,
    col: u32,
}
type Scope = (String, String); // directory + actual package declaration
fn scope(path: &str, pkg: &str) -> Scope {
    (path.rsplit_once('/').map_or("", |x| x.0).into(), pkg.into())
}
fn module_root<'a>(mods: &'a GoModules, dir: &str) -> Option<(&'a String, &'a String)> {
    mods.0
        .iter()
        .filter(|(p, _)| {
            p.is_empty()
                || dir == p.as_str()
                || dir
                    .strip_prefix(p.as_str())
                    .is_some_and(|s| s.starts_with('/'))
        })
        .max_by_key(|(p, _)| p.len())
}
fn module(mods: &GoModules, dir: &str) -> Option<String> {
    let (parent, m) = module_root(mods, dir)?;
    let suffix = dir.strip_prefix(parent)?.trim_start_matches('/');
    Some(if suffix.is_empty() {
        m.clone()
    } else {
        format!("{m}/{suffix}")
    })
}
#[derive(Default)]
struct Package<'a> {
    markers: BTreeMap<&'a str, Vec<bool>>,
    functions: BTreeMap<&'a str, Vec<(&'a str, &'a Function)>>,
    methods: BTreeMap<(String, String), Vec<Option<(&'a str, &'a str)>>>,
    drivers: Vec<Option<(&'a str, &'a str, u32)>>,
}
impl Package<'_> {
    fn unique_marker(&self, k: &str) -> bool {
        self.markers.get(k).is_some_and(|d| d.as_slice() == [true])
    }
    fn gin_core(&self) -> bool {
        matches!(self.drivers.as_slice(), [Some(_)])
            && ["HandlerFunc", "HandlersChain", "Context", "Engine"]
                .iter()
                .all(|k| self.unique_marker(k))
    }
}
impl Bridge {
    pub(crate) fn scan(&mut self, file: &GraphFile, src: &str, root: Ast, pkg: &str) {
        if file.path.ends_with("_test.go") {
            return;
        }
        if let Some(f) = syntax::scan(file, src, root, pkg) {
            self.files.insert(file.path.clone(), f);
        }
    }
    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        mods: &GoModules,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut edges = BTreeMap::<String, Vec<Edge>>::new();
        if self.files.values().all(|f| f.sites.is_empty()) {
            return edges;
        }
        let mut packages = BTreeMap::<Scope, Package>::new();
        let mut paths = BTreeMap::<String, BTreeSet<Scope>>::new();
        for (path, f) in &self.files {
            let key = scope(path, &f.pkg);
            if let Some(module) = module(mods, &key.0) {
                paths.entry(module).or_default().insert(key.clone());
            }
            let p = packages.entry(key).or_default();
            for (k, v) in &f.markers {
                p.markers.entry(k).or_default().extend(v);
            }
            for (k, vs) in &f.functions {
                for v in vs {
                    p.functions.entry(k).or_default().push((path, v));
                }
            }
            for (k, vs) in &f.methods {
                for id in vs {
                    p.methods
                        .entry(k.clone())
                        .or_default()
                        .push(id.as_deref().map(|id| (path.as_str(), id)));
                }
            }
            for d in &f.drivers {
                p.drivers.push(
                    d.as_ref()
                        .map(|(id, line)| (path.as_str(), id.as_str(), *line)),
                );
            }
        }
        let canonical = paths
            .get(GIN)
            .filter(|s| s.len() == 1)
            .and_then(|s| s.first())
            .filter(|s| s.1 == "gin");
        let ix: BTreeMap<_, _> = files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.path.clone(), i))
            .collect();
        let mut emitted = BTreeSet::new();
        for (file, doc) in &self.files {
            if covered.contains(file.as_str()) {
                continue;
            }
            let local = scope(file, &doc.pkg);
            let owner = module_root(mods, &local.0);
            let canonical =
                canonical.filter(|p| owner.is_some() && owner == module_root(mods, &p.0));
            for s in &doc.sites {
                let origin = match s.origin {
                    Origin::Local => {
                        if doc.pkg != "gin" || !packages[&local].gin_core() {
                            continue;
                        }
                        Some(&local)
                    }
                    Origin::Canonical => canonical,
                };
                let core = origin.and_then(|k| packages.get(k));
                let method = core
                    .and_then(|p| p.methods.get(&(s.router.clone(), s.method.clone())))
                    .filter(|v| v.len() == 1)
                    .and_then(|v| v[0]);
                if s.origin == Origin::Local && method.is_none() {
                    continue;
                }
                if let Some((_, id)) = method.filter(|(p, _)| !covered.contains(*p)) {
                    edges.entry(file.clone()).or_default().push(Edge {
                        source: s.caller.clone(),
                        target: id.into(),
                        kind: "calls".into(),
                        line: Some(s.line),
                        column: Some(s.col),
                        provenance: "heuristic".into(),
                        metadata: serde_json::json!({"basis":"gin-typed-registration"}),
                    });
                }
                let route = s.route.as_ref();
                if let Some(r) = route {
                    let i = ix[file];
                    if !files[i].nodes.iter().any(|n| n.id == r.id) {
                        files[i].nodes.push(r.clone());
                    }
                }
                for (idx, handler) in s.handlers.iter().enumerate() {
                    let Some((alias, name)) = handler else {
                        continue;
                    };
                    let target = if let Some(alias) = alias {
                        let Some(import) = doc.imports.get(alias) else {
                            continue;
                        };
                        if !name.chars().next().is_some_and(char::is_uppercase) {
                            continue;
                        }
                        let Some(k) = paths
                            .get(&import.path)
                            .filter(|s| s.len() == 1)
                            .and_then(|s| s.first())
                        else {
                            continue;
                        };
                        // A checkout containing a same-path second module is not go.work/replace/version evidence.
                        if owner.is_none() || owner != module_root(mods, &k.0) {
                            continue;
                        }
                        if !import.explicit && k.1 != *alias {
                            continue;
                        }
                        k
                    } else {
                        &local
                    };
                    let Some(matches) = packages[target]
                        .functions
                        .get(name.as_str())
                        .filter(|v| v.len() == 1)
                    else {
                        continue;
                    };
                    let (path, func) = matches[0];
                    if covered.contains(path) {
                        continue;
                    }
                    let correct_type = match func.context {
                        Some(Origin::Local) => origin == Some(target),
                        Some(Origin::Canonical) => {
                            s.origin == Origin::Canonical || origin.is_some() && origin == canonical
                        }
                        None => false,
                    };
                    if !correct_type {
                        continue;
                    }
                    if idx + 1 == s.handlers.len() {
                        if let Some(r) = route {
                            edges
                                .entry(file.clone())
                                .or_default()
                                .push(crate::web_routes::direct(r, &func.id));
                        }
                    }
                    if let Some(p) = core.filter(|p| p.gin_core()) {
                        let Some((dp, driver, line)) = p.drivers[0] else {
                            continue;
                        };
                        if !covered.contains(dp)
                            && emitted.insert((driver.to_owned(), func.id.clone()))
                        {
                            let metadata = serde_json::json!({
                                "synthesizedBy":"gin-middleware-chain", "via":name,
                                "registeredAt":format!("{file}:{}",s.line),
                                "registrationMethod":s.method,"handlerPosition":idx,
                                "registrationVerified":false
                            });
                            edges.entry(dp.into()).or_default().push(Edge {
                                source: driver.into(),
                                target: func.id.clone(),
                                kind: "calls".into(),
                                line: Some(line),
                                provenance: "heuristic".into(),
                                metadata,
                                ..Default::default()
                            });
                        }
                    }
                }
            }
        }
        edges
    }
}
