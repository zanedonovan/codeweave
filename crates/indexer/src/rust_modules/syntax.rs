//! Collect root items and precise lexical use sites. No macro expansion or cfg evaluation.
use super::{ident, Def, Entry, Item, Site, Unit, Vis};
use cg_core::GraphFile;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn name(n: Node<'_>, s: &str) -> Option<String> {
    let s = text(n, s);
    ident(s).then(|| s.to_string())
}
fn parts(n: Node<'_>, s: &str) -> Option<Vec<String>> {
    match n.kind() {
        "scoped_identifier" | "scoped_type_identifier" => {
            let mut p = parts(n.child_by_field_name("path")?, s)?;
            p.push(name(n.child_by_field_name("name")?, s)?);
            Some(p)
        }
        "crate" | "self" | "super" | "identifier" | "type_identifier" => Some(vec![name(n, s)?]),
        _ => None,
    }
}
fn use_tree(
    n: Node<'_>,
    s: &str,
    prefix: &[String],
    alias: Option<String>,
    out: &mut Vec<(String, Vec<String>, usize)>,
) {
    match n.kind() {
        "scoped_use_list" => {
            let Some(v) = n.child_by_field_name("path").and_then(|n| parts(n, s)) else {
                return;
            };
            let Some(list) = n.child_by_field_name("list") else {
                return;
            };
            let mut p = prefix.to_vec();
            p.extend(v);
            use_tree(list, s, &p, alias, out)
        }
        "use_list" => {
            for c in kids(n) {
                use_tree(c, s, prefix, None, out)
            }
        }
        "use_as_clause" => {
            if let (Some(p), Some(a)) = (
                n.child_by_field_name("path"),
                n.child_by_field_name("alias").and_then(|n| name(n, s)),
            ) {
                use_tree(p, s, prefix, Some(a), out)
            }
        }
        "identifier" | "scoped_identifier" | "self" | "crate" | "super" => {
            let Some(v) = parts(n, s) else { return };
            let mut p = prefix.to_vec();
            p.extend(v);
            if p.len() > 1 && p.last().is_some_and(|x| x == "self") {
                p.pop();
            }
            if let Some(local) = alias.or_else(|| p.last().cloned()) {
                out.push((local, p, n.start_byte()));
            }
        }
        _ => (),
    }
}
fn visibility(n: Node<'_>, s: &str) -> Vis {
    let Some(v) = kids(n).find(|c| c.kind() == "visibility_modifier") else {
        return Vis::Private;
    };
    match text(v, s).split_whitespace().collect::<String>().as_str() {
        "pub" => Vis::Public,
        "pub(crate)" => Vis::Crate,
        "pub(super)" => Vis::Parent,
        "pub(self)" => Vis::Private,
        _ => Vis::Unknown,
    }
}
fn benign_attr(n: Node<'_>, s: &str) -> bool {
    let Some(attr) = kids(n).find(|x| x.kind() == "attribute") else {
        return false;
    };
    // A qualified path, or a longer identifier starting with a builtin's name,
    // is not a builtin attribute.
    let Some(key) = kids(attr).next().filter(|x| x.kind() == "identifier") else {
        return false;
    };
    matches!(
        text(key, s),
        "derive"
            | "allow"
            | "warn"
            | "deny"
            | "forbid"
            | "doc"
            | "inline"
            | "test"
            | "must_use"
            | "repr"
    )
}
fn has_attr(n: Node<'_>, s: &str) -> bool {
    let mut prev = n.prev_named_sibling();
    while let Some(v) = prev {
        if v.is_extra() {
            prev = v.prev_named_sibling();
            continue;
        }
        if v.kind() != "attribute_item" {
            break;
        }
        if !benign_attr(v, s) {
            return true;
        }
        prev = v.prev_named_sibling();
    }
    false
}
fn pattern(n: Node<'_>, s: &str, out: &mut BTreeSet<String>) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "identifier" | "shorthand_field_identifier" | "self"
        ) {
            out.insert(text(n, s).into());
        } else {
            stack.extend(kids(n));
        }
    }
}
fn point(s: &str, n: Node<'_>) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        s[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn in_function(
    root: Node<'_>,
    s: &str,
    sites: &BTreeMap<(u32, u32), Vec<usize>>,
    out: &mut Unit,
    refs: &[cg_core::Reference],
) {
    let mut stack = vec![root];
    let mut shadow = BTreeSet::new();
    let mut calls = Vec::new();
    while let Some(n) = stack.pop() {
        if n != root
            && matches!(
                n.kind(),
                "function_item"
                    | "const_item"
                    | "static_item"
                    | "mod_item"
                    | "type_item"
                    | "struct_item"
                    | "enum_item"
                    | "trait_item"
                    | "union_item"
            )
        {
            if let Some(name) = n.child_by_field_name("name") {
                shadow.insert(text(name, s).into());
            }
            continue;
        }
        // An unknown conditional declaration can still shadow a type. We will not emit
        // calls from conditional statements, but a conditional local import always vetoes.
        if n != root && n.kind() != "use_declaration" && has_attr(n, s) {
            continue;
        }
        match n.kind() {
            "type_parameter" | "const_parameter" => {
                if let Some(id) = n.child_by_field_name("name") {
                    shadow.insert(text(id, s).into());
                }
            }
            "closure_parameters" => pattern(n, s, &mut shadow),
            "let_declaration" | "let_condition" | "parameter" | "for_expression" | "match_arm" => {
                if let Some(p) = n.child_by_field_name("pattern") {
                    pattern(p, s, &mut shadow)
                }
            }
            "use_declaration" => {
                if let Some(arg) = n.child_by_field_name("argument") {
                    let mut items = vec![];
                    use_tree(arg, s, &[], None, &mut items);
                    shadow.extend(items.into_iter().map(|t| t.0));
                    if text(arg, s).contains('*') {
                        return;
                    }
                }
                continue;
            }
            "call_expression" => {
                if let Some(f) = n.child_by_field_name("function") {
                    let has_type_arguments = f.kind() == "generic_function";
                    let f = if has_type_arguments {
                        f.child_by_field_name("function").unwrap_or(f)
                    } else {
                        f
                    };
                    if let Some(p) = parts(f, s) {
                        if let Some(rows) = sites.get(&point(s, f)) {
                            for i in rows {
                                if refs[*i].reference_name == p.join("::") {
                                    let argc = n
                                        .child_by_field_name("arguments")
                                        .filter(|a| {
                                            !has_type_arguments
                                                && !kids(*a).any(|x| x.kind() == "attribute_item")
                                        })
                                        .map(|a| kids(a).count());
                                    calls.push((*i, p.clone(), argc))
                                }
                            }
                        }
                    }
                }
            }
            "macro_invocation" | "token_tree" => continue,
            _ => (),
        }
        stack.extend(kids(n))
    }
    for (i, p, argc) in calls {
        if !shadow.contains(&p[0]) {
            let mut site = Site::from_ref(&refs[i], p, false);
            site.argc = argc;
            out.sites.push(site);
        }
    }
}
fn members(
    n: Node<'_>,
    s: &str,
    defs: &BTreeMap<(&str, u32), Vec<&cg_core::Node>>,
    out: &mut Unit,
) {
    if n.child_by_field_name("trait").is_some() {
        return;
    }
    let Some(body) = n.child_by_field_name("body") else {
        return;
    };
    let owner = n.child_by_field_name("type").and_then(|x| parts(x, s));
    let regular = owner.is_some()
        && !has_attr(n, s)
        && n.child_by_field_name("type_parameters").is_none()
        && !kids(n).any(|x| x.kind() == "where_clause");
    for method in kids(body).filter(|m| m.kind() == "function_item") {
        let Some(name) = method.child_by_field_name("name").and_then(|x| name(x, s)) else {
            continue;
        };
        let params = method.child_by_field_name("parameters");
        let args = params
            .map(|p| kids(p).collect::<Vec<_>>())
            .unwrap_or_default();
        let static_fn = regular
            && !has_attr(method, s)
            && params.is_some()
            && method.child_by_field_name("type_parameters").is_none()
            && !kids(method).any(|x| x.kind() == "where_clause")
            && args.iter().all(|p| {
                p.kind() == "parameter"
                    && !kids(*p).any(|x| x.kind() == "attribute_item")
                    && p.child_by_field_name("pattern")
                        .is_some_and(|x| x.kind() != "self")
            });
        let (line, col) = point(s, method);
        let target = static_fn
            .then(|| {
                let candidates = defs.get(&(name.as_str(), line))?;
                let mut matched = candidates.iter().filter(|v| {
                    v.kind == "method"
                        && v.start_column == col
                        && v.end_line == method.end_position().row as u32 + 1
                });
                let raw = matched.next()?;
                if matched.next().is_some() {
                    return None;
                }
                Some((
                    Def {
                        ordinary_arity: None,
                        id: raw.id.clone(),
                        kind: raw.kind.clone(),
                    },
                    args.len(),
                ))
            })
            .flatten();
        out.members.push(super::associated::Member {
            owner: owner.clone(),
            name,
            vis: visibility(method, s),
            target,
        });
    }
}

