//! Concrete Drupal YAML→PHP declaration navigation. No class loading or callbacks.
use crate::factory_sites::{atom, children, text, tree, Sites};
use crate::route_candidates::{
    drupal::{handler, identifier},
    probe_declaration,
};
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
const BASIS: &str = "drupal-declared-controller";
#[derive(Default)]
pub(crate) struct Bridge {
    routes: Vec<(String, String, String, u32, u32)>,
    classes: BTreeMap<String, Vec<String>>,
    members: BTreeMap<(String, String, String), String>,
    uncertain: BTreeSet<String>,
    roots: BTreeMap<String, Option<String>>,
}
#[derive(Deserialize)]
struct CoreDeps {
    #[serde(rename = "drupal/core")]
    core: Option<String>,
    #[serde(rename = "drupal/core-recommended")]
    recommended: Option<String>,
}
#[derive(Deserialize)]
struct Composer {
    require: Option<CoreDeps>,
    autoload: Option<Value>,
    #[serde(rename = "autoload-dev")]
    dev: Option<Value>,
    repositories: Option<Value>,
    provide: Option<Value>,
    replace: Option<Value>,
}
fn project(bytes: &[u8]) -> bool {
    let Ok(c) = serde_json::from_slice::<Composer>(bytes) else {
        return false;
    };
    if [c.autoload, c.dev, c.repositories, c.provide, c.replace]
        .iter()
        .any(Option::is_some)
    {
        return false;
    }
    c.require.is_some_and(|v| {
        let versions: Vec<_> = [v.core, v.recommended].into_iter().flatten().collect();
        !versions.is_empty()
            && versions.iter().all(|s| {
                let v = s.strip_prefix(['^', '~']).unwrap_or(s);
                let mut p = v.split('.');
                let first = p.next().unwrap_or("");
                let rest: Vec<_> = p.collect();
                matches!(first, "8" | "9" | "10" | "11" | "12")
                    && rest.len() <= 2
                    && rest.iter().all(|n| {
                        !n.is_empty()
                            && (n.len() == 1 || !n.starts_with('0'))
                            && n.parse::<u32>().is_ok()
                            && n.bytes().all(|c| c.is_ascii_digit())
                    })
            })
    })
}
fn split_route(path: &str) -> Option<(&str, &str)> {
    let (parent, file) = path.rsplit_once('/')?;
    let name = file.strip_suffix(".routing.yml")?;
    (identifier(name) && parent.rsplit('/').next() == Some(name)).then_some((parent, name))
}
fn kind(n: Node, k: &str) -> bool {
    children(n).any(|x| x.kind() == k)
}
impl Bridge {
    pub(crate) fn scan(&mut self, f: &GraphFile, s: &str) {
        if f.language == "yaml" && split_route(&f.path).is_some() {
            let nodes: BTreeMap<_, _> = f
                .nodes
                .iter()
                .filter(|n| n.kind == "route" && n.metadata["drupalHandlerKind"] == "_controller")
                .map(|n| (n.id.as_str(), n))
                .collect();
            for r in &f.references {
                if nodes.contains_key(r.from_node_id.as_str()) && r.reference_name.contains("::") {
                    self.routes.push((
                        f.path.clone(),
                        r.from_node_id.clone(),
                        r.reference_name.clone(),
                        r.line,
                        r.column,
                    ));
                }
            }
            return;
        }
        if f.language != "php" {
            return;
        }
        let Some(t) = tree("php", s) else {
            self.uncertain.extend(
                f.nodes
                    .iter()
                    .filter(|n| matches!(n.kind.as_str(), "class" | "interface" | "trait" | "enum"))
                    .map(|n| n.name.to_ascii_lowercase()),
            );
            return;
        };
        let sites = Sites::new(f, s);
        let root = t.root_node();
        let mut ns = "";
        let mut q = Vec::new();
        for n in children(root) {
            if n.kind() == "namespace_definition" {
                ns = atom(n, "name", s).unwrap_or("");
                if let Some(b) = n.child_by_field_name("body") {
                    q.push((b, ns, false));
                    ns = ""
                }
            } else {
                q.push((n, ns, true))
            }
        }
        while let Some((n, ns, top)) = q.pop() {
            q.extend(children(n).map(|child| (child, ns, false)));
            if !matches!(
                n.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "trait_declaration"
            ) {
                continue;
            }
            let Some(name) = atom(n, "name", s) else {
                continue;
            };
            if !ns
                .get(..7)
                .is_some_and(|p| p.eq_ignore_ascii_case("Drupal\\"))
            {
                continue;
            }
            let fq = format!("{ns}\\{name}").to_ascii_lowercase();
            self.classes
                .entry(fq.clone())
                .or_default()
                .push(f.path.clone());
            if n.kind() != "class_declaration"
                || !top
                || kind(n, "abstract_modifier")
                || !ns.starts_with("Drupal\\")
            {
                continue;
            }
            let Some(body) = n.child_by_field_name("body") else {
                continue;
            };
            if kind(body, "use_declaration") {
                continue;
            }
            let mut methods = BTreeMap::<String, Vec<_>>::new();
            for m in children(body).filter(|m| m.kind() == "method_declaration") {
                if let Some(name) = atom(m, "name", s) {
                    methods
                        .entry(name.to_ascii_lowercase())
                        .or_default()
                        .push(m);
                }
            }
            for (method, decls) in methods {
                let [m] = decls.as_slice() else { continue };
                if !children(*m)
                    .any(|v| v.kind() == "visibility_modifier" && text(v, s) == "public")
                    || kind(*m, "static_modifier")
                    || kind(*m, "abstract_modifier")
                    || m.child_by_field_name("body").is_none()
                {
                    continue;
                }
                if let Some(id) = sites.id(*m, s) {
                    self.members
                        .insert((f.path.clone(), fq.clone(), method), id.to_owned());
                }
            }
        }
    }
    pub(crate) fn manifests(&mut self, dir: &Dir) -> Result<Vec<u8>> {
        if self.routes.is_empty() {
            return Ok(vec![]);
        }
        let mut cache = BTreeMap::new();
        let paths: BTreeSet<_> = self
            .routes
            .iter()
            .map(|x| x.0.as_str())
            .chain(self.classes.values().flatten().map(String::as_str))
            .collect();
        for path in paths {
            let mut parent = path.rsplit_once('/').map_or("", |x| x.0);
            let owner = loop {
                let ok = if let Some(v) = cache.get(parent) {
                    *v
                } else {
                    let v = probe_declaration(dir, parent, "composer.json", project)?;
                    cache.insert(parent.to_owned(), v);
                    v
                };
                if let Some(v) = ok {
                    break v.then(|| parent.to_owned());
                }
                if parent.is_empty() {
                    break None;
                }
                parent = parent.rsplit_once('/').map_or("", |x| x.0);
            };
            self.roots.insert(path.to_owned(), owner);
        }
        Ok(serde_json::to_vec(&self.roots)?)
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut edges = BTreeMap::<String, Vec<Edge>>::new();
        for (path, id, target, line, col) in self.routes {
            let Some((folder, module)) = split_route(&path) else {
                continue;
            };
            let Some(Some(root)) = self.roots.get(&path) else {
                continue;
            };
            let Some((p, Some(m))) = handler(&target) else {
                continue;
            };
            let Some((owner, rest)) = p.split_once('\\') else {
                continue;
            };
            if owner != module {
                continue;
            }
            let key = format!("Drupal\\{p}").to_ascii_lowercase();
            if self
                .uncertain
                .contains(&rest.rsplit('\\').next().unwrap_or("").to_ascii_lowercase())
            {
                continue;
            }
            let relative = if root.is_empty() {
                folder
            } else if let Some(rel) = folder.strip_prefix(root).and_then(|x| x.strip_prefix('/')) {
                rel
            } else {
                continue;
            };
            let parent = relative.rsplit_once('/').map_or("", |x| x.0);
            if !matches!(
                parent,
                "modules/custom"
                    | "modules/contrib"
                    | "web/modules/custom"
                    | "web/modules/contrib"
                    | "core/modules"
                    | "web/core/modules"
            ) {
                continue;
            }
            let Some(file) = self.classes.get(&key).and_then(|v| {
                crate::factory_sites::exact_one(
                    v.iter()
                        .filter(|p| self.roots.get(*p).and_then(Option::as_ref) == Some(root)),
                )
            }) else {
                continue;
            };
            if self.roots.get(file).and_then(Option::as_ref) != Some(root)
                || file != &format!("{folder}/src/{}.php", rest.replace('\\', "/"))
                || covered.contains(file.as_str())
                || covered.contains(path.as_str())
            {
                continue;
            }
            if let Some(dst) = self
                .members
                .get(&(file.clone(), key, m.to_ascii_lowercase()))
            {
                let metadata = json!({
                    "synthesizedBy": BASIS,
                    "runtimeVerified": false,
                    "evidence": "literal defaults controller, source module, namespace and public declaration"
                });
                edges.entry(path.clone()).or_default().push(Edge {
                    source: id,
                    target: dst.clone(),
                    kind: "references".into(),
                    line: Some(line),
                    column: Some(col),
                    provenance: "synthesized".into(),
                    metadata,
                });
            }
        }
        edges
    }
}
