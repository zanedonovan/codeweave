//! Resolve an application of an inherited value to its *local let binding*.
//! This does not resolve or evaluate the object from which the value was inherited.
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn point(n: Node<'_>, src: &str) -> (u32, u32) {
    let p = n.start_position();
    let b = n.start_byte();
    (
        p.row as u32 + 1,
        src[b - p.column..b].encode_utf16().count() as u32,
    )
}
#[derive(Default)]
struct Frame<'a> {
    // An ordinary local binding, another inherit or a duplicate blocks proof.
    names: BTreeMap<&'a str, Vec<Option<&'a str>>>,
    unknown: bool,
}
fn frame<'a>(
    n: Node<'_>,
    src: &'a str,
    ids: &BTreeMap<(&'a str, u32, u32), Vec<&'a str>>,
) -> Frame<'a> {
    let mut out = Frame::default();
    let Some(set) = kids(n).find(|n| n.kind() == "binding_set") else {
        return out;
    };
    for k in kids(set) {
        match k.kind() {
            "inherit" | "inherit_from" => {
                let Some(attrs) = kids(k).find(|n| n.kind() == "inherited_attrs") else {
                    out.unknown = true;
                    continue;
                };
                for a in kids(attrs) {
                    let name = &src[a.byte_range()];
                    if a.kind() != "identifier" {
                        out.unknown = true;
                        continue;
                    }
                    let (l, c) = point(a, src);
                    let id = (k.kind() == "inherit_from")
                        .then(|| ids.get(&(name, l, c)))
                        .flatten()
                        .and_then(|v| match v.as_slice() {
                            [id] => Some(*id),
                            _ => None,
                        });
                    out.names.entry(name).or_default().push(id);
                }
            }
            "binding" => {
                if let Some(first) = k
                    .child_by_field_name("attrpath")
                    .and_then(|a| kids(a).next())
                    .filter(|a| a.kind() == "identifier")
                {
                    out.names
                        .entry(&src[first.byte_range()])
                        .or_default()
                        .push(None);
                } else {
                    out.unknown = true
                }
            }
            _ => out.unknown = true,
        }
    }
    out
}
pub(super) fn edges(f: &GraphFile, src: &str) -> Vec<Edge> {
    if f.language != "nix" || !src.contains("inherit") {
        return vec![];
    }
    let mut ids = BTreeMap::new();
    for n in f.nodes.iter().filter(|n| n.kind == "variable") {
        ids.entry((n.name.as_str(), n.start_line, n.start_column))
            .or_insert_with(Vec::new)
            .push(n.id.as_str());
    }
    if ids.is_empty() {
        return vec![];
    }
    let mut parser = Parser::new();
    let Some(tree) = cg_kernel::grammar_for("nix")
        .and_then(|g| parser.set_language(&g).ok())
        .and_then(|_| parser.parse(src, None))
        .filter(|t| !t.root_node().has_error())
    else {
        return vec![];
    };
    let root = tree.root_node();
    let mut scopes = BTreeMap::new();
    let mut stack = vec![root];
    let mut lambdas = BTreeMap::<usize, BTreeSet<&str>>::new();
    while let Some(n) = stack.pop() {
        stack.extend(kids(n));
        if n.kind() == "let_expression" || n.kind() == "rec_attrset_expression" {
            scopes.insert(n.id(), frame(n, src, &ids));
        }
        if n.kind() == "function_expression" {
            let body = n.child_by_field_name("body").or_else(|| kids(n).last());
            let mut vars: Vec<_> = kids(n).filter(|c| Some(*c) != body).collect();
            let names = lambdas.entry(n.id()).or_default();
            while let Some(p) = vars.pop() {
                if p.kind() == "identifier" {
                    names.insert(&src[p.byte_range()]);
                } else {
                    vars.extend(kids(p));
                }
            }
        }
    }
    let mut out = vec![];
    for (i, off) in crate::lexical::reference_positions(
        src,
        f.references
            .iter()
            .enumerate()
            .filter(|(_, r)| r.reference_kind == "calls"),
    ) {
        let r = &f.references[i];
        let Some(token) = root
            .descendant_for_byte_range(off, off + 1)
            .filter(|n| n.kind() == "identifier" && &src[n.byte_range()] == r.reference_name)
        else {
            continue;
        };
        let variable = token
            .parent()
            .filter(|n| n.kind() == "variable_expression")
            .unwrap_or(token);
        if !variable.parent().is_some_and(|p| {
            p.kind() == "apply_expression" && p.child_by_field_name("function") == Some(variable)
        }) {
            continue;
        }
        let mut a = token.parent();
        let mut count = 0;
        while let Some(n) = a {
            count += 1;
            if count > 128
                || n.kind() == "with_expression"
                || lambdas
                    .get(&n.id())
                    .is_some_and(|v| v.contains(r.reference_name.as_str()))
            {
                break;
            }
            if let Some(frame) = scopes.get(&n.id()) {
                if frame.unknown {
                    break;
                }
                if let Some(defs) = frame.names.get(r.reference_name.as_str()) {
                    if let [Some(id)] = defs.as_slice() {
                        out.push(Edge{source:r.from_node_id.clone(),target:(*id).into(),kind:"calls".into(),line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"nix-local-inherited-binding","runtimeTargetVerified":false})});
                    }
                    break;
                }
            }
            a = n.parent();
        }
    }
    out
}