pub(super) fn scan(f: &GraphFile, s: &str, root: Node<'_>) -> Unit {
    let mut out = Unit::default();
    out.standalone_opaque = kids(root).any(|n| {
        matches!(
            n.kind(),
            "attribute_item" | "inner_attribute_item" | "macro_definition" | "macro_invocation"
        ) || (n.kind() == "expression_statement" && kids(n).any(|k| k.kind() == "macro_invocation"))
    });
    let mut defs = BTreeMap::<(&str, u32), Vec<_>>::new();
    for n in &f.nodes {
        defs.entry((&n.name, n.start_line)).or_default().push(n);
    }
    let mut sites = BTreeMap::<(u32, u32), Vec<usize>>::new();
    for (i, r) in f.references.iter().enumerate() {
        if r.reference_kind == "calls" {
            sites.entry((r.line, r.column)).or_default().push(i);
        }
    }
    let file_id = f
        .nodes
        .iter()
        .find(|n| n.kind == "file")
        .map(|n| n.id.as_str())
        .unwrap_or("");
    if kids(root).any(|n| n.kind() == "inner_attribute_item" && !benign_attr(n, s)) {
        out.opaque = true;
        return out;
    }
    for n in kids(root) {
        let vis = visibility(n, s);
        let blocked = has_attr(n, s);
        let named = n.child_by_field_name("name").and_then(|n| name(n, s));
        let symbol = match n.kind() {
            "extern_crate_declaration" => {
                if let Some(k) = n
                    .child_by_field_name("alias")
                    .or_else(|| n.child_by_field_name("name"))
                    .and_then(|v| name(v, s))
                {
                    out.entries.entry(k).or_default().push(Entry {
                        vis,
                        item: Item::Opaque,
                    });
                }
                continue;
            }
            "use_declaration" => {
                if let Some(a) = n.child_by_field_name("argument") {
                    let mut vs = vec![];
                    use_tree(a, s, &[], None, &mut vs);
                    for (local, p, off) in vs {
                        let leaf = root.descendant_for_byte_range(off, off + 1).unwrap_or(n);
                        let (line, col) = point(s, leaf);
                        if !blocked && !file_id.is_empty() {
                            out.sites.push(Site {
                                kind: "imports".into(),
                                src: file_id.into(),
                                path: p.clone(),
                                line,
                                col,
                                direct: true,
                                argc: None,
                            })
                        }
                        out.entries.entry(local).or_default().push(Entry {
                            vis,
                            item: if blocked { Item::Opaque } else { Item::Use(p) },
                        });
                    }
                }
                continue;
            }
            "mod_item" => Some(if blocked || n.child_by_field_name("body").is_some() {
                Item::Opaque
            } else {
                Item::Module
            }),
            "function_item" | "struct_item" | "enum_item" | "trait_item" | "type_item"
            | "const_item" | "static_item" | "union_item" => {
                if !blocked && n.kind() == "function_item" {
                    in_function(n, s, &sites, &mut out, &f.references)
                }
                Some(
                    if let Some([node]) = named
                        .as_ref()
                        .and_then(|v| defs.get(&(v.as_str(), n.start_position().row as u32 + 1)))
                        .map(Vec::as_slice)
                        .filter(|_| !blocked)
                    {
                        Item::Decl(Def {
                            ordinary_arity: if n.kind() == "function_item"
                                && n.child_by_field_name("type_parameters").is_none()
                                && !kids(n).any(|x| {
                                    matches!(x.kind(), "where_clause" | "function_modifiers")
                                }) {
                                n.child_by_field_name("parameters").and_then(|p| {
                                    kids(p)
                                        .all(|arg| {
                                            arg.kind() == "parameter"
                                                && !kids(arg).any(|v| v.kind() == "attribute_item")
                                        })
                                        .then(|| kids(p).count())
                                })
                            } else {
                                None
                            },
                            id: node.id.clone(),
                            kind: node.kind.clone(),
                        })
                    } else {
                        Item::Opaque
                    },
                )
            }
            "impl_item" => {
                members(n, s, &defs, &mut out);
                if blocked || n.child_by_field_name("type_parameters").is_some() {
                    continue;
                }
                if let Some(body) = n.child_by_field_name("body") {
                    for m in kids(body).filter(|m| m.kind() == "function_item" && !has_attr(*m, s))
                    {
                        in_function(m, s, &sites, &mut out, &f.references);
                    }
                }
                continue;
            }
            _ => None,
        };
        if let (Some(k), Some(v)) = (named, symbol) {
            out.entries
                .entry(k)
                .or_default()
                .push(Entry { item: v, vis });
        }
    }
    out
}
