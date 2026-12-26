//! Static C# declaration references, not call, creation or DI resolution.
//! This shares the project/namespace census with dispatch; no assemblies are loaded.
use super::*;
use cg_core::{Node, Reference};
pub(super) mod qualified;

#[derive(Default)]
pub(super) struct TypeSlots {
    pub managed: BTreeSet<usize>,
    pub(super) opaque: bool,
    pub(super) declarations: Vec<(String, usize, Option<String>)>,
    sites: Vec<Use>,
    qualified: qualified::Unit,
}
struct Use {
    owner: String,
    fq: String,
    arity: usize,
    line: u32,
    col: u32,
}
struct Owner {
    ns: String,
    qname: String,
    usable: bool,
    fq: String,
    strict_decl: Option<String>,
}

fn contains(n: N, p: usize) -> bool {
    n.start_byte() <= p && p < n.end_byte()
}
fn mods<'a>(n: N, s: &'a str) -> BTreeSet<&'a str> {
    kids(n)
        .filter(|x| x.kind() == "modifier")
        .map(|x| t(x, s))
        .collect()
}
fn count_params(n: N) -> usize {
    kids(n)
        .find(|p| p.kind() == "type_parameter_list")
        .map_or(0, |p| {
            kids(p).filter(|x| x.kind() == "type_parameter").count()
        })
}
fn prefix(ns: &str, name: &str) -> String {
    if ns.is_empty() {
        name.into()
    } else {
        format!("{ns}.{name}")
    }
}
fn unsafe_context(root: N) -> (bool, bool, bool) {
    let mut opaque = false;
    let mut alias = false;
    let mut global = false;
    let mut c = root.walk();
    loop {
        let n = c.node();
        opaque |= n.kind().starts_with("preproc_");
        global |= n.kind() == "using_directive"
            && (0..n.child_count())
                .filter_map(|i| n.child(i))
                .any(|x| x.kind() == "global");
        if n.kind() == "extern_alias_directive"
            || n.kind() == "using_directive"
                && (f(n, "name").is_some()
                    || (0..n.child_count())
                        .filter_map(|i| n.child(i))
                        .any(|x| matches!(x.kind(), "unsafe" | "static" | "global")))
        {
            alias = true;
        }
        if c.goto_first_child() {
            continue;
        }
        loop {
            if c.goto_next_sibling() {
                break;
            }
            if !c.goto_parent() {
                return (opaque, alias, global);
            }
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn census(
    out: &mut TypeSlots,
    owners: &mut BTreeMap<usize, Owner>,
    positions: &BTreeMap<usize, Vec<&Node>>,
    exact: Option<&qualified::Rows>,
    container: N,
    s: &str,
    outer: &str,
    usable: bool,
    depth: usize,
) {
    if depth > 64 {
        out.opaque = true;
        return;
    }
    let file_ns: Vec<_> = kids(container)
        .filter(|x| x.kind() == "file_scoped_namespace_declaration")
        .collect();
    let ns = match file_ns.as_slice() {
        [] => outer.to_owned(),
        [one] if outer.is_empty() => match f(*one, "name").and_then(|n| types::simple_path(n, s)) {
            Some(x) => x,
            None => {
                out.opaque = true;
                return;
            }
        },
        _ => {
            out.opaque = true;
            return;
        }
    };
    out.qualified.namespace(&ns);
    for n in kids(container) {
        if n.kind() == "namespace_declaration" {
            if let (Some(name), Some(body)) = (
                f(n, "name").and_then(|x| types::simple_path(x, s)),
                f(n, "body"),
            ) {
                census(
                    out,
                    owners,
                    positions,
                    exact,
                    body,
                    s,
                    &prefix(&ns, &name),
                    usable,
                    depth + 1,
                );
            } else {
                out.opaque = true
            }
            continue;
        }
        if !declared(n) {
            if !matches!(
                n.kind(),
                "file_scoped_namespace_declaration" | "using_directive" | "extern_alias_directive"
            ) {
                out.qualified.opaque = true;
            }
            continue;
        }
        let Some(name) = f(n, "name").map(|x| t(x, s)).filter(|n| types::word(n)) else {
            out.opaque = true;
            continue;
        };
        let fq = prefix(&ns, name);
        let qname = if ns.is_empty() {
            name.to_owned()
        } else {
            format!("{ns}::{name}")
        };
        let arity = count_params(n);
        let modifiers = mods(n, s);
        let mut matching = positions
            .get(&n.start_byte())
            .into_iter()
            .flatten()
            .filter(|x| {
                x.name == name
                    && x.qualified_name == qname
                    && x.end_line == n.end_position().row as u32 + 1
                    && matches!(x.kind.as_str(), "class" | "interface" | "struct" | "enum")
            });
        let row = matching.next();
        let unique = row.filter(|_| matching.next().is_none());
        let admissible = modifiers.contains("public")
            && !modifiers.iter().any(|m| matches!(*m, "partial" | "file"));
        out.declarations.push((
            fq.clone(),
            arity,
            unique.filter(|_| admissible).map(|d| d.id.clone()),
        ));
        // Base types can contribute nested types invisible in this bounded source view.
        let shape = admissible
            && arity == 0
            && unique.is_some()
            && !kids(n).any(|p| p.kind() == "base_list")
            && !f(n, "body").is_some_and(|b| kids(b).any(declared));
        let strict_target = unique
            .filter(|r| {
                arity == 0
                    && admissible
                    && exact.is_some_and(|rows| rows.declaration(&r.id, n, &ns, s))
            })
            .map(|r| r.id.clone());
        if let Some(id) = &strict_target {
            out.qualified.targets.insert(fq.clone(), id.clone());
        }
        owners.insert(
            n.id(),
            Owner {
                ns: ns.clone(),
                fq,
                qname,
                usable: usable && shape,
                strict_decl: strict_target.filter(|_| shape),
            },
        );
    }
}
fn up<'a>(leaf: N<'a>) -> impl Iterator<Item = N<'a>> {
    std::iter::successors(Some(leaf), |p| p.parent()).take(128)
}
/// Identify only parser-declared type fields. Initializers, method bodies, parameter
/// names, attributes and expression occurrences are not owners of a type signature.
fn slot<'a>(leaf: N<'a>) -> Option<(N<'a>, N<'a>)> {
    for sub in up(leaf) {
        let p = sub.parent()?;
        if f(p, "returns") == Some(sub) || f(p, "type") == Some(sub) {
            let owner = match p.kind() {
                "method_declaration" | "property_declaration" => p,
                "variable_declaration" if p.parent()?.kind() == "field_declaration" => {
                    p.parent()?
                }
                "parameter" if p.parent()?.kind() == "parameter_list" => {
                    let o = p.parent()?.parent()?;
                    if !declared(o)
                        && !matches!(o.kind(), "method_declaration" | "constructor_declaration")
                    {
                        continue;
                    }
                    o
                }
                _ => continue,
            };
            return Some((sub, owner));
        }
    }
    None
}
fn arity_at(leaf: N, slot: N) -> Option<usize> {
    if leaf.kind() != "identifier" {
        return None;
    }
    let ancestors: Vec<_> = up(leaf)
        .take_while(|p| contains(slot, p.start_byte()) && p.end_byte() <= slot.end_byte())
        .collect();
    if ancestors.iter().any(|p| {
        matches!(
            p.kind(),
            "qualified_name" | "alias_qualified_name" | "function_pointer_type"
        )
    }) {
        return None;
    }
    if let Some(g) = leaf
        .parent()
        .filter(|p| p.kind() == "generic_name" && kids(*p).next() == Some(leaf))
    {
        Some(kids(kids(g).find(|p| p.kind() == "type_argument_list")?).count())
    } else {
        Some(0)
    }
}
fn match_owner(owner: N, decl: N, ctx: &Owner, row: &Node, s: &str, usable: bool) -> bool {
    if !usable || count_params(owner) != 0 || f(owner, "type_parameters").is_some() {
        return false;
    }
    if owner == decl {
        return row.qualified_name == ctx.qname
            && matches!(row.kind.as_str(), "class" | "struct" | "interface");
    }
    if owner.parent().and_then(|b| b.parent()) != Some(decl) {
        return false;
    }
    match owner.kind() {
        "field_declaration" if row.kind == "field" => {
            let Some(v) = kids(owner).find(|x| x.kind() == "variable_declaration") else {
                return false;
            };
            kids(v)
                .filter(|x| x.kind() == "variable_declarator")
                .filter_map(|x| f(x, "name"))
                .any(|x| t(x, s) == row.name)
                && row.qualified_name == format!("{}::{}", ctx.qname, row.name)
        }
        "method_declaration" | "property_declaration" | "constructor_declaration" => {
            let Some(name) = f(owner, "name") else {
                return false;
            };
            matches!(row.kind.as_str(), "method" | "constructor" | "property")
                && row.name == t(name, s)
                && row.qualified_name == format!("{}::{}", ctx.qname, row.name)
                && row.start_line == owner.start_position().row as u32 + 1
                && row.end_line == owner.end_position().row as u32 + 1
        }
        _ => false,
    }
}
impl TypeSlots {
    pub fn from(gr: &GraphFile, s: &str, root: N) -> Self {
        let (opaque, alias, global) = unsafe_context(root);
        let mut out = Self {
            opaque,
            ..Default::default()
        };
        let mut pos = BTreeMap::<usize, Vec<&Node>>::new();
        for (i, b) in crate::lexical::positioned_offsets(
            s,
            gr.nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (i, n.start_line, n.start_column)),
        ) {
            pos.entry(b).or_default().push(&gr.nodes[i]);
        }
        let exact = qualified::Rows::from(gr);
        let profile = exact
            .as_ref()
            .and_then(|_| qualified::Profile::from(root, s));
        out.qualified.opaque = exact.is_none() || global;
        let mut owners = BTreeMap::new();
        census(
            &mut out,
            &mut owners,
            &pos,
            exact.as_ref(),
            root,
            s,
            "",
            !opaque && !alias,
            0,
        );
        let node: BTreeMap<_, _> = gr.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let raw = gr
            .references
            .iter()
            .enumerate()
            .filter(|(_, r)| r.reference_kind == "references");
        for (i, b) in crate::lexical::reference_positions(s, raw) {
            let Some(leaf) = root.named_descendant_for_byte_range(b, b + 1) else {
                continue;
            };
            let Some((ty, owner)) = slot(leaf) else {
                continue;
            };
            out.managed.insert(i);
            let Reference {
                reference_name: name,
                from_node_id: source,
                line,
                column,
                ..
            } = &gr.references[i];
            let Some(decl) = up(owner).find(|p| declared(*p)) else {
                continue;
            };
            let (Some(ctx), Some(row)) = (owners.get(&decl.id()), node.get(source.as_str())) else {
                continue;
            };
            if !out.opaque && !out.qualified.opaque && b == ty.start_byte() {
                if let (Some(rows), Some(profile), Some(decl_id)) =
                    (&exact, &profile, &ctx.strict_decl)
                {
                    if rows.reference(&gr.references[i])
                        && match_owner(owner, decl, ctx, row, s, true)
                        && rows.owner(source, owner, decl_id, s)
                    {
                        if let Some((fq, alias, terminal_line, terminal_col)) =
                            profile.site(ty, s, &gr.references[i])
                        {
                            out.qualified.sites.push(qualified::Use {
                                owner: source.clone(),
                                owner_fq: ctx.fq.clone(),
                                owner_decl: decl_id.clone(),
                                ns: ctx.ns.clone(),
                                fq,
                                alias,
                                line: terminal_line,
                                col: terminal_col,
                                raw_col: *column,
                                raw_ordinal: i,
                            });
                        }
                    }
                }
            }
            if b != leaf.start_byte() || t(leaf, s) != name || !types::word(name) {
                continue;
            }
            let Some(arity) = arity_at(leaf, ty) else {
                continue;
            };
            if !match_owner(owner, decl, ctx, row, s, ctx.usable) {
                continue;
            }
            out.sites.push(Use {
                owner: source.clone(),
                fq: prefix(&ctx.ns, name),
                arity,
                line: *line,
                col: *column,
            });
        }
        out
    }
}
pub(super) fn edges(
    units: &BTreeMap<String, Unit>,
    scopes: &BTreeMap<String, String>,
    covered: &BTreeSet<&str>,
) -> BTreeMap<String, Vec<Edge>> {
    let mut catalog = BTreeMap::<(&str, &str, usize), Vec<(&str, &Option<String>)>>::new();
    let mut opaque = BTreeSet::new();
    for (p, u) in units {
        let Some(scope) = scopes.get(p) else { continue };
        if u.slots.opaque {
            opaque.insert(scope);
        }
        for (fq, arity, id) in &u.slots.declarations {
            catalog
                .entry((scope, fq, *arity))
                .or_default()
                .push((p, id));
        }
    }
    let mut out = BTreeMap::<String, Vec<Edge>>::new();
    for (p, u) in units {
        let Some(scope) = scopes.get(p) else { continue };
        if opaque.contains(scope) || covered.contains(p.as_str()) {
            continue;
        }
        for site in &u.slots.sites {
            let Some([(path, Some(target))]) = catalog
                .get(&(scope.as_str(), &site.fq, site.arity))
                .map(Vec::as_slice)
            else {
                continue;
            };
            if covered.contains(*path) {
                continue;
            }
            out.entry(p.clone()).or_default().push(Edge{source:site.owner.clone(),target:target.clone(),kind:"references".into(),line:Some(site.line),column:Some(site.col),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"csharp-declared-type-slot","runtimeVerified":false})});
        }
    }
    out
}

pub(super) fn qualified_edges(
    units: &BTreeMap<String, Unit>,
    scopes: &BTreeMap<String, String>,
    admitted: &BTreeSet<String>,
    omissions: &crate::corpus::CsharpOmissions,
    authority: &crate::corpus::CsharpAuthority,
    covered: &BTreeSet<&str>,
) -> BTreeMap<String, Vec<Edge>> {
    qualified::edges(units, scopes, admitted, omissions, authority, covered)
}
