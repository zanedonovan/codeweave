//! Declared same-module method navigation. Operates only on the already admitted
//! ordinary-module CST. No dynamic execution or global-name search.
use super::{children, empty_params, text, Module};
use crate::ts_member_calls::{at, Index};
use cg_core::{Edge, GraphFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

fn bare<'a>(n: Node<'_>, s: &'a str) -> Option<&'a str> {
    matches!(
        n.kind(),
        "type_identifier" | "identifier" | "property_identifier"
    )
    .then(|| text(n, s))
    .filter(|x| crate::resolution::ident(x))
}
fn one(n: Node<'_>) -> Option<Node<'_>> {
    let mut kids = children(n);
    let x = kids.next()?;
    kids.next().is_none().then_some(x)
}

#[derive(Clone, Copy)]
enum Mode {
    Constructed,
    Annotated,
    Static,
}

/// An ordinary caller has either an explicit (single) parameter annotation,
/// a single const+niladic construction, or a reference to a class binding.
/// Extra bindings, nested/control flow or an incomplete declaration abstain.
fn caller<'a>(
    f: &GraphFile,
    owner: &str,
    n: Node<'_>,
    s: &'a str,
    offsets: &BTreeMap<usize, usize>,
) -> Option<(&'a str, &'a str, Mode, usize, Option<usize>)> {
    let stmts = children(n.child_by_field_name("body")?).collect::<Vec<_>>();
    let ret = *stmts.last()?;
    if !matches!(ret.kind(), "return_statement" | "expression_statement") {
        return None;
    }
    let call = one(ret)?;
    if call.kind() != "call_expression" || children(call).count() != 2 {
        return None;
    }
    let args = call.child_by_field_name("arguments")?;
    if children(args).next().is_some() {
        return None;
    }
    let member = call.child_by_field_name("function")?;
    if member.kind() != "member_expression" || children(member).count() != 2 {
        return None;
    }
    let var = bare(member.child_by_field_name("object")?, s)?;
    let method = bare(member.child_by_field_name("property")?, s)?;
    let i = *offsets.get(&member.start_byte())?;
    let r = f.references.get(i)?;
    if r.scip_symbol.is_some()
        || r.from_node_id != owner
        || r.reference_kind != "calls"
        || r.reference_name != format!("{var}.{method}")
    {
        return None;
    }
    let params = n.child_by_field_name("parameters")?;
    let mut origin = None;
    let (class, mode) = match stmts.as_slice() {
        [_] if empty_params(n) => (var, Mode::Static),
        [_] if f.language == "typescript" => {
            let p = one(params)?;
            if p.kind() != "required_parameter"
                || children(p).count() != 2
                || bare(p.child_by_field_name("pattern")?, s)? != var
            {
                return None;
            }
            let ty = one(p.child_by_field_name("type")?)?;
            if ty.kind() != "type_identifier" {
                return None;
            }
            (bare(ty, s)?, Mode::Annotated)
        }
        [decl, _] if empty_params(n) && decl.kind() == "lexical_declaration" => {
            let binding = one(*decl)?;
            if binding.kind() != "variable_declarator"
                || children(binding).count() != 2
                || bare(binding.child_by_field_name("name")?, s)? != var
            {
                return None;
            }
            let new = binding.child_by_field_name("value")?;
            if new.kind() != "new_expression"
                || children(new.child_by_field_name("arguments")?)
                    .next()
                    .is_some()
            {
                return None;
            }
            let class = bare(new.child_by_field_name("constructor")?, s)?;
            if class == var {
                return None;
            } // TDZ: const C = new C()
            let i = *offsets
                .get(&new.start_byte())
                .or_else(|| offsets.get(&new.child_by_field_name("constructor")?.start_byte()))?;
            let ctor = f.references.get(i)?;
            if ctor.from_node_id != owner
                || ctor.reference_kind != "instantiates"
                || ctor.reference_name != class
                || ctor.scip_symbol.is_some()
            {
                return None;
            }
            origin = Some(i);
            (class, Mode::Constructed)
        }
        _ => return None,
    };
    Some((class, method, mode, i, origin))
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub(super) struct Facts {
    pub(super) edges: Vec<Edge>,
    pub(super) imported: Vec<(usize, usize, String)>,
    pub(super) values: Vec<(usize, String, String)>,
    pub(super) singletons: BTreeMap<String, String>,
    pub(super) members: BTreeMap<String, BTreeMap<String, String>>,
}
pub(super) fn edge(site: &cg_core::Reference, target: &str, virtual_: bool) -> Edge {
    let mut metadata =
        serde_json::json!({"basis":"es-local-declared-member","runtimeVerified":false});
    if virtual_ {
        metadata["dispatch"] = "possible-virtual".into()
    }
    Edge {
        source: site.from_node_id.clone(),
        target: target.into(),
        kind: "calls".into(),
        line: Some(site.line),
        column: Some(site.column),
        provenance: "heuristic".into(),
        metadata,
    }
}
pub(super) fn scan(
    f: &GraphFile,
    s: &str,
    root: Node<'_>,
    offsets: &BTreeMap<usize, usize>,
    es: &Module,
) -> Facts {
    if [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|e| f.path.ends_with(e))
    {
        return Facts::default();
    }
    // Don't widen this module's new evidence across source-visible reflection.
    // Avoid changing which unrelated modules the pre-existing selective API admits.
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "identifier" | "property_identifier")
            && matches!(
                text(node, s),
                "Object" | "Reflect" | "eval" | "Function" | "prototype" | "__proto__"
            )
        {
            return Facts::default();
        }
        stack.extend(children(node));
    }
    let idx = Index::new(f, s);
    let mut names = BTreeSet::new();
    let mut methods = BTreeMap::new();
    let mut sites = vec![];
    let mut singletons = BTreeMap::new();
    let mut module = false;
    for item in children(root) {
        if item.kind() == "import_statement" {
            module = true;
            continue;
        }
        let n = if item.kind() == "export_statement" {
            module = true;
            let Some(d) = item.child_by_field_name("declaration") else {
                return Facts::default();
            };
            d
        } else {
            item
        };
        if n.kind() == "lexical_declaration" {
            let Some(d) = one(n) else {
                return Facts::default();
            };
            let Some((var, class)) = (|| {
                if d.kind() != "variable_declarator" || children(d).count() != 2 {
                    return None;
                }
                let var = bare(d.child_by_field_name("name")?, s)?;
                let v = d.child_by_field_name("value")?;
                if v.kind() != "new_expression"
                    || children(v.child_by_field_name("arguments")?)
                        .next()
                        .is_some()
                {
                    return None;
                }
                Some((var, bare(v.child_by_field_name("constructor")?, s)?))
            })() else {
                return Facts::default();
            };
            if var == class || es.has_import(var) || !names.insert(var) {
                return Facts::default();
            }
            // A top-level new expression executes immediately. A later class is in the TDZ.
            if !names.contains(class) {
                return Facts::default();
            }
            singletons.insert(var, class);
            continue;
        }
        let Some(name) = n.child_by_field_name("name").and_then(|x| bare(x, s)) else {
            return Facts::default();
        };
        if es.has_import(name) || !names.insert(name) {
            return Facts::default();
        }
        if n.kind() == "function_declaration" {
            if let Some(site) =
                at(&idx, n, "function", name).and_then(|owner| caller(f, owner, n, s, offsets))
            {
                sites.push(site)
            }
            continue;
        }
        if n.kind() != "class_declaration" || at(&idx, n, "class", name).is_none() {
            return Facts::default();
        }
        let Some(body) = n.child_by_field_name("body") else {
            return Facts::default();
        };
        for m in children(body) {
            let Some(id) = m.child_by_field_name("name") else {
                return Facts::default();
            };
            let Some(member) = bare(id, s) else {
                return Facts::default();
            };
            if m.kind() != "method_definition" || member == "constructor" {
                return Facts::default();
            }
            let mods = s[m.start_byte()..id.start_byte()].trim();
            let stat = matches!(mods, "static" | "public static");
            // Include the access and signature check in the uniqueness census.
            let dst = (matches!(mods, "" | "public" | "static" | "public static")
                && empty_params(m)
                && m.child_by_field_name("body").is_some())
            .then(|| at(&idx, m, "method", &format!("{name}::{member}")))
            .flatten();
            if let Some(owner) = dst {
                if let Some(site) = caller(f, owner, m, s, offsets) {
                    sites.push(site)
                }
            }
            methods
                .entry((name, member, stat))
                .and_modify(|v| *v = None)
                .or_insert(dst);
        }
    }
    if !module {
        return Facts::default();
    }
    let mut facts = Facts::default();
    for (&(class, member, stat), &dst) in &methods {
        if !stat && es.exports_local_value(class) {
            if let Some(id) = dst {
                facts
                    .members
                    .entry(class.into())
                    .or_default()
                    .insert(member.into(), id.into());
            }
        }
    }
    for (&var, &class) in &singletons {
        if es.exports_local_value(var) && facts.members.contains_key(class) {
            facts.singletons.insert(var.into(), class.into());
        }
    }
    for (class, member, mode, i, origin) in sites {
        let local_singleton = matches!(mode, Mode::Static)
            .then(|| singletons.get(class).copied())
            .flatten();
        if let Some(Some(target)) = methods.get(&(
            local_singleton.unwrap_or(class),
            member,
            matches!(mode, Mode::Static) && local_singleton.is_none(),
        )) {
            facts.edges.push(edge(
                &f.references[i],
                target,
                matches!(mode, Mode::Annotated),
            ));
        } else if es.binding(class, true).is_some() {
            if let Some(c) = origin {
                facts.imported.push((c, i, member.into()));
            } else if matches!(mode, Mode::Static) {
                facts.values.push((i, class.into(), member.into()));
            }
        }
    }
    facts
}
