//! Static Laravel event candidates; not a claim that the service container registered a listener.
use cg_core::{Edge, GraphFile};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod php;
#[derive(Default)]
pub(crate) struct Bridge {
    projects: BTreeMap<String, Project>,
    manifests: BTreeMap<String, bool>,
    helpers: Vec<(String, String)>,
}
#[derive(Default)]
struct Project {
    definitions: BTreeMap<String, usize>,
    nonconstructible: BTreeSet<String>,
    publishers: Vec<Publish>,
    handlers: BTreeMap<String, Vec<Handler>>,
    maps: Vec<Registration>,
}
#[derive(Clone)]
struct Member {
    owner: String,
    id: String,
    path: String,
}
struct Publish {
    member: Member,
    event: String,
    namespace: String,
    global: bool,
    line: u32,
    col: u32,
}
struct Handler {
    member: Member,
    auto: bool,
    types: BTreeSet<String>,
    untyped: bool,
}
struct Registration {
    owner: String,
    file: String,
    event: String,
    listener: String,
}
fn key(s: &str) -> String {
    s.to_ascii_lowercase()
}
fn app(path: &str) -> Option<(&str, &str)> {
    if let Some(tail) = path.strip_prefix("app/") {
        return Some(("", tail));
    }
    path.rsplit_once("/app/")
}
fn under(path: &str, root: &str) -> bool {
    root.is_empty() || path.strip_prefix(root).is_some_and(|s| s.starts_with('/'))
}
impl Bridge {
    pub(crate) fn scan(&mut self, file: &GraphFile, src: &str) {
        if file.language != "php" {
            return;
        }
        for n in &file.nodes {
            if n.kind == "function" && n.name.eq_ignore_ascii_case("event") {
                let ns = n.qualified_name.rsplit_once("::").map_or("", |v| v.0);
                self.helpers.push((file.path.clone(), key(ns)));
            }
        }
        let Some((root, rel)) = app(&file.path) else {
            return;
        };
        let pr = self.projects.entry(root.into()).or_default();
        for n in &file.nodes {
            if matches!(n.kind.as_str(), "class" | "interface" | "trait" | "enum") {
                if let Some((ns, cls)) = n.qualified_name.split_once("::") {
                    if php::valid(ns) && crate::resolution::ident(cls) {
                        *pr.definitions
                            .entry(key(&format!("{ns}\\{cls}")))
                            .or_default() += 1;
                    }
                }
            }
        }
        php::scan(pr, file, rel, src);
    }
    /// Ancestor candidates originate exclusively in root-confined PHP file names. A present
    /// unreadable/non-regular manifest must not be interpreted as positive framework evidence.
    pub(crate) fn read_manifests(&mut self, dir: &cap_std::fs::Dir) -> anyhow::Result<Vec<u8>> {
        use std::{
            io::ErrorKind,
            path::{Path, PathBuf},
        };
        const LIMIT: u64 = 1024 * 1024;
        let mut observed = BTreeMap::<PathBuf, Option<bool>>::new();
        for root in self.projects.keys() {
            for ancestor in Path::new(root).ancestors() {
                let name = ancestor.join("composer.json");
                let state = if let Some(v) = observed.get(&name) {
                    *v
                } else {
                    let v = match dir.symlink_metadata(&name) {
                        Err(e) if e.kind() == ErrorKind::NotFound => None,
                        Err(e) => return Err(e.into()),
                        Ok(m) if !m.is_file() || m.len() > LIMIT => Some(false),
                        Ok(_) => Some(
                            serde_json::from_slice::<Value>(&crate::corpus::read(
                                dir, &name, LIMIT,
                            )?)
                            .ok()
                            .is_some_and(|c| {
                                c["require"]["laravel/framework"]
                                    .as_str()
                                    .is_some_and(|s| !s.trim().is_empty())
                            }),
                        ),
                    };
                    observed.insert(name, v);
                    v
                };
                if let Some(ok) = state {
                    self.manifests.insert(root.clone(), ok);
                    break;
                }
            }
        }
        Ok(serde_json::to_vec(&self.manifests)?)
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (root, p) in self.projects {
            let count = |id: &str| p.definitions.get(id).copied().unwrap_or(0);
            // Validate actual bindings before using a provider map as evidence of a framework.
            let applicable: Vec<_> = p
                .maps
                .iter()
                .filter_map(|r| {
                    if count(&r.owner) != 1
                        || count(&r.listener) != 1
                        || count(&r.event) > 1
                        || p.nonconstructible.contains(&r.event)
                        || covered.contains(r.file.as_str())
                    {
                        return None;
                    }
                    let [h] = p.handlers.get(&r.listener)?.as_slice() else {
                        return None;
                    };
                    if covered.contains(h.member.path.as_str())
                        || (!h.untyped && !h.types.contains(&r.event))
                    {
                        return None;
                    }
                    Some((r, h))
                })
                .collect();
            // The upstream fixture has no composer.json; keep this weaker basis visible.
            let evidence = match self.manifests.get(&root) {
                Some(true) => "composer:laravel/framework",
                Some(false) => continue,
                None if !applicable.is_empty() => {
                    "conventional provider map (composer not observed)"
                }
                None => continue,
            };
            let mut by_event = BTreeMap::<&str, BTreeMap<&str, (&Handler, &str)>>::new();
            for (ident, hs) in &p.handlers {
                if count(ident) != 1 || hs.len() != 1 {
                    continue;
                }
                let h = &hs[0];
                if h.auto && !covered.contains(h.member.path.as_str()) {
                    for t in &h.types {
                        by_event
                            .entry(t)
                            .or_default()
                            .insert(&h.member.id, (h, "typed listener"));
                    }
                }
            }
            for (r, h) in applicable {
                by_event
                    .entry(&r.event)
                    .or_default()
                    .insert(&h.member.id, (h, "provider map"));
            }
            let mut seen = BTreeSet::new();
            let mut sources = p.publishers;
            sources.sort_by(|a, b| {
                (&a.member.path, a.line, a.col).cmp(&(&b.member.path, b.line, b.col))
            });
            let shadowed: BTreeSet<_> = self
                .helpers
                .iter()
                .filter(|(file, _)| under(file, &root))
                .map(|(_, ns)| ns.as_str())
                .collect();
            for s in sources {
                let event = key(&s.event);
                if count(&s.member.owner) != 1
                    || count(&event) > 1
                    || p.nonconstructible.contains(&event)
                    || covered.contains(s.member.path.as_str())
                    || shadowed.contains("")
                    || (!s.global && shadowed.contains(s.namespace.as_str()))
                {
                    continue;
                }
                let Some(handlers) = by_event.get(event.as_str()).filter(|hs| hs.len() <= 64)
                else {
                    continue;
                };
                for (h, registration) in handlers.values() {
                    if h.member.id == s.member.id
                        || !seen.insert((s.member.id.clone(), h.member.id.clone(), event.clone()))
                    {
                        continue;
                    }
                    let at = format!("{}:{}", s.member.path, s.line);
                    out.entry(s.member.path.clone()).or_default().push(Edge{source:s.member.id.clone(),target:h.member.id.clone(),kind:"calls".into(),line:Some(s.line),column:Some(s.col),provenance:"heuristic".into(),
                    metadata:json!({"synthesizedBy":"laravel-event","via":s.event.rsplit('\\').next(),"eventType":s.event,"definitionInScope":count(&event)==1,"frameworkEvidence":evidence,"listenerEvidence":registration,"registeredAt":at,"dispatchAt":at})});
                }
            }
        }
        out
    }
}
