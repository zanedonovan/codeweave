//! A deliberately small, closed grammar for a source-free replay. No JS is executed.
//! Store declaration IDs and exact reference indices, never expression text or literal values.
mod local_members;
use crate::{
    es_modules::{Module, Modules},
    lexical,
    project_paths::Paths,
    ts_member_calls::{Links, StaticGuard},
};
use cg_core::{Edge, GraphFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Unit {
    pub(super) module: Module,
    pub(super) blocked: BTreeSet<usize>,
    #[serde(default)]
    pub(super) local_call_vetoes: lexical::local_calls::Guard,
    pub(super) statics: StaticGuard,
    #[serde(default)]
    pub(crate) direct: crate::direct_call_evidence::Sites,
    /// Source-certified local concrete class -> niladic ordinary public method -> declaration ID.
    pub(super) scoped: bool,
    local: local_members::Facts,
    members: BTreeMap<String, BTreeMap<String, String>>,
    /// Raw constructor occurrence and method occurrence share one lexical local declaration.
    uses: Vec<(usize, usize, String)>,
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'a>(n: Node, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn empty_params(n: Node) -> bool {
    n.child_by_field_name("parameters")
        .is_some_and(|p| children(p).next().is_none())
}
/// Only static, portable, repository-local source-module spellings may enter the cached IR.
fn relative_specifier(from: &str, s: &str) -> bool {
    if s.len() > 1024 {
        return false;
    }
    let mut depth = from.split('/').count() - 1;
    let rest = if let Some(v) = s.strip_prefix("./") {
        v
    } else if s.starts_with("../") {
        s
    } else {
        return false;
    };
    let mut found = false;
    for (i, p) in rest.split('/').enumerate() {
        if i >= 64 {
            return false;
        }
        if p == ".." && !found {
            if depth == 0 {
                return false;
            }
            depth -= 1;
            continue;
        }
        if p.is_empty()
            || p.starts_with('.')
            || !p
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        {
            return false;
        }
        found = true;
    }
    found
}
fn simple(root: Node, s: &str, from: &str, extended: bool) -> bool {
    let mut cursor = root.walk();
    loop {
        let n = cursor.node();
        let kind = n.kind();
        let extended_kind = extended
            && (matches!(kind, "this" | "implements_clause")
                || (kind == "class_heritage"
                    && children(n).all(|c| c.kind() == "implements_clause")));
        if !extended_kind
            && !n.is_extra()
            && !matches!(
                kind,
                "program"
                    | "import_statement"
                    | "import_clause"
                    | "named_imports"
                    | "import_specifier"
                    | "export_statement"
                    | "export_clause"
                    | "export_specifier"
                    | "function_declaration"
                    | "class_declaration"
                    | "class_body"
                    | "method_definition"
                    | "accessibility_modifier"
                    | "type_identifier"
                    | "identifier"
                    | "property_identifier"
                    | "formal_parameters"
                    | "required_parameter"
                    | "statement_block"
                    | "return_statement"
                    | "call_expression"
                    | "arguments"
                    | "member_expression"
                    | "lexical_declaration"
                    | "variable_declarator"
                    | "new_expression"
                    | "type_annotation"
                    | "predefined_type"
                    | "number"
                    | "string"
                    | "string_fragment"
                    | "true"
                    | "false"
                    | "null"
                    | "binary_expression"
                    | "parenthesized_expression"
                    | "expression_statement"
                    | "empty_statement"
            )
        {
            return false;
        }
        if kind == "import_statement" || kind == "export_statement" {
            if let Some(q) = n.child_by_field_name("source") {
                let v = text(q, s);
                let Some(v) = v.get(1..v.len().saturating_sub(1)) else {
                    return false;
                };
                if !relative_specifier(from, v) {
                    return false;
                }
            }
        }
        // Exclude dynamic or framework calls and shadow-changing writes. Declaration/function
        // bodies above are still constrained recursively. No objects, templates, JSX or lambdas.
        if kind == "expression_statement" && !extended {
            return false;
        }
        if kind == "lexical_declaration" && !text(n, s).starts_with("const ") {
            return false;
        }
        if kind == "call_expression"
            && !n
                .child_by_field_name("function")
                .is_some_and(|v| matches!(v.kind(), "identifier" | "member_expression"))
        {
            return false;
        }
        if kind == "member_expression"
            && n.child_by_field_name("object")
                .is_none_or(|v| v.kind() != "identifier" && !(extended && v.kind() == "this"))
        {
            return false;
        }
        if cursor.goto_first_child() {
            while !cursor.node().is_named() {
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
            if cursor.node().is_named() {
                continue;
            }
            cursor.goto_parent();
        }
        loop {
            if cursor.goto_next_sibling() {
                if cursor.node().is_named() {
                    break;
                } else {
                    continue;
                }
            }
            if !cursor.goto_parent() {
                return true;
            }
        }
    }
}
pub(crate) fn analyze(f: &GraphFile, s: &str, module: &Module, typed: &Links) -> Option<Unit> {
    if !matches!(f.language.as_str(), "typescript" | "javascript") || !f.diagnostics.is_empty() {
        return None;
    }
    let mut parser = Parser::new();
    parser
        .set_language(&cg_kernel::grammar_for(&f.language)?)
        .ok()?;
    let tree = parser.parse(s, None)?;
    let root = tree.root_node();
    if crate::event_bus::requires_full(root,s) {return None;}
    let scoped = simple(root, s, &f.path, false);
    if root.has_error() || (!scoped && !simple(root, s, &f.path, true)) {
        return None;
    }
    let blocked = lexical::blocked(&f.language, s, &f.references);
    let at = lexical::reference_positions(s, f.references.iter().enumerate())
        .into_iter()
        .map(|(i, b)| (b, i))
        .collect::<BTreeMap<_, _>>();
    let mut uses = vec![];
    let mut classes = BTreeMap::<String, Vec<BTreeMap<String, String>>>::new();
    for item in children(root) {
        let n = if item.kind() == "export_statement" {
            let Some(d) = item.child_by_field_name("declaration") else {
                continue;
            };
            d
        } else {
            item
        };
        if n.kind() == "class_declaration" {
            let name = text(n.child_by_field_name("name")?, s);
            let mut candidates = BTreeMap::<String, Vec<String>>::new();
            for method in children(n.child_by_field_name("body")?) {
                if method.kind() != "method_definition" {
                    return None;
                }
                let id = method.child_by_field_name("name")?;
                let key = text(id, s);
                if id.kind() != "property_identifier" || !crate::resolution::ident(key) {
                    return None;
                }

                // A custom constructor can return an entirely different runtime value.
                if key == "constructor" {
                    return None;
                }
                let ids = candidates.entry(key.into()).or_default();
                if !matches!(
                    &s[method.start_byte()..id.start_byte()].trim(),
                    &"" | &"public"
                ) || !empty_params(method)
                {
                    ids.push(String::new());
                    continue;
                }
                let expected = format!("{name}::{key}");
                ids.extend(
                    f.nodes
                        .iter()
                        .filter(|v| {
                            v.kind == "method"
                                && v.qualified_name == expected
                                && v.start_line == method.start_position().row as u32 + 1
                        })
                        .map(|v| v.id.clone()),
                );
            }
            let members = candidates
                .into_iter()
                .filter_map(|(k, mut v)| {
                    (v.len() == 1 && !v[0].is_empty()).then(|| (k, v.pop().unwrap()))
                })
                .collect();
            classes.entry(name.into()).or_default().push(members);
        }
        if n.kind() != "function_declaration" || !empty_params(n) {
            continue;
        }
        let mut locals = BTreeMap::<&str, Vec<usize>>::new();
        for st in children(n.child_by_field_name("body")?) {
            match st.kind() {
                "lexical_declaration" => {
                    for binding in children(st).filter(|v| v.kind() == "variable_declarator") {
                        let var = binding.child_by_field_name("name")?;
                        let effect = locals.entry(text(var, s)).or_default();
                        let result = binding
                            .child_by_field_name("value")
                            .filter(|v| v.kind() == "new_expression")
                            .and_then(|v| {
                                if v.child_by_field_name("arguments")
                                    .is_none_or(|a| children(a).next().is_some())
                                {
                                    return None;
                                }
                                let ctor = v.child_by_field_name("constructor")?;
                                let i = *at
                                    .get(&v.start_byte())
                                    .or_else(|| at.get(&ctor.start_byte()))?;
                                let r = &f.references[i];
                                (ctor.kind() == "identifier"
                                    && !blocked.contains(&i)
                                    && r.reference_kind == "instantiates"
                                    && r.reference_name == text(ctor, s)
                                    && module.binding(&r.reference_name, true).is_some())
                                .then_some(i)
                            });
                        effect.push(result.unwrap_or(usize::MAX));
                    }
                }
                "return_statement" => {
                    let Some(call) = children(st)
                        .next()
                        .filter(|v| v.kind() == "call_expression")
                    else {
                        break;
                    };
                    if !call
                        .child_by_field_name("arguments")
                        .is_some_and(|a| children(a).next().is_none())
                    {
                        break;
                    }
                    let Some(member) = call
                        .child_by_field_name("function")
                        .filter(|v| v.kind() == "member_expression")
                    else {
                        break;
                    };
                    let obj = text(member.child_by_field_name("object")?, s);
                    let name = text(member.child_by_field_name("property")?, s);
                    let Some(&[ctor]) = locals.get(obj).map(Vec::as_slice) else {
                        break;
                    };
                    if ctor == usize::MAX {
                        break;
                    }
                    let Some(&use_i) = at.get(&member.start_byte()) else {
                        break;
                    };
                    let site = &f.references[use_i];
                    if site.reference_kind == "calls"
                        && site.reference_name == format!("{obj}.{name}")
                        && site.from_node_id == f.references[ctor].from_node_id
                    {
                        uses.push((ctor, use_i, name.into()));
                    }
                    break;
                }
                _ => break,
            }
        }
    }
    let members = classes
        .into_iter()
        .filter_map(|(k, mut v)| (v.len() == 1).then(|| (k, v.pop().unwrap())))
        .collect();
    let mut local = local_members::scan(f, s, root, &at, module);
    // Keep the established imported-constructor proof as the sole owner when
    // both analyses identified exactly the same two raw occurrences.
    let old: BTreeSet<_> = uses
        .iter()
        .map(|(constructor, site, _)| (*constructor, *site))
        .collect();
    local
        .imported
        .retain(|(ctor, site, _)| !old.contains(&(*ctor, *site)));
    Some(Unit {
        scoped,
        local,
        statics: typed.static_guard(module),
        direct: crate::direct_call_evidence::Sites::from_tree(f,s,root),
        module: module.clone(),
        blocked,
        local_call_vetoes: lexical::local_calls::from_parsed(f, s, root),
        members,
        uses,
    })
}
pub(crate) fn declared(
    files: &[GraphFile],
    units: &BTreeMap<String, Unit>,
    es: &Modules,
    paths: &Paths,
    covered: &BTreeSet<&str>,
) -> BTreeMap<String, Vec<Edge>> {
    // Do not infer through an opaque/SCIP intermediary export. Use only certified modules here.
    if !units.values().any(|u| {
        !u.uses.is_empty()
            || !u.local.edges.is_empty()
            || !u.local.imported.is_empty()
            || !u.local.values.is_empty()
    }) {
        return BTreeMap::new();
    }
    let safe = Modules(
        es.0.iter()
            .filter(|(p, _)| units.contains_key(*p) && !covered.contains(p.as_str()))
            .map(|(p, m)| (p.clone(), m.clone()))
            .collect(),
    );
    // Extended-only files certify individual new facts, not the pre-existing
    // ordinary constructor bridge or its intermediate export modules.
    let strict = (units.values().any(|u| !u.scoped)
        && units.values().any(|u| u.scoped && !u.uses.is_empty()))
    .then(|| {
        Modules(
            safe.0
                .iter()
                .filter(|(p, _)| units[*p].scoped)
                .map(|(p, m)| (p.clone(), m.clone()))
                .collect(),
        )
    });
    let old_safe = strict.as_ref().unwrap_or(&safe);
    let mut edges = BTreeMap::<String, Vec<Edge>>::new();
    for f in files {
        if covered.contains(f.path.as_str()) {
            continue;
        }
        let Some(u) = units.get(&f.path) else {
            continue;
        };
        if !u.local.edges.is_empty() {
            edges
                .entry(f.path.clone())
                .or_default()
                .extend(u.local.edges.iter().cloned());
        }
        for (i, binding, method) in &u.local.values {
            let Some(site) = f.references.get(*i) else {
                continue;
            };
            let mut reference = site.clone();
            reference.reference_name = binding.clone();
            let Some((path, key)) = safe.target(paths, &f.path, &reference, true) else {
                continue;
            };
            let Some(dest) = units.get(&path) else {
                continue;
            };
            let Some(class) = dest.local.singletons.get(&key) else {
                continue;
            };
            let Some(id) = dest.local.members.get(class).and_then(|m| m.get(method)) else {
                continue;
            };
            edges
                .entry(f.path.clone())
                .or_default()
                .push(local_members::edge(site, id, false));
        }
        for (c, i, method) in &u.local.imported {
            let (Some(ctor), Some(site)) = (f.references.get(*c), f.references.get(*i)) else {
                continue;
            };
            let Some((path, class)) = safe.target(paths, &f.path, ctor, true) else {
                continue;
            };
            let Some(id) = units
                .get(&path)
                .and_then(|u| u.local.members.get(&class))
                .and_then(|m| m.get(method))
            else {
                continue;
            };
            edges
                .entry(f.path.clone())
                .or_default()
                .push(local_members::edge(site, id, false));
        }
        if !u.scoped {
            continue;
        }
        for (c, i, method) in &u.uses {
            let (Some(ctor), Some(site)) = (f.references.get(*c), f.references.get(*i)) else {
                continue;
            };
            let Some((path, class)) = old_safe.target(paths, &f.path, ctor, true) else {
                continue;
            };
            let Some(target) = units
                .get(&path)
                .and_then(|t| t.members.get(&class))
                .and_then(|m| m.get(method))
            else {
                continue;
            };
            edges.entry(f.path.clone()).or_default().push(Edge{source:site.from_node_id.clone(),target:target.clone(),kind:"calls".into(),line:Some(site.line),column:Some(site.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"declared-imported-instance","runtimeVerified":false})});
        }
    }
    edges
}
