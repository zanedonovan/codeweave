//! Pinia store-action links from explicit ESM factory imports. A method with
//! the right name in another store, an unreturned setup helper, or a method
//! on an unrelated object never becomes a candidate just by its spelling.
use super::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'s>(n: Node<'_>, key: &str, src: &'s str) -> Option<&'s str> {
    n.child_by_field_name(key).map(|p| text(p, src))
}
fn point(n: Node<'_>, src: &str) -> (u32, u32) {
    let pos = n.start_position();
    let b = n.start_byte();
    (
        pos.row as u32 + 1,
        src[b - pos.column..b].encode_utf16().count() as u32,
    )
}
fn scope(n: Node<'_>) -> Option<Node<'_>> {
    let mut at = n.parent();
    while let Some(p) = at {
        match p.kind() {
            "statement_block" | "program" => return Some(p),
            "arrow_function" | "function_expression" => return None,
            _ => at = p.parent(),
        }
    }
    None
}
fn code(n: Node<'_>) -> bool {
    matches!(
        n.kind(),
        "function_expression" | "arrow_function" | "function_declaration" | "method_definition"
    )
}
fn named_value<'a>(n: Node<'_>, src: &'a str) -> Option<&'a str> {
    matches!(
        n.kind(),
        "identifier" | "property_identifier" | "shorthand_property_identifier"
    )
    .then(|| text(n, src))
}
fn prop<'a>(n: Node<'_>, src: &'a str) -> Option<&'a str> {
    named_value(
        n.child_by_field_name("key")
            .or_else(|| n.child_by_field_name("name"))?,
        src,
    )
}
type Idx<'a> = BTreeMap<(&'a str, u32, u32), Vec<&'a str>>;
fn symbol(method: Node<'_>, name: &str, src: &str, syms: &Idx<'_>) -> Option<String> {
    let (line, col) = point(method, src);
    let [id] = syms.get(&(name, line, col))?.as_slice() else {
        return None;
    };
    Some((*id).into())
}
type ActionMap = BTreeMap<String, Vec<String>>;
fn put(actions: &mut ActionMap, name: &str, id: Option<String>) {
    let ids = actions.entry(name.into()).or_default();
    // A noncallable duplicate or unknown shorthand shadows an earlier action.
    ids.push(id.unwrap_or_default());
}
fn opts<'t>(
    actions: Node<'t>,
    src: &str,
    mut id: impl FnMut(Node<'t>, &str) -> Option<String>,
) -> ActionMap {
    let mut out = ActionMap::new();
    if actions.kind() != "object" || kids(actions).any(|p| p.kind() == "spread_element") {
        return out;
    }
    let mut props = kids(actions).filter(|p| prop(*p, src) == Some("actions"));
    let Some(block) = props
        .next()
        .and_then(|p| p.child_by_field_name("value"))
        .filter(|v| v.kind() == "object")
    else {
        return out;
    };
    if props.next().is_some()
        || kids(block).any(|p| p.kind() == "spread_element" || prop(p, src).is_none())
    {
        return out;
    }
    for v in kids(block) {
        let Some(name) = prop(v, src) else { continue };
        let method = if v.kind() == "method_definition" {
            // Accessor syntax produces a method_definition too. A getter's
            // result or a setter is not a statically witnessed Pinia action.
            // A plain method named get()/set() has an identifier, not this token.
            let accessor = (0..v.child_count())
                .filter_map(|i| v.child(i))
                .any(|c| matches!(c.kind(), "get" | "set"));
            (!accessor).then_some(v)
        } else {
            v.child_by_field_name("value").filter(|n| code(*n))
        };
        put(&mut out, name, method.and_then(|m| id(m, name)));
    }
    out
}
fn setup(fun: Node<'_>, src: &str, syms: &Idx<'_>) -> ActionMap {
    let mut out = ActionMap::new();
    let Some(body) = fun
        .child_by_field_name("body")
        .filter(|n| n.kind() == "statement_block")
    else {
        return out;
    };
    let mut stack: Vec<_> = kids(body).collect();
    let mut returns = vec![];
    while let Some(n) = stack.pop() {
        if n.kind() == "return_statement" {
            returns.push(n);
            continue;
        }
        if !code(n) {
            stack.extend(kids(n))
        }
    }
    let [r] = returns.as_slice() else { return out };
    let Some(object) = r.named_child(0).filter(|n| n.kind() == "object") else {
        return out;
    };
    if r.parent() != Some(body)
        || kids(object).any(|n| !matches!(n.kind(), "pair" | "shorthand_property_identifier"))
    {
        return out;
    }
    let mut local = BTreeMap::<&str, Vec<Option<String>>>::new();
    for stmt in kids(body) {
        if stmt.kind() == "function_declaration" {
            if let Some(name) = field(stmt, "name", src) {
                local
                    .entry(name)
                    .or_default()
                    .push(symbol(stmt, name, src, syms));
            }
        } else if stmt.kind() == "lexical_declaration"
            && stmt.child(0).is_some_and(|c| c.kind() == "const")
        {
            for d in kids(stmt).filter(|n| n.kind() == "variable_declarator") {
                if let Some(name) = d
                    .child_by_field_name("name")
                    .and_then(|n| named_value(n, src))
                {
                    let id = d
                        .child_by_field_name("value")
                        .filter(|n| code(*n))
                        .and_then(|n| symbol(n, name, src, syms));
                    local.entry(name).or_default().push(id);
                }
            }
        }
    }
    for p in kids(object) {
        let names = if p.kind() == "pair" {
            prop(p, src).zip(
                p.child_by_field_name("value")
                    .and_then(|n| named_value(n, src)),
            )
        } else {
            named_value(p, src).map(|n| (n, n))
        };
        let Some((public, internal)) = names else {
            return ActionMap::new();
        };
        let id = match local.get(internal).map(Vec::as_slice) {
            Some([Some(id)]) => Some(id.clone()),
            _ => None,
        };
        put(&mut out, public, id);
    }
    out
}
#[derive(Default)]
pub(crate) struct Bridge {
    pending: BTreeMap<String, Vec<(String, cg_core::Node)>>,
    stores: BTreeMap<(String, String), Vec<ActionMap>>,
    sites: Vec<(String, String, String, Reference, u32)>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str, module: &Module) {
        if f.language == "vue" {
            for (lang, range) in cg_extract::embedded_modules(src, "vue") {
                let script = &src[range.clone()];
                if let Some(local) = Module::parse(lang, script) {
                    let prefix = &src[..range.start];
                    let line = prefix.bytes().filter(|b| *b == b'\n').count() as u32 + 1;
                    let first = prefix
                        .rsplit_once('\n')
                        .map_or(prefix, |(_, l)| l)
                        .encode_utf16()
                        .count() as u32;
                    self.scan_script(f, script, lang, &local, line, first);
                }
            }
        } else if matches!(
            f.language.as_str(),
            "javascript" | "jsx" | "typescript" | "tsx"
        ) {
            self.scan_script(f, src, &f.language, module, 1, 0);
        }
    }
    fn scan_script(
        &mut self,
        f: &GraphFile,
        src: &str,
        lang: &str,
        module: &Module,
        start: u32,
        first: u32,
    ) {
        // A producer imports Pinia; a consumer needs both a factory value import
        // and a member call. Avoid a second JS parse on unrelated files.
        if !src.contains("pinia")
            && !(f.references.iter().any(|r| {
                r.reference_kind == "calls" && module.binding(&r.reference_name, true).is_some()
            }) && f
                .references
                .iter()
                .any(|r| r.reference_kind == "calls" && r.reference_name.contains('.')))
        {
            return;
        }
        let relative = |l: u32, c: u32| -> Option<(u32, u32)> {
            Some((
                l.checked_sub(start)? + 1,
                if l == start { c.checked_sub(first)? } else { c },
            ))
        };
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(lang)
            .and_then(|g| p.set_language(&g).ok())
            .and_then(|_| p.parse(src, None))
            .filter(|t| !t.root_node().has_error())
        else {
            return;
        };
        let select = |s: &str| {
            module
                .binding(s, true)
                .is_some_and(|b| b.module == "pinia" && b.name == "defineStore")
        };
        let mut syms = Idx::new();
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "function" | "method") {
                if let Some((line, col)) = relative(n.start_line, n.start_column) {
                    syms.entry((&n.name, line, col)).or_default().push(&n.id);
                }
            }
        }
        let last = src.bytes().filter(|b| *b == b'\n').count() as u32 + 1;
        let mut locals = vec![];
        let mut original = vec![];
        for r in &f.references {
            if r.reference_kind != "calls" {
                continue;
            }
            if let Some((line, column)) = relative(r.line, r.column).filter(|(l, _)| *l <= last) {
                locals.push(Reference {
                    line,
                    column,
                    ..r.clone()
                });
                original.push(r)
            }
        }
        let veto = super::lexical::blocked(lang, src, &locals);
        let mut calls = BTreeMap::new();
        for (i, (r, loc)) in original.into_iter().zip(&locals).enumerate() {
            calls.insert(
                (r.reference_name.as_str(), loc.line, loc.column),
                (r, !veto.contains(&i)),
            );
        }
        struct Binding<'s> {
            end: usize,
            factory: &'s Reference,
        }
        let mut binds: BTreeMap<(usize, &str), Vec<Option<Binding<'_>>>> = BTreeMap::new();
        let mut blocked = BTreeSet::<(usize, &str)>::new();
        let mut sites = vec![];
        let mut todo = vec![tree.root_node()];
        while let Some(n) = todo.pop() {
            todo.extend(kids(n));
            if n.kind() == "variable_declarator" {
                let Some(name) = n
                    .child_by_field_name("name")
                    .and_then(|n| named_value(n, src))
                else {
                    continue;
                };
                let Some(lex) = scope(n) else { continue };
                let scope_key = (lex.id(), name);
                let mut binding = None;
                if n.parent()
                    .and_then(|p| p.child(0))
                    .is_some_and(|op| op.kind() == "const")
                {
                    if let Some(mut value) = n.child_by_field_name("value") {
                        if value.kind() == "await_expression" {
                            if let Some(c) = value.named_child(0) {
                                value = c
                            }
                        }
                        if value.kind() == "call_expression" {
                            if let Some(callee) = value.child_by_field_name("function") {
                                let word = text(callee, src);
                                let (line, col) = point(value, src);
                                if lex.kind() == "program" && select(word) {
                                    let params = value
                                        .child_by_field_name("arguments")
                                        .into_iter()
                                        .flat_map(kids)
                                        .collect::<Vec<_>>();
                                    // The underlying walker recognizes the conventional name
                                    // defineStore but may omit options-method rows when this
                                    // genuine imported binding is aliased. Materialize only
                                    // direct, statically named callables with a unique owning
                                    // factory row; do not copy source or method bodies.
                                    let (local_line, local_col) = point(n, src);
                                    let global = |line: u32, col: u32| {
                                        (line + start - 1, col + if line == 1 { first } else { 0 })
                                    };
                                    let (decl_line, decl_col) = global(local_line, local_col);
                                    let owners = f
                                        .nodes
                                        .iter()
                                        .filter(|o| {
                                            o.name == name
                                                && o.start_line == decl_line
                                                && o.start_column == decl_col
                                                && matches!(
                                                    o.kind.as_str(),
                                                    "constant" | "variable"
                                                )
                                        })
                                        .collect::<Vec<_>>();
                                    let mut action_id = |m: Node<'_>, action: &str| {
                                        if let Some(id) = symbol(m, action, src, &syms) {
                                            return Some(id);
                                        }
                                        let [owner] = owners.as_slice() else {
                                            return None;
                                        };
                                        let (l, c) = point(m, src);
                                        // A parser row exists at this exact position but was
                                        // not unique; never overwrite ambiguous evidence.
                                        if syms.contains_key(&(action, l, c)) {
                                            return None;
                                        }
                                        let (sl, sc) = global(l, c);
                                        let ep = m.end_position();
                                        let b = m.end_byte();
                                        let (el, ec) = global(
                                            ep.row as u32 + 1,
                                            src[b - ep.column..b].encode_utf16().count() as u32,
                                        );
                                        let action_key = format!("pinia:{name}::{action}@{sc}");
                                        let id = cg_kernel::node_id(
                                            &f.path,
                                            "function",
                                            &action_key,
                                            sl,
                                        );
                                        self.pending.entry(f.path.clone()).or_default().push((owner.id.clone(),cg_core::Node{
                                            id:id.clone(),kind:"function".into(),name:action.into(),qualified_name:format!("{name}::{action}"),
                                            file_path:f.path.clone(),language:f.language.clone(),start_line:sl,start_column:sc,end_line:el,end_column:ec,
                                            metadata:serde_json::json!({"synthesizedBy":"pinia-store-action","factory":name}),..Default::default()
                                        }));
                                        Some(id)
                                    };
                                    let actions = match params.as_slice() {
                                        [obj] => opts(*obj, src, &mut action_id),
                                        [_, obj] if obj.kind() == "object" => {
                                            opts(*obj, src, &mut action_id)
                                        }
                                        [_, fun] if code(*fun) => setup(*fun, src, &syms),
                                        _ => ActionMap::new(),
                                    };
                                    self.stores
                                        .entry((f.path.clone(), name.into()))
                                        .or_default()
                                        .push(actions);
                                } else if let Some((r, true)) = calls.get(&(word, line, col)) {
                                    binding = Some(Binding {
                                        end: n.end_byte(),
                                        factory: r,
                                    });
                                }
                            }
                        }
                    }
                }
                binds.entry(scope_key).or_default().push(binding);
            } else if n.kind() == "call_expression" {
                let Some(m) = n
                    .child_by_field_name("function")
                    .filter(|n| n.kind() == "member_expression")
                else {
                    continue;
                };
                let Some(object) = m
                    .child_by_field_name("object")
                    .and_then(|n| named_value(n, src))
                else {
                    continue;
                };
                let Some(action) = m
                    .child_by_field_name("property")
                    .and_then(|n| named_value(n, src))
                else {
                    continue;
                };
                if action.starts_with('$') {
                    continue;
                }
                let Some(lex) = scope(n) else { continue };
                let (line, col) = point(n, src);
                let spelling = format!("{object}.{action}");
                if let Some((r, _)) = calls.get(&(spelling.as_str(), line, col)) {
                    sites.push((lex.id(), object, action, n.start_byte(), *r));
                }
            } else if matches!(
                n.kind(),
                "assignment_expression" | "augmented_assignment_expression" | "update_expression"
            ) {
                let Some(v) = n
                    .child_by_field_name("left")
                    .or_else(|| n.child_by_field_name("argument"))
                else {
                    continue;
                };
                let base = if v.kind() == "member_expression" {
                    v.child_by_field_name("object")
                } else {
                    Some(v)
                };
                if let Some(id) = base.and_then(|b| named_value(b, src)) {
                    if let Some(scope) = scope(n) {
                        blocked.insert((scope.id(), id));
                    }
                }
            }
        }
        for (lex, object, action, at, r) in sites {
            if blocked.contains(&(lex, object)) {
                continue;
            }
            let Some([Some(binding)]) = binds.get(&(lex, object)).map(Vec::as_slice) else {
                continue;
            };
            if binding.end > at {
                continue;
            }
            self.sites.push((
                f.path.clone(),
                r.from_node_id.clone(),
                action.into(),
                binding.factory.clone(),
                r.line,
            ));
        }
    }
    pub(crate) fn apply(
        mut self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for f in files {
            if covered.contains(f.path.as_str()) {
                continue;
            }
            if let Some(actions) = self.pending.remove(&f.path) {
                let mut ids: BTreeSet<_> = f.nodes.iter().map(|n| n.id.clone()).collect();
                for (owner, n) in actions {
                    if !ids.contains(&owner) || !ids.insert(n.id.clone()) {
                        continue;
                    }
                    f.edges.push(Edge {
                        source: owner,
                        target: n.id.clone(),
                        kind: "contains".into(),
                        provenance: "heuristic".into(),
                        metadata: serde_json::json!({"synthesizedBy":"pinia-store-action"}),
                        ..Default::default()
                    });
                    f.nodes.push(n);
                }
            }
        }
        let mut seen = BTreeSet::new();
        let mut sites = self.sites;
        sites.sort_by_key(|s| (s.0.clone(), s.4));
        for (from, caller, action, factory, line) in sites {
            if covered.contains(from.as_str()) {
                continue;
            }
            let Some(target) = modules.target(paths, &from, &factory, true) else {
                continue;
            };
            if covered.contains(target.0.as_str()) {
                continue;
            }
            let Some([actions]) = self.stores.get(&target).map(Vec::as_slice) else {
                continue;
            };
            let Some([id]) = actions.get(&action).map(Vec::as_slice) else {
                continue;
            };
            if id.is_empty()
                || &caller == id
                || out.get(&from).is_some_and(|v| v.len() >= 80)
                || !seen.insert((caller.clone(), id.clone()))
            {
                continue;
            }
            out.entry(from.clone()).or_default().push(Edge{source:caller,target:id.clone(),kind:"calls".into(),line:Some(line),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"pinia-store","via":action,"registeredAt":format!("{from}:{line}"),"dispatchAt":format!("{from}:{line}")}),..Default::default()});
        }
        out
    }
}
