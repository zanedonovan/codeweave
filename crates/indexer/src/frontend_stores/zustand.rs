//! Source-qualified navigation of ordinary Zustand 4 store actions.
//! Never execute a workspace store or resolve an action by its bare name.
mod scope;
mod syntax;
use super::{consts, kids, origin, point, txt, Module, Modules, Paths};
use crate::es_modules::Binding;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use syntax as syn;
use tree_sitter::Node;
const BASIS: &str = "zustand-declared-action";
#[derive(Default)]
pub(super) struct State {
    stores: Map<String, Vec<Store>>,
    consumers: Map<String, Vec<Consumer>>,
    unsafe_imports: Map<String, Vec<Binding>>,
    managed: Map<String, Set<usize>>,
    managed_imports: Map<String, Vec<(usize, Binding)>>,
    opaque_sources: Map<String, Set<String>>,
    scopes: Map<String, String>,
}
struct Action {
    id: String,
    arity: usize,
}
struct Site {
    caller: String,
    key: String,
    line: u32,
    col: u32,
    argc: usize,
}
struct Store {
    name: String,
    safe: bool,
    actions: Map<String, Action>,
    local: Vec<Site>,
}
struct Consumer {
    binding: Binding,
    site: Site,
}
fn import_map(m: &Module) -> Map<String, Binding> {
    m.declared_imports()
        .filter_map(|(name, _)| {
            m.binding(name, true)
                .filter(|b| relative(&b.module) && b.name != "default" && b.name != "*")
                .map(|b| (name.to_owned(), b))
        })
        .collect()
}
fn relative(s: &str) -> bool {
    s.starts_with("./") || s.starts_with("../")
}
fn possible_imports(m: &Module) -> Map<String, Binding> {
    m.declared_imports()
        .filter_map(|(name, _)| {
            m.binding(name, false)
                .filter(|b| relative(&b.module) && b.name != "default" && b.name != "*")
                .map(|b| (name.to_owned(), b))
        })
        .collect()
}
fn loose_member<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(Node<'t>, &'s str)> {
    (n.kind() == "member_expression").then_some((
        n.child_by_field_name("object")?,
        syn::field(n, "property", s)?,
    ))
}
fn loose_store<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    if n.kind() != "call_expression" {
        return None;
    }
    let (o, "getState") = loose_member(n.child_by_field_name("function")?, s)? else {
        return None;
    };
    (o.kind() == "identifier").then_some(syn::id(o, s)?)
}
fn loose_get<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    if n.kind() != "call_expression" {
        return None;
    }
    let f = n.child_by_field_name("function")?;
    (f.kind() == "identifier").then_some(syn::id(f, s)?)
}
fn terminal<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(Node<'t>, &'s str)> {
    if n.kind() != "call_expression" {
        return None;
    }
    loose_member(n.child_by_field_name("function")?, s)
}
fn edge(site: &Site, action: &Action) -> Edge {
    Edge {
        source: site.caller.clone(),
        target: action.id.clone(),
        kind: "calls".into(),
        line: Some(site.line),
        column: Some(site.col),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"basis":BASIS,"synthesizedBy":"zustand-actions","dispatch":"possible-virtual","runtimeVerified":false}),
    }
}
fn inside(n: Node, container: Node) -> bool {
    container.start_byte() <= n.start_byte() && n.end_byte() <= container.end_byte()
}
fn reserved(key: &str) -> bool {
    matches!(key, "__proto__" | "constructor" | "prototype")
}
fn value_use(n: Node) -> bool {
    matches!(n.kind(), "identifier" | "shorthand_property_identifier")
}
fn setter_safe(n: Node, s: &str, actions: &Set<&str>) -> bool {
    let Some(p) = n.parent() else {
        return false;
    };
    if p.child_by_field_name("function") != Some(n) || syn::ordinary_call(p) != Some(1) {
        return false;
    }
    let Some(arg) = p
        .child_by_field_name("arguments")
        .and_then(|a| kids(a).next())
    else {
        return false;
    };
    arg.kind() == "object"
        && kids(arg).all(|p| {
            p.kind() == "pair"
                && syn::field(p, "key", s).is_some_and(|k| !actions.contains(k) && !reserved(k))
        })
}
fn getter_safe(n: Node, s: &str, actions: &Set<&str>) -> bool {
    let Some(c) = n.parent() else {
        return false;
    };
    if c.child_by_field_name("function") != Some(n) || syn::ordinary_call(c) != Some(0) {
        return false;
    }
    let Some(m) = c.parent() else {
        return false;
    };
    let Some((o, key)) = syn::member(m, s) else {
        return false;
    };
    if o != c || reserved(key) {
        return false;
    }
    let Some(p) = m.parent() else {
        return false;
    };
    if actions.contains(key) {
        return p.kind() == "call_expression" && p.child_by_field_name("function") == Some(m);
    };
    !matches!(
        p.kind(),
        "assignment_expression"
            | "augmented_assignment_expression"
            | "update_expression"
            | "unary_expression"
    )
}
fn creator_stable(root: Node, create: &str, s: &str) -> bool {
    syn::walk(root)
        .filter(|n| value_use(*n) && txt(*n, s) == create)
        .all(|n| {
            syn::in_import(n)
                || n.parent().is_some_and(|p| {
                    p.kind() == "call_expression" && p.child_by_field_name("function") == Some(n)
                })
        })
}
fn provider(
    f: &GraphFile,
    src: &str,
    root: Node,
    module: &Module,
    d: Node,
    managed: &mut Set<usize>,
    opaque: bool,
) -> Option<Store> {
    let name = syn::field(d, "name", src)?;
    if !module.exports_own_name(name) {
        return None;
    }
    let c = d.child_by_field_name("value")?;
    if c.kind() != "call_expression" {
        return None;
    }
    let create = syn::field(c, "function", src)?;
    if !origin(module, create, "zustand", "create") {
        return None;
    }
    let mut st = Store {
        name: name.into(),
        safe: false,
        actions: Map::new(),
        local: vec![],
    };
    let args: Vec<_> = kids(c.child_by_field_name("arguments")?).collect();
    let [init] = args.as_slice() else {
        return Some(st);
    };
    if !matches!(init.kind(), "arrow_function" | "function_expression") {
        return Some(st);
    }
    let Some(params) = syn::params(*init, src) else {
        return Some(st);
    };
    let (set, get) = match params.as_slice() {
        [a] => (*a, None),
        [a, b] => (*a, Some(*b)),
        _ => return Some(st),
    };
    // Exact managed syntactic terminal sites remain withheld if a later source
    // proof fails (computed/spread, shadow, manifest, compiler-owned target).
    if let Some(get) = get {
        for n in syn::walk(*init) {
            if let Some((inner, key)) = terminal(n, src) {
                if loose_get(inner, src) == Some(get) {
                    if let Some(ix) = syn::raw(f, n, key, src, None) {
                        managed.insert(ix);
                    }
                }
            }
        }
    }
    if opaque
        || !creator_stable(root, create, src)
        || syn::token(c, "?.")
        || syn::token(c, "optional_chain")
    {
        return Some(st);
    }
    // This first profile never exports an escaping or deliberately changed local
    // store through an unproved alias in the declaring module.
    let bind = d.child_by_field_name("name")?;
    if syn::walk(root).any(|n| value_use(n) && txt(n, src) == name && n != bind) {
        return Some(st);
    }
    let Some(obj) = syn::object(*init) else {
        return Some(st);
    };
    let mut keys = Set::new();
    let mut handlers = vec![];
    for p in kids(obj) {
        let Some(k) = syn::field(
            p,
            if p.kind() == "method_definition" {
                "name"
            } else {
                "key"
            },
            src,
        ) else {
            return Some(st);
        };
        if reserved(k) || !keys.insert(k) {
            return Some(st);
        }
        if let Some(fun) = syn::function(p) {
            handlers.push((k, fun));
        } else if p.kind() != "pair"
            || p.child_by_field_name("value")
                .is_none_or(|v| !syn::primitive_value(v))
        {
            return Some(st);
        }
    }
    let action_keys: Set<_> = handlers.iter().map(|(k, _)| *k).collect();
    for (key, fun) in &handlers {
        if let (Some(ps), Some(symbol)) = (syn::params(*fun, src), syn::anchor(f, *fun, key, src)) {
            st.actions.insert(
                (*key).into(),
                Action {
                    id: symbol.id.clone(),
                    arity: ps.len(),
                },
            );
        }
    }
    // State setters may update ordinary non-action fields; unsupported captures,
    // replacement or explicit changes to action keys poison this store.
    let param_node = init
        .child_by_field_name("parameters")
        .or_else(|| init.child_by_field_name("parameter"))?;
    if syn::walk(*init).any(|n| {
        value_use(n)
            && (txt(n, src) == set || get == Some(txt(n, src)))
            && !inside(n, param_node)
            && !handlers.iter().any(|(_, fun)| inside(n, *fun))
    }) {
        return Some(st);
    }
    for (key, fun) in handlers {
        let get_shadow = get.is_some_and(|g| syn::shadows(fun, g, src, None));
        if get_shadow && !get.is_some_and(|g| syn::direct_local_shadow(fun, g, src)) {
            return Some(st);
        }
        if syn::shadows(fun, set, src, None) {
            return Some(st);
        }
        for n in syn::walk(fun).filter(|n| value_use(*n)) {
            let v = txt(n, src);
            if (v == set && !setter_safe(n, src, &action_keys))
                || (!get_shadow && get == Some(v) && !getter_safe(n, src, &action_keys))
            {
                return Some(st);
            }
        }
        if get_shadow {
            continue;
        }
        let Some(get) = get else {
            continue;
        };
        let Some(owner) = st.actions.get(key) else {
            continue;
        };
        for n in syn::walk(fun) {
            if syn::ancestor_callable(n) != Some(fun) {
                continue;
            }
            let Some((inner, key)) = terminal(n, src) else {
                continue;
            };
            if syn::local_get(inner, src) != Some(get) {
                continue;
            }
            let Some(argc) = syn::ordinary_call(n) else {
                continue;
            };
            if syn::member(n.child_by_field_name("function")?, src).is_none() {
                continue;
            }
            if syn::raw(f, n, key, src, Some(&owner.id)).is_some() {
                let (line, col) = point(n, src, false);
                st.local.push(Site {
                    caller: owner.id.clone(),
                    key: key.into(),
                    line,
                    col,
                    argc,
                });
            }
        }
    }
    st.safe = true;
    Some(st)
}
/// Observe imported store writes/escape even in a different admitted consumer.
/// Only the exact source-imported value matters to a candidate, not its spelling.
fn safe_store_use(n: Node, s: &str) -> bool {
    if syn::in_import(n) {
        return true;
    }
    let Some(m) = n.parent() else {
        return false;
    };
    let Some((o, "getState")) = loose_member(m, s) else {
        return false;
    };
    if o != n {
        return false;
    }
    let Some(c) = m.parent() else {
        return false;
    };
    if c.kind() != "call_expression" || c.child_by_field_name("function") != Some(m) {
        return false;
    }
    let Some(p) = c.parent() else {
        return false;
    };
    if p.kind() == "variable_declarator" && p.child_by_field_name("value") == Some(c) {
        return p
            .child_by_field_name("name")
            .is_some_and(|x| x.kind() == "object_pattern");
    }
    if p.kind() == "member_expression" && p.child_by_field_name("object") == Some(c) {
        return p.parent().is_some_and(|q| {
            q.kind() == "call_expression" && q.child_by_field_name("function") == Some(p)
        });
    }
    false
}
fn proposal(
    f: &GraphFile,
    src: &str,
    call: Node,
    raw_name: &str,
    key: &str,
    binding: &Binding,
    caller: &str,
    managed: &mut Vec<(usize, Binding)>,
    out: &mut Vec<Consumer>,
    eligible: bool,
) {
    let Some(ix) = syn::raw(f, call, raw_name, src, Some(caller)) else {
        return;
    };
    managed.push((ix, binding.clone()));
    if eligible && !binding.type_only {
        if let Some(argc) = syn::ordinary_call(call) {
            let (line, col) = point(call, src, false);
            out.push(Consumer {
                binding: binding.clone(),
                site: Site {
                    caller: caller.into(),
                    key: key.into(),
                    line,
                    col,
                    argc,
                },
            });
        }
    }
}
fn destructured<'t, 's>(n: Node<'t>, s: &'s str) -> Option<Vec<(&'s str, &'s str, Node<'t>)>> {
    if n.kind() != "object_pattern" {
        return None;
    }
    let mut out = vec![];
    let mut aliases = Set::new();
    let mut keys = Set::new();
    for c in kids(n) {
        let (key, alias, leaf) = match c.kind() {
            "shorthand_property_identifier_pattern" => {
                let v = syn::id(c, s)?;
                (v, v, c)
            }
            "pair_pattern" => {
                let k = syn::field(c, "key", s)?;
                let v = c.child_by_field_name("value")?;
                if v.kind() != "identifier" {
                    return None;
                }
                (k, syn::id(v, s)?, v)
            }
            _ => return None,
        };
        if !aliases.insert(alias) || !keys.insert(key) {
            return None;
        }
        out.push((key, alias, leaf));
    }
    (!out.is_empty()).then_some(out)
}
fn consumer(
    f: &GraphFile,
    src: &str,
    root: Node,
    possible: &Map<String, Binding>,
    managed: &mut Vec<(usize, Binding)>,
    out: &mut Vec<Consumer>,
    opaque: bool,
) {
    // This bounded profile joins direct calls within named, ordinary top-level
    // functions. Nested callback/inner lexical owner is never collapsed to them.
    for fun in kids(root)
        .filter_map(|x| {
            if x.kind() == "export_statement" {
                x.child_by_field_name("declaration")
            } else {
                Some(x)
            }
        })
        .filter(|x| x.kind() == "function_declaration")
    {
        let Some(name) = syn::field(fun, "name", src) else {
            continue;
        };
        let Some(owner) = syn::anchor(f, fun, name, src) else {
            continue;
        };
        let Some(body) = fun.child_by_field_name("body") else {
            continue;
        };
        for n in syn::walk(body) {
            if syn::ancestor_callable(n) != Some(fun) {
                continue;
            }
            let Some((inner, key)) = terminal(n, src) else {
                continue;
            };
            let Some(local) = loose_store(inner, src).filter(|n| possible.contains_key(*n)) else {
                continue;
            };
            let Some(b) = possible.get(local) else {
                continue;
            };
            let eligible = !opaque
                && !syn::shadows(fun, local, src, None)
                && syn::store_get(inner, src) == Some(local)
                && n.child_by_field_name("function")
                    .and_then(|p| syn::member(p, src))
                    .is_some();
            proposal(f, src, n, key, key, b, &owner.id, managed, out, eligible);
        }
        for decl in kids(body)
            .filter(|p| matches!(p.kind(), "lexical_declaration" | "variable_declaration"))
            .flat_map(kids)
            .filter(|d| d.kind() == "variable_declarator")
        {
            let Some(value) = decl.child_by_field_name("value") else {
                continue;
            };
            let Some(local) = loose_store(value, src).filter(|l| possible.contains_key(*l)) else {
                continue;
            };
            let Some(pattern) = decl.child_by_field_name("name") else {
                continue;
            };
            let Some(properties) = destructured(pattern, src) else {
                continue;
            };
            for (key, alias, leaf) in properties {
                let stable = syn::walk(fun)
                    .filter(|n| value_use(*n) && txt(*n, src) == alias)
                    .all(|n| {
                        n == leaf
                            || n.parent().is_some_and(|p| {
                                p.kind() == "call_expression"
                                    && p.child_by_field_name("function") == Some(n)
                                    && syn::ancestor_callable(p) == Some(fun)
                                    && p.start_byte() > decl.end_byte()
                            })
                    });
                let eligible = !opaque
                    && syn::const_decl(decl)
                    && syn::store_get(value, src) == Some(local)
                    && !syn::shadows(fun, local, src, None)
                    && !syn::shadows(fun, alias, src, Some(leaf))
                    && stable;
                for call in syn::walk(body).filter(|n| {
                    n.kind() == "call_expression"
                        && syn::ancestor_callable(*n) == Some(fun)
                        && syn::field(*n, "function", src) == Some(alias)
                        && n.start_byte() > decl.end_byte()
                }) {
                    if let Some(b) = possible.get(local) {
                        proposal(
                            f, src, call, alias, key, b, &owner.id, managed, out, eligible,
                        );
                    }
                }
            }
        }
    }
}
impl State {
    pub(super) fn relevant(src: &str, m: &Module) -> bool {
        src.contains("zustand")
            || src.contains("getState")
            || (src.contains("export") && src.contains("from"))
            || m.declared_imports().any(|(_, b)| relative(&b.module))
    }
    pub(super) fn opaque_file(&mut self, f: &GraphFile, m: &Module) {
        let b = import_map(m).into_values().collect::<Vec<_>>();
        if !b.is_empty() {
            self.unsafe_imports.insert(f.path.clone(), b);
        }
        let opaque: Set<_> = m
            .declared_imports()
            .filter(|(_, b)| !b.type_only && relative(&b.module) && b.name == "*")
            .map(|(_, b)| b.module.clone())
            .collect();
        if !opaque.is_empty() {
            self.opaque_sources.insert(f.path.clone(), opaque);
        }
    }
    pub(super) fn scan(&mut self, f: &GraphFile, src: &str, root: Node, module: &Module) {
        // The small repeated lexical certificates below are intentionally
        // bounded per source unit; an over-budget import still participates as
        // a potential escape, rather than silently truncating the census.
        const MAX_NODES: usize = 8192;
        const MAX_CANDIDATES: usize = 64;
        if f.nodes.len() > MAX_NODES
            || f.references.len() > MAX_NODES
            || syn::walk(root).take(MAX_NODES + 1).count() > MAX_NODES
            || syn::walk(root)
                .filter(|n| {
                    matches!(
                        n.kind(),
                        "function_declaration"
                            | "variable_declarator"
                            | "pair_pattern"
                            | "shorthand_property_identifier_pattern"
                    )
                })
                .take(MAX_CANDIDATES + 1)
                .count()
                > MAX_CANDIDATES
        {
            self.opaque_file(f, module);
            return;
        }
        let opaque = syn::opaque(root, src);
        let mut managed = Set::new();
        let mut stores = vec![];
        for d in consts(root) {
            if let Some(s) = provider(f, src, root, module, d, &mut managed, opaque) {
                stores.push(s);
            }
        }
        if !stores.is_empty() {
            self.stores.insert(f.path.clone(), stores);
        }
        let bindings = import_map(module);
        let possible = possible_imports(module);
        let mut bad = Set::new();
        if opaque {
            bad.extend(bindings.keys().cloned());
        } else {
            for n in syn::walk(root).filter(|n| value_use(*n)) {
                let name = txt(n, src);
                if bindings.contains_key(name) && !safe_store_use(n, src) {
                    bad.insert(name.to_owned());
                }
            }
        }
        let unsafe_imports: Vec<_> = bad
            .into_iter()
            .filter_map(|n| bindings.get(&n).cloned())
            .collect();
        let mut opaque_sources: Set<String> = module
            .declared_imports()
            .filter(|(_, b)| !b.type_only && relative(&b.module) && b.name == "*")
            .map(|(_, b)| b.module.clone())
            .collect();
        // Direct remote re-exports and namespace imports may hide mutation
        // through a different module binding. No candidate survives these paths.
        for n in kids(root).filter(|n| n.kind() == "export_statement") {
            if let Some(spelling) = n
                .child_by_field_name("source")
                .and_then(|n| super::string(n, src))
            {
                if relative(spelling) {
                    opaque_sources.insert(spelling.to_owned());
                }
            }
        }
        if !opaque_sources.is_empty() {
            self.opaque_sources.insert(f.path.clone(), opaque_sources);
        }
        if !unsafe_imports.is_empty() {
            self.unsafe_imports.insert(f.path.clone(), unsafe_imports);
        }
        let mut consumers = vec![];
        let mut managed_imports = vec![];
        consumer(
            f,
            src,
            root,
            &possible,
            &mut managed_imports,
            &mut consumers,
            opaque,
        );
        if !consumers.is_empty() {
            self.consumers.insert(f.path.clone(), consumers);
        }
        if !managed.is_empty() {
            self.managed.insert(f.path.clone(), managed);
        }
        if !managed_imports.is_empty() {
            self.managed_imports.insert(f.path.clone(), managed_imports);
        }
    }
    fn target(
        &self,
        from: &str,
        b: &Binding,
        modules: &Modules,
        paths: &Paths,
    ) -> Option<(String, String)> {
        let p = paths.module(from, &b.module)?;
        if !modules.0.get(&p)?.exports_own_name(&b.name)
            || !self.stores.get(&p)?.iter().any(|st| st.name == b.name)
        {
            return None;
        }
        Some((p, b.name.clone()))
    }
    pub(super) fn managed(&self, modules: &Modules, paths: &Paths) -> Map<String, Set<usize>> {
        let mut out = self.managed.clone();
        for (from, uses) in &self.managed_imports {
            for (ix, b) in uses {
                if self.target(from, b, modules, paths).is_some() {
                    out.entry(from.clone()).or_default().insert(*ix);
                }
            }
        }
        out
    }
    pub(super) fn project_scopes(
        &mut self,
        dir: &cap_std::fs::Dir,
    ) -> anyhow::Result<Map<String, String>> {
        let paths = self
            .stores
            .keys()
            .chain(self.consumers.keys())
            .map(String::as_str)
            .collect::<Set<_>>();
        self.scopes = scope::scopes(dir, paths.into_iter())?;
        Ok(self.scopes.clone())
    }
    pub(super) fn apply(
        self,
        covered: &Set<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> Map<String, Vec<Edge>> {
        let resolve = |from: &str, b: &Binding| self.target(from, b, modules, paths);
        let mut poison = Set::new();
        for (from, bs) in &self.unsafe_imports {
            for b in bs {
                if let Some(key) = resolve(from, b) {
                    poison.insert(key);
                }
            }
        }
        let opaque_paths: Set<String> = self
            .opaque_sources
            .iter()
            .flat_map(|(from, specs)| specs.iter().filter_map(|s| paths.module(from, s)))
            .collect();
        let store = |path: &str, name: &str| {
            if covered.contains(path)
                || opaque_paths.contains(path)
                || poison.contains(&(path.to_owned(), name.to_owned()))
            {
                return None;
            }
            let mut found = self.stores.get(path)?.iter().filter(|s| s.name == name);
            let st = found.next()?;
            (found.next().is_none() && st.safe).then_some(st)
        };
        let mut out: Map<String, Vec<Edge>> = Map::new();
        for (path, stores) in &self.stores {
            if !self.scopes.contains_key(path) {
                continue;
            }
            for s in stores {
                let Some(st) = store(path, &s.name) else {
                    continue;
                };
                for site in &st.local {
                    if let Some(action) = st.actions.get(&site.key).filter(|a| a.arity == site.argc)
                    {
                        out.entry(path.clone())
                            .or_default()
                            .push(edge(site, action));
                    }
                }
            }
        }
        for (from, calls) in &self.consumers {
            if covered.contains(from.as_str()) {
                continue;
            }
            let Some(owner) = self.scopes.get(from) else {
                continue;
            };
            for c in calls {
                let Some((target, name)) = resolve(from, &c.binding) else {
                    continue;
                };
                if self.scopes.get(&target) != Some(owner) {
                    continue;
                }
                if let Some(a) = store(&target, &name)
                    .and_then(|s| s.actions.get(&c.site.key))
                    .filter(|a| a.arity == c.site.argc)
                {
                    out.entry(from.clone()).or_default().push(edge(&c.site, a));
                }
            }
        }
        out
    }
}
