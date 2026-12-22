//! Same-unit, read-only Pascal constant navigation. The pinned extractor records
//! declarations but not reads. No local constants, compiler directives, member
//! selection, arbitrary expressions or other units are joined by spelling.
use crate::factory_sites::{children, exact_one, tree, Sites};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
fn atom(n: Node<'_>, src: &str) -> Option<String> {
    (n.kind() == "identifier" && src[n.byte_range()].is_ascii())
        .then(|| src[n.byte_range()].to_ascii_lowercase())
}
fn available(n: Node<'_>) -> bool {
    n.parent().is_some_and(|p| {
        p.kind() == "declConsts"
            && p.parent().is_some_and(|p| {
                matches!(p.kind(), "interface" | "implementation")
                    && p.parent().is_some_and(|p| p.kind() == "unit")
            })
    })
}
fn read(n: Node<'_>) -> bool {
    let Some(p) = n.parent() else { return false };
    // Only syntactically unambiguous scalar read positions. In particular no
    // assignment LHS, field selector, address-of, var/out parameter or callee.
    match p.kind() {
        "assignment" => p.child_by_field_name("rhs") == Some(n),
        "exprBinary" => {
            p.child_by_field_name("rhs") == Some(n) || p.child_by_field_name("lhs") == Some(n)
        }
        "ifElse" => p.child_by_field_name("condition") == Some(n),
        _ => false,
    }
}
pub(crate) fn reads(f: &GraphFile, src: &str) -> Vec<Edge> {
    if f.language != "pascal"
        || !f.nodes.iter().any(|n| n.kind == "constant")
        || src.contains("{$")
        || src.contains("(*$")
    {
        return vec![];
    }
    let Some(t) = tree("pascal", src) else {
        return vec![];
    };
    let Some(unit) = exact_one(children(t.root_node()).filter(|n| n.kind() == "unit")) else {
        return vec![];
    };
    let anchor = Sites::new(f, src);
    let mut constants = BTreeMap::new();
    let mut veto = BTreeSet::new();
    let mut bodies = vec![];
    let mut stack = vec![unit];
    while let Some(n) = stack.pop() {
        if n.kind() == "defProc" && n.parent().is_some_and(|p| p.kind() == "implementation") {
            if let (Some(h), Some(b)) = (
                n.child_by_field_name("header"),
                n.child_by_field_name("body"),
            ) {
                if let Some(id) = anchor.id(h, src) {
                    bodies.push((id, b));
                }
            }
        }
        if n.kind().starts_with("decl") {
            for i in 0..n.child_count() {
                if n.field_name_for_child(i as u32) != Some("name") {
                    continue;
                }
                let Some(name) = n.child(i).and_then(|x| atom(x, src)) else {
                    continue;
                };
                if n.kind() == "declConst" && available(n) {
                    let spelling = &src[n.child(i).expect("named declaration field").byte_range()];
                    if spelling.len() < 3
                        || !spelling
                            .bytes()
                            .any(|b| b.is_ascii_uppercase() || b == b'_')
                    {
                        veto.insert(name);
                        continue;
                    }
                    if let Some(id) = anchor.id(n, src) {
                        if constants.insert(name.clone(), id).is_some() {
                            veto.insert(name);
                        }
                    } else {
                        veto.insert(name);
                    }
                } else {
                    veto.insert(name);
                }
            }
        }
        stack.extend(children(n));
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for (from, body) in bodies {
        let mut todo = vec![body];
        while let Some(n) = todo.pop() {
            if matches!(n.kind(), "defProc" | "declProc" | "with") {
                continue;
            }
            if let Some(k) = atom(n, src) {
                if read(n) && !veto.contains(&k) {
                    if let Some(&to) = constants.get(&k) {
                        if seen.insert((from, to)) {
                            let p = n.start_position();
                            let b = n.start_byte();
                            let column = src[b - p.column..b].encode_utf16().count() as u32;
                            let metadata = serde_json::json!({"valueRef": true, "basis": "pascal-unit-const-read"});
                            out.push(Edge {
                                source: from.into(),
                                target: to.into(),
                                kind: "references".into(),
                                line: Some((p.row + 1) as u32),
                                column: Some(column),
                                provenance: "tree-sitter".into(),
                                metadata,
                            });
                        }
                    }
                }
            } else {
                todo.extend(children(n).collect::<Vec<_>>().into_iter().rev());
            }
        }
    }
    out
}
