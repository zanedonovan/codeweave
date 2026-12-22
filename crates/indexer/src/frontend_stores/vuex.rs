//! Namespace spelling comes from the real createStore modules declaration, not
//! a filename. Local context.commit() bindings can separately be proved within
//! an exported module-shaped object without guessing a global store.
use super::*;
mod collections;
use collections::Collections;

type Actions = BTreeMap<(String, String), Vec<String>>;
#[derive(Default)]
struct Registered {
    namespaced: bool,
    actions: Actions,
}
#[derive(Clone)]
struct Imported {
    r: Reference,
}
struct Install {
    root: Registered,
    modules: BTreeMap<String, Imported>,
}
struct Site {
    file: String,
    from: String,
    store: Imported,
    op: String,
    key: String,
    line: u32,
}
#[derive(Default)]
pub(super) struct State {
    units: BTreeMap<(String, String), Registered>,
    stores: BTreeMap<(String, String), Install>,
    sites: Vec<Site>,
    local: BTreeMap<String, Vec<Edge>>,
}
fn import(m: &Module, id: &str) -> Option<Imported> {
    m.binding(id, true)?;
    Some(Imported {
        r: Reference {
            reference_name: id.into(),
            ..Default::default()
        },
    })
}
fn canonical(
    i: &Imported,
    from: &str,
    all: &Modules,
    p: &Paths,
    direct: impl Fn(&str) -> bool,
) -> Option<(String, String)> {
    all.target_with_default(p, from, &i.r, true, direct)
}
fn argv<'s>(call: Node<'_>, src: &'s str) -> Option<&'s str> {
    let args = call.child_by_field_name("arguments")?;
    // A spread is one CST node, but may supply a payload AND {root:true}.
    if kids(args).any(|p| p.kind() == "spread_element") {
        return None;
    }
    let mut nodes = kids(args);
    let literal = string(nodes.next()?, src)?;
    // A third arg can be {root:true}, which changes scope. Do not silently
    // treat it as a module-local key, or execute/follow a dynamic options bag.
    if nodes.count() > 1
        || !literal.split('/').all(|seg| {
            !seg.is_empty()
                && seg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
    {
        return None;
    }
    Some(literal)
}
fn context_aliases<'s>(
    handler: Node<'_>,
    src: &'s str,
) -> BTreeMap<&'s str, (Option<&'s str>, &'static str)> {
    let mut out = BTreeMap::new();
    let Some(params) = handler
        .child_by_field_name("parameters")
        .or_else(|| handler.child_by_field_name("parameter"))
    else {
        return out;
    };
    let mut param = if params.kind() == "formal_parameters" {
        let Some(p) = kids(params).next() else {
            return out;
        };
        p
    } else {
        params
    };
    if matches!(param.kind(), "required_parameter" | "optional_parameter") {
        let Some(p) = param
            .child_by_field_name("pattern")
            .or_else(|| param.named_child(0))
        else {
            return out;
        };
        param = p
    }
    if let Some(name) = ident(param, src) {
        out.insert(name, (Some(name), ""));
        return out;
    }
    if param.kind() == "object_pattern" {
        for b in kids(param) {
            let pair = if b.kind() == "pair_pattern" {
                field(b, "key", src).zip(field(b, "value", src))
            } else {
                ident(b, src).map(|name| (name, name))
            };
            if let Some((key, alias)) = pair {
                for method in ["commit", "dispatch"] {
                    if key == method {
                        out.insert(alias, (None, method));
                    }
                }
            }
        }
    }
    out
}
/// A context alias is reliable only while evidence in this handler is compatible
/// with its original binding. Unrecognised uses (including destructuring writes,
/// alias escape, catch/loop bindings and rebound methods) conservatively veto it.
fn unsafe_context_use(id: Node<'_>, src: &str, object: bool) -> bool {
    let Some(parent) = id.parent() else {
        return true;
    };
    if !object {
        return parent.kind() != "call_expression"
            || parent.child_by_field_name("function") != Some(id);
    }
    if parent.kind() != "member_expression" || parent.child_by_field_name("object") != Some(id) {
        return true;
    }
    let Some(outer) = parent.parent() else {
        return true;
    };
    // An AST-proven ctx.commit(...) is safe; do not assume a method captured,
    // assigned, or passed out as a value still binds to this context object.
    outer.kind() != "call_expression"
        || outer.child_by_field_name("function") != Some(parent)
        || !field(parent, "property", src).is_some_and(|k| matches!(k, "commit" | "dispatch"))
}
fn local_sites(handler: Node<'_>, src: &str) -> Vec<(String, String, u32)> {
    let alias = context_aliases(handler, src);
    let mut sites = vec![];
    let mut veto = BTreeSet::new();
    let Some(body) = handler.child_by_field_name("body") else {
        return vec![];
    };
    let mut scope = vec![body];
    while let Some(n) = scope.pop() {
        scope.extend(kids(n));
        if matches!(
            n.kind(),
            "identifier"
                | "shorthand_property_identifier"
                | "shorthand_property_identifier_pattern"
        ) {
            let name = txt(n, src);
            if let Some((receiver, _)) = alias.get(name) {
                if unsafe_context_use(n, src, receiver.is_some()) {
                    veto.insert(name);
                }
            }
        }
    }
    let mut work = vec![body];
    while let Some(n) = work.pop() {
        if callable(n) {
            continue;
        }
        work.extend(kids(n));
        if n.kind() != "call_expression" {
            continue;
        }
        let (Some(fun), Some(key)) = (n.child_by_field_name("function"), argv(n, src)) else {
            continue;
        };
        if key.contains('/') {
            continue;
        }
        let candidates = if let Some(spelling) = ident(fun, src) {
            alias
                .get(spelling)
                .and_then(|(obj, m)| obj.is_none().then_some((spelling, *m)))
        } else if fun.kind() == "member_expression" {
            let recv = field(fun, "object", src);
            let m = field(fun, "property", src);
            recv.and_then(|r| {
                alias.get(r).filter(|x| x.0 == Some(r)).and_then(|_| {
                    m.filter(|v| matches!(*v, "commit" | "dispatch"))
                        .map(|m| (r, m))
                })
            })
        } else {
            None
        };
        if let Some((owner, op)) = candidates {
            sites.push((
                owner.to_owned(),
                op.to_owned(),
                key.into(),
                n.start_position().row as u32 + 1,
            ))
        }
    }
    sites
        .into_iter()
        .filter(|(p, _, _, _)| !veto.contains(p.as_str()))
        .map(|(_, op, k, l)| (op, k, l))
        .collect()
}
fn handlers<'t>(
    f: &GraphFile,
    obj: Node<'t>,
    src: &str,
    bindings: &Collections<'t, '_>,
) -> (Registered, Vec<Edge>) {
    let mut h = Registered::default();
    let mut locals = vec![];
    h.namespaced =
        object_member(obj, "namespaced", src).and_then(|p| field(p, "value", src)) == Some("true");
    for (field_name, op) in [("actions", "dispatch"), ("mutations", "commit")] {
        let Some(block) = bindings.object(obj, field_name, src) else {
            continue;
        };
        if kids(block).any(|p| prop(p, src).is_none()) {
            continue;
        }
        let mut counts = BTreeMap::new();
        for member in kids(block) {
            if let Some(n) = prop(member, src) {
                *counts.entry(n).or_insert(0usize) += 1;
            }
        }
        for member in kids(block) {
            let Some(name) = prop(member, src) else {
                continue;
            };
            let callable_node = if member.kind() == "method_definition" {
                Some(member)
            } else {
                member.child_by_field_name("value").filter(|v| callable(*v))
            };
            let is_accessor = (0..member.child_count())
                .filter_map(|i| member.child(i))
                .any(|p| matches!(p.kind(), "get" | "set"));
            let id = callable_node
                .filter(|_| !is_accessor && counts.get(name) == Some(&1))
                .and_then(|v| unique_symbol(f, name, v, src))
                .map(|n| n.id.clone())
                .unwrap_or_default();
            if op == "dispatch" && !id.is_empty() {
                for (typ, key, line) in local_sites(callable_node.unwrap(), src) {
                    locals.push((id.clone(), typ, key, line))
                }
            }
            h.actions
                .entry((op.into(), name.into()))
                .or_default()
                .push(id);
        }
    }
    let mut edges = vec![];
    let mut seen = BTreeSet::new();
    locals.sort_by_key(|r| r.3);
    for (from, op, key, line) in locals {
        if let Some([id]) = h.actions.get(&(op.clone(), key.clone())).map(Vec::as_slice) {
            if !id.is_empty() && *id != from && seen.insert((from.clone(), id.clone())) {
                let mut e = edge(&from, id, "vuex-dispatch", &key, &f.path, line);
                e.metadata["dispatch"] = "possible-vuex-handler".into();
                e.metadata["operation"] = op.into();
                e.metadata["binding"] = "action-context".into();
                // Not a runtime registration: the proof is a module-local action parameter and declaration.
                e.metadata.as_object_mut().unwrap().remove("registeredAt");
                edges.push(e);
            }
        }
    }
    (h, edges)
}
impl State {
    fn candidate<'t>(
        &mut self,
        f: &GraphFile,
        src: &str,
        m: &Module,
        name: &str,
        v: Node<'t>,
        bindings: &Collections<'t, '_>,
    ) {
        if v.kind() == "object" {
            if name != "default" && !m.exports_local_value(name) {
                return;
            }
            let (h, edges) = handlers(f, v, src, bindings);
            if h.namespaced && !h.actions.is_empty() {
                self.local.entry(f.path.clone()).or_default().extend(edges);
                self.units.insert((f.path.clone(), name.into()), h);
            }
            return;
        }
        let Some(factory) = v.child_by_field_name("function").map(|n| txt(n, src)) else {
            return;
        };
        if !origin(m, factory, "vuex", "createStore") {
            return;
        }
        let Some(opts) = v
            .child_by_field_name("arguments")
            .and_then(|a| kids(a).next())
            .filter(|p| p.kind() == "object")
        else {
            return;
        };
        let (root, local) = handlers(f, opts, src, bindings);
        self.local.entry(f.path.clone()).or_default().extend(local);
        let mut modules = BTreeMap::new();
        if let Some(reg) = object_member(opts, "modules", src) {
            let Some(group) = reg
                .child_by_field_name("value")
                .filter(|p| p.kind() == "object")
            else {
                return;
            };
            for member in kids(group) {
                let Some(namespace) = prop(member, src) else {
                    return;
                };
                let target = member.child_by_field_name("value").unwrap_or(member);
                let Some(unit) = ident(target, src).and_then(|id| import(m, id)) else {
                    return;
                };
                if modules.insert(namespace.into(), unit).is_some() {
                    return;
                }
            }
        } else if kids(opts).any(|p| prop(p, src).is_none()) {
            return;
        }
        self.stores
            .insert((f.path.clone(), name.into()), Install { root, modules });
    }
    pub(super) fn scan(&mut self, f: &GraphFile, src: &str, m: &Module, root: Node<'_>) {
        let collections = Collections::from_module(root, src);
        for decl in consts(root) {
            if let (Some(name), Some(v)) = (
                decl.child_by_field_name("name").and_then(|p| ident(p, src)),
                decl.child_by_field_name("value"),
            ) {
                self.candidate(f, src, m, name, v, &collections)
            }
        }
        for item in kids(root).filter(|p| p.kind() == "export_statement") {
            if (0..item.child_count())
                .filter_map(|i| item.child(i))
                .any(|p| p.kind() == "default")
            {
                if let Some(v) = item.child_by_field_name("value") {
                    self.candidate(f, src, m, "default", v, &collections)
                }
            }
        }
        let veto = crate::lexical::blocked(&f.language, src, &f.references);
        let calls = f
            .references
            .iter()
            .enumerate()
            .filter(|(i, r)| r.reference_kind == "calls" && !veto.contains(i))
            .map(|(_, r)| ((r.line, r.column, &r.reference_name), r))
            .collect::<BTreeMap<_, _>>();
        let mut work = vec![root];
        while let Some(n) = work.pop() {
            work.extend(kids(n));
            if n.kind() != "call_expression" {
                continue;
            }
            let Some(fun) = n
                .child_by_field_name("function")
                .filter(|n| n.kind() == "member_expression")
            else {
                continue;
            };
            let (Some(receiver), Some(op)) = (
                fun.child_by_field_name("object")
                    .and_then(|p| ident(p, src)),
                field(fun, "property", src).filter(|s| matches!(*s, "dispatch" | "commit")),
            ) else {
                continue;
            };
            let (Some(key), Some(mut store)) = (argv(n, src), import(m, receiver)) else {
                continue;
            };
            let (line, col) = point(n, src, false);
            let spelling = format!("{receiver}.{op}");
            let Some(r) = calls.get(&(line, col, &spelling)) else {
                continue;
            };
            store.r.line = line;
            store.r.column = col;
            self.sites.push(Site {
                file: f.path.clone(),
                from: r.from_node_id.clone(),
                store,
                op: op.into(),
                key: key.into(),
                line,
            });
        }
    }
    pub(super) fn apply(
        mut self,
        covered: &BTreeSet<&str>,
        all: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut result = BTreeMap::<String, Vec<Edge>>::new();
        let mut seen = BTreeSet::new();
        for (f, mut rows) in self.local {
            if !covered.contains(f.as_str()) {
                rows.sort_by_key(|e| e.line);
                for e in rows {
                    if result.get(&f).is_some_and(|v| v.len() >= 120) {
                        break;
                    }
                    if seen.insert((e.source.clone(), e.target.clone())) {
                        result.entry(f.clone()).or_default().push(e)
                    }
                }
            }
        }
        self.sites.sort_by_key(|s| s.line);
        for site in self.sites {
            if covered.contains(site.file.as_str())
                || result.get(&site.file).is_some_and(|v| v.len() >= 120)
            {
                continue;
            }
            let Some(k) = canonical(&site.store, &site.file, all, paths, |p| {
                self.stores.contains_key(&(p.into(), "default".into()))
            }) else {
                continue;
            };
            if covered.contains(k.0.as_str()) {
                continue;
            }
            let Some(store) = self.stores.get(&k) else {
                continue;
            };
            let (ns, method) = site
                .key
                .rsplit_once('/')
                .map_or((None, site.key.as_str()), |(n, k)| (Some(n), k));
            let (unit, targetpath) = if let Some(ns) = ns {
                let Some(c) = store.modules.get(ns).and_then(|i| {
                    canonical(i, &k.0, all, paths, |p| {
                        self.units.contains_key(&(p.into(), "default".into()))
                    })
                }) else {
                    continue;
                };
                if covered.contains(c.0.as_str()) {
                    continue;
                }
                let Some(u) = self.units.get(&c).filter(|u| u.namespaced) else {
                    continue;
                };
                (u, c.0)
            } else {
                (&store.root, k.0)
            };
            let Some([id]) = unit
                .actions
                .get(&(site.op, method.into()))
                .map(Vec::as_slice)
            else {
                continue;
            };
            if id.is_empty() || *id == site.from || !seen.insert((site.from.clone(), id.clone())) {
                continue;
            }
            let mut e = edge(
                &site.from,
                id,
                "vuex-dispatch",
                &site.key,
                &site.file,
                site.line,
            );
            e.metadata["storeModule"] = targetpath.into();
            e.metadata["dispatch"] = "possible-vuex-handler".into();
            e.metadata["binding"] = "registered-store".into();
            result.entry(site.file).or_default().push(e);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_published_local_value_can_enter_the_module_catalog() {
        let path = "store/modules/cart.js";
        for (export, present) in [
            ("export const note='cart';", false),
            ("export { moduleShape as cartModule };", true),
        ] {
            let src = format!(
                "const moduleShape={{namespaced:true,actions:{{save(ctx){{}}}},mutations:{{SET(s){{}}}}}};\n{export}"
            );
            let f = cg_extract::extract(path, &src, "javascript").unwrap();
            let module = Module::from_file(&f, &src).unwrap();
            let mut parser = Parser::new();
            parser
                .set_language(&cg_kernel::grammar_for("javascript").unwrap())
                .unwrap();
            let tree = parser.parse(&src, None).unwrap();
            let mut state = State::default();
            state.scan(&f, &src, &module, tree.root_node());
            // Assert catalog eligibility at its own boundary. A downstream
            // node extractor can also suppress the final public edge.
            assert_eq!(
                state
                    .units
                    .contains_key(&(path.to_owned(), "moduleShape".to_owned())),
                present
            );
        }
    }
}
