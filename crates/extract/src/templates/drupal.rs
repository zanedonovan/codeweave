//! Drupal route syntax. Read direct structural fields only; scalars never become mappings.
use super::Writer;
use std::collections::BTreeMap;
use tree_sitter::{Node, Parser};
fn members(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut xs = members(n);
    let x = xs.next()?;
    xs.next().is_none().then_some(x)
}
fn scalar<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let x = only(n)?;
    let t = &s[x.byte_range()];
    let value = match x.kind() {
        "plain_scalar" => t,
        "single_quote_scalar" if !t[1..t.len() - 1].contains('\'') => &t[1..t.len() - 1],
        "double_quote_scalar" if !t.contains('\\') => &t[1..t.len() - 1],
        _ => return None,
    };
    (value.len() <= 1024 && !value.is_empty() && !value.chars().any(char::is_control))
        .then_some(value)
}
type Fields<'s, 't> = BTreeMap<&'s str, (Node<'t>, Node<'t>)>;
fn mapping<'s, 't>(n: Node<'t>, s: &'s str) -> Option<Fields<'s, 't>> {
    let map = only(n)?;
    if !matches!(map.kind(), "block_mapping" | "flow_mapping") {
        return None;
    }
    let mut out = BTreeMap::new();
    for p in members(map) {
        if !matches!(p.kind(), "block_mapping_pair" | "flow_pair") {
            return None;
        }
        let k = p.child_by_field_name("key")?;
        let key = scalar(k, s)?;
        if !key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
            || out.len() >= 1024
            || out
                .insert(key, (k, p.child_by_field_name("value")?))
                .is_some()
        {
            return None;
        }
    }
    Some(out)
}
pub(super) fn extract(w: &mut Writer<'_>) {
    let mut p = Parser::new();
    if p.set_language(&tree_sitter_yaml::LANGUAGE.into()).is_err() {
        return;
    }
    let Some(t) = p.parse(w.src, None) else {
        return;
    };
    let root = t.root_node();
    if root.has_error() {
        return;
    }
    let Some(doc) = only(root).filter(|n| n.kind() == "document") else {
        return;
    };
    let Some(routes) = only(doc).and_then(|n| mapping(n, w.src)) else {
        return;
    };
    for (key, (key_node, val)) in routes {
        let Some(fields) = mapping(val, w.src) else {
            continue;
        };
        let Some(path) = fields
            .get("path")
            .and_then(|v| scalar(v.1, w.src))
            .filter(|p| p.starts_with('/') && !p.chars().any(char::is_whitespace))
        else {
            continue;
        };
        let name = if let Some((_, m)) = fields.get("methods") {
            let Some(sequence) = only(*m).filter(|n| n.kind() == "flow_sequence") else {
                continue;
            };
            let verbs: Option<Vec<_>> = members(sequence)
                .map(|n| {
                    scalar(n, w.src).map(str::to_ascii_uppercase).filter(|v| {
                        matches!(
                            v.as_str(),
                            "GET"
                                | "POST"
                                | "PUT"
                                | "DELETE"
                                | "HEAD"
                                | "PATCH"
                                | "OPTIONS"
                                | "TRACE"
                                | "CONNECT"
                        )
                    })
                })
                .collect();
            let Some(v) = verbs.filter(|v| !v.is_empty()) else {
                continue;
            };
            format!("{path} [{}]", v.join(","))
        } else {
            path.to_owned()
        };
        let Some(defaults) = fields
            .get("defaults")
            .map_or_else(|| Some(BTreeMap::new()), |v| mapping(v.1, w.src))
        else {
            continue;
        };
        let at = key_node.start_byte();
        let id = cg_kernel::node_id(w.path, "route", &name, w.pos(at).0);
        let owner = w.node("route", &name, format!("{}::{key}", w.path), id, at..at);
        let handlers: Vec<_> = defaults
            .iter()
            .filter(|(k, _)| {
                matches!(
                    **k,
                    "_controller" | "_form" | "_entity_form" | "_entity_list" | "_entity_view"
                )
            })
            .collect();
        if let [(kind, (_, v))] = handlers.as_slice() {
            if let Some(h) = scalar(*v, w.src) {
                w.stored(&owner).metadata["drupalHandlerKind"] = serde_json::json!(kind);
                w.reference(&owner, h, "references", at);
            }
        }
    }
}
