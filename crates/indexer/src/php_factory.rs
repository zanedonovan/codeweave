//! Class::factory(literal)->member(literal), in a single directory / namespace.
//! Evidence is a declaration, not proof Composer's runtime loaded that class.
mod callbacks;
mod local;
mod property;
use super::factory_sites::*;
use cg_core::{Edge, GraphFile, Reference};
pub use property::is_php_include_path_ref;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
const BASIS: &str = "php-public-static-self-factory";
type Classes = BTreeMap<String, Vec<Member>>;
struct Member {
    id: String,
    name: String,
    params: Vec<String>,
    factory: bool,
    instance: bool,
}
struct Use {
    caller_class: String,
    target_class: String,
    factory: String,
    member: String,
    args: Vec<String>,
    outer_args: Vec<String>,
    site: Reference,
}
#[derive(Default)]
pub(super) struct Bridge {
    properties: property::Batch,
    callbacks: callbacks::Evidence,
    locals: BTreeMap<String, Vec<(String, Edge)>>,
    definitions: BTreeMap<String, usize>,
    uncertain: BTreeSet<String>,
    by_dir: BTreeMap<(String, String), Classes>,
    uses: BTreeMap<String, (String, Vec<Use>)>,
}
fn key(s: &str) -> String {
    s.to_ascii_lowercase()
}
fn qualified(ns: &str, name: &str) -> String {
    if ns.is_empty() {
        key(name)
    } else {
        format!("{}\\{}", key(ns), key(name))
    }
}
fn args(list: Node) -> Option<Vec<String>> {
    children(list)
        .map(|a| {
            if a.kind() != "argument" || a.child_by_field_name("name").is_some() {
                return None;
            }
            let a = exact_one(children(a))?;
            let t = match a.kind() {
                "string" | "encapsed_string" => "string",
                "array_creation_expression" => "array",
                "integer" => "int",
                _ => return None,
            };
            Some(t.into())
        })
        .collect()
}
fn member(n: Node, s: &str, sites: &Sites) -> Option<Member> {
    let name = key(atom(n, "name", s)?);
    let public = exact_one(children(n).filter(|c| c.kind() == "visibility_modifier"))
        .is_some_and(|k| text(k, s).eq_ignore_ascii_case("public"));
    if !public || n.child_by_field_name("body").is_none() {
        return None;
    }
    let static_ = children(n).any(|c| c.kind() == "static_modifier");
    let params = children(n.child_by_field_name("parameters")?)
        .map(|p| {
            if p.kind() != "simple_parameter"
                || p.child_by_field_name("default_value").is_some()
                || p.child_by_field_name("reference_modifier").is_some()
                || children(p).any(|c| c.kind() == "reference_modifier")
            {
                return None;
            }
            let t = p.child_by_field_name("type")?;
            let k = key(text(t, s));
            (t.kind() == "primitive_type" && matches!(k.as_str(), "int" | "string" | "array"))
                .then_some(k)
        })
        .collect::<Option<_>>()?;
    Some(Member {
        id: sites.id(n, s)?.into(),
        name,
        params,
        factory: static_
            && atom(n, "return_type", s).is_some_and(|k| k.eq_ignore_ascii_case("self")),
        instance: !static_,
    })
}
impl Bridge {
    pub fn property_scopes(
        &mut self,
        root: &cap_std::fs::Dir,
    ) -> anyhow::Result<&BTreeMap<String, String>> {
        self.properties.scopes(root)
    }
    pub fn scan(&mut self, f: &GraphFile, s: &str) {
        if f.language != "php" {
            return;
        }
        self.callbacks.file(f);
        let dir = f.path.rsplit_once('/').map_or("", |x| x.0).to_string();
        let Some(t) = tree("php", s) else {
            self.callbacks.reject();
            self.uncertain.extend(
                f.nodes
                    .iter()
                    .filter(|n| matches!(n.kind.as_str(), "class" | "interface" | "trait" | "enum"))
                    .map(|n| key(&n.name)),
            );
            return;
        };
        let root = t.root_node();
        // Census braced/semicolon namespaces and conditional declarations even
        // when they are not valid factory providers. The raw PHP walker alone
        // need not assign the true namespace for unsupported braced forms.
        let mut current = "";
        let mut queue = Vec::new();
        for n in children(root) {
            if n.kind() == "namespace_definition" {
                let ns = atom(n, "name", s).unwrap_or("");
                if let Some(b) = n.child_by_field_name("body") {
                    queue.push((b, ns))
                } else {
                    current = ns
                }
            } else {
                queue.push((n, current))
            }
        }
        while let Some((n, ns)) = queue.pop() {
            self.callbacks.observe(n, s);
            if matches!(
                n.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "trait_declaration"
                    | "enum_declaration"
            ) {
                if let Some(v) = atom(n, "name", s) {
                    *self.definitions.entry(qualified(ns, v)).or_default() += 1;
                }
            }
            queue.extend(children(n).map(|c| (c, ns)));
        }
        self.callbacks.scan(f, s, root);
        self.properties.scan(f, s, root);
        let namespaces: Vec<_> = children(root)
            .filter(|n| n.kind() == "namespace_definition")
            .collect();
        let ns = match namespaces.as_slice() {
            [] => "",
            [n] if n.child_by_field_name("body").is_none() => match atom(*n, "name", s) {
                Some(v) => v,
                None => return,
            },
            _ => return,
        };
        if children(root).any(|n| n.kind() == "namespace_use_declaration") {
            return;
        } // No fallback through unknown/imported aliases.
        let sites = Sites::new(f, s);
        self.locals
            .insert(f.path.clone(), local::collect(f, s, root, ns, &sites));
        let mut declarations = Classes::new();
        let mut caller_ids = BTreeMap::new();
        for class in children(root).filter(|n| n.kind() == "class_declaration") {
            if children(class).any(|c| {
                matches!(
                    c.kind(),
                    "base_clause" | "class_interface_clause" | "abstract_modifier"
                )
            }) {
                continue;
            }
            let (Some(id), Some(body)) =
                (atom(class, "name", s), class.child_by_field_name("body"))
            else {
                continue;
            };
            if children(body).any(|n| n.kind() == "use_declaration") {
                continue;
            }
            let fq = qualified(ns, id);
            let mut methods = Vec::new();
            let mut names = BTreeSet::new();
            let mut duplicate = false;
            for m in children(body).filter(|n| n.kind() == "method_declaration") {
                if let Some(name) = atom(m, "name", s) {
                    duplicate |= !names.insert(key(name))
                }
                if let Some(id) = sites.id(m, s) {
                    caller_ids.insert(id, (m.id(), fq.clone()));
                }
                if let Some(m) = member(m, s, &sites) {
                    methods.push(m)
                }
            }
            if !duplicate {
                declarations.insert(fq, methods);
            }
        }
        let mut uses = vec![];
        sites.chains(f, s, root, "member_call_expression", |n, r| {
            let result = (|| {
                let (caller, class) = caller_ids.get(r.from_node_id.as_str())?;
                if method(n, "method_declaration")?.id() != *caller {
                    return None;
                }
                let inner = n.child_by_field_name("object")?;
                let receiver = inner.child_by_field_name("scope")?;
                let inner_name = inner.child_by_field_name("name")?;
                let outer = n.child_by_field_name("name")?;
                if inner.kind() != "scoped_call_expression"
                    || [receiver, inner_name, outer]
                        .iter()
                        .any(|a| a.kind() != "name")
                {
                    return None;
                }
                let (owner, fac, member) = (text(receiver, s), text(inner_name, s), text(outer, s));
                if r.reference_name != format!("{owner}::{fac}().{member}")
                    || matches!(key(owner).as_str(), "static" | "parent" | "self")
                {
                    return None;
                }
                Some(Use {
                    caller_class: class.clone(),
                    target_class: qualified(ns, owner),
                    factory: key(fac),
                    member: key(member),
                    args: args(inner.child_by_field_name("arguments")?)?,
                    outer_args: args(n.child_by_field_name("arguments")?)?,
                    site: r.clone(),
                })
            })();
            if let Some(site) = result {
                uses.push(site)
            }
        });
        self.by_dir
            .insert((dir.clone(), f.path.clone()), declarations);
        self.uses.insert(f.path.clone(), (dir, uses));
    }
    pub fn apply(self, covered: &BTreeSet<&str>, values_enabled: bool) -> BTreeMap<String, Vec<Edge>> {
        let mut in_scope = BTreeMap::new();
        for ((dir, path), defs) in &self.by_dir {
            if covered.contains(path.as_str()) {
                continue;
            }
            for (k, v) in defs {
                if self.definitions.get(k) == Some(&1)
                    && !self.uncertain.contains(k.rsplit('\\').next().unwrap_or(k))
                {
                    in_scope.insert((dir, k.as_str()), v);
                }
            }
        }
        let mut out = self
            .properties
            .apply(covered, &self.definitions, &self.uncertain);
        self.callbacks.apply(covered, values_enabled, &mut out);
        for (path, xs) in self.locals {
            if covered.contains(path.as_str()) {
                continue;
            }
            for (fq, e) in xs {
                if self.definitions.get(&fq) == Some(&1)
                    && !self
                        .uncertain
                        .contains(fq.rsplit('\\').next().unwrap_or(&fq))
                {
                    out.entry(path.clone()).or_default().push(e);
                }
            }
        }
        for (path, (dir, sites)) in &self.uses {
            if covered.contains(path.as_str()) {
                continue;
            }
            for u in sites {
                if self.definitions.get(&u.caller_class) != Some(&1)
                    || self.uncertain.contains(
                        u.caller_class
                            .rsplit('\\')
                            .next()
                            .unwrap_or(&u.caller_class),
                    )
                {
                    continue;
                }
                let Some(ms) = in_scope.get(&(dir, u.target_class.as_str())) else {
                    continue;
                };
                let f = ms
                    .iter()
                    .find(|m| m.name == u.factory && m.factory && m.params == u.args);
                let m = ms
                    .iter()
                    .find(|m| m.name == u.member && m.instance && m.params == u.outer_args);
                if let (Some(_), Some(m)) = (f, m) {
                    out.entry(path.clone())
                        .or_default()
                        .push(edge(&u.site, &m.id, BASIS));
                }
            }
        }
        out
    }
}
