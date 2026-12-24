//! A Go compiler definition must land on an existing, uniquely anchored
//! declaration identifier, not on a same-spelled use in its body.
use crate::factory_sites::{children, text, tree};
use crate::go_invocations::Callees;
use cg_core::{GraphFile, Node as GraphNode};
use std::collections::BTreeMap;
use tree_sitter::Node;

type Span = (usize, usize, usize);

#[derive(Default)]
pub(super) struct Syntax {
    pub names: BTreeMap<Span, Name>,
    pub calls: Callees,
}

pub(super) struct Name {
    pub id: String,
    pub shape: &'static str,
}

fn span(n: Node<'_>) -> Option<Span> {
    let (a, z) = (n.start_position(), n.end_position());
    (a.row == z.row && a.column < z.column).then_some((a.row, a.column, z.column))
}

fn compatible(decl: &str, kind: &str) -> Option<&'static str> {
    match (decl, kind) {
        ("function_declaration", "function") | ("method_declaration", "method") => Some("method"),
        // scip-go 0.2.10 emits a term for a directly declared interface
        // method (Payer#Pay.), distinct from concrete receiver methods.
        ("method_elem" | "method_spec", "method") => Some("term"),
        ("type_spec" | "type_alias", "struct" | "interface" | "type_alias") => Some("type"),
        ("var_spec", "variable") | ("const_spec", "constant") => Some("term"),
        _ => None,
    }
}

/// Only source-file declarations (and the direct members of a named
/// interface) are admitted. A local declaration is never a package symbol.
fn add<'t>(out: &mut Vec<(Node<'t>, Node<'t>)>, d: Node<'t>) {
    let n = d.child_by_field_name("name").or_else(|| {
        matches!(d.kind(), "method_elem" | "method_spec")
            .then(|| children(d).next())
            .flatten()
    });
    if let Some(n) = n.filter(|n| {
        matches!(
            n.kind(),
            "identifier" | "type_identifier" | "field_identifier"
        )
    }) {
        out.push((d, n));
    }
}

fn declarations(root: Node<'_>) -> Vec<(Node<'_>, Node<'_>)> {
    let mut out = Vec::new();
    for top in children(root) {
        match top.kind() {
            "function_declaration" | "method_declaration" => add(&mut out, top),
            "type_declaration" => {
                for decl in children(top).filter(|n| matches!(n.kind(), "type_spec" | "type_alias"))
                {
                    add(&mut out, decl);
                    if let Some(iface) = decl
                        .child_by_field_name("type")
                        .filter(|n| decl.kind() == "type_spec" && n.kind() == "interface_type")
                    {
                        for member in children(iface)
                            .filter(|n| matches!(n.kind(), "method_elem" | "method_spec"))
                        {
                            add(&mut out, member);
                        }
                    }
                }
            }
            "var_declaration" | "const_declaration" => {
                let specs = children(top).flat_map(|n| {
                    if n.kind() == "var_spec_list" {
                        children(n).collect::<Vec<_>>()
                    } else {
                        vec![n]
                    }
                });
                for spec in specs.filter(|n| matches!(n.kind(), "var_spec" | "const_spec")) {
                    // The current extractor only provides a graph row for
                    // the first name of a spec. Other names have no row.
                    add(&mut out, spec);
                }
            }
            _ => {}
        }
    }
    out
}

pub(super) fn inspect(f: &GraphFile, src: &str) -> Syntax {
    let Some(t) = tree("go", src) else {
        return Syntax::default();
    };
    let mut ids = BTreeMap::<&str, usize>::new();
    for n in &f.nodes {
        *ids.entry(&n.id).or_default() += 1;
    }
    let mut anchors = BTreeMap::<(usize, &str), Vec<&GraphNode>>::new();
    for (i, p) in crate::lexical::positioned_offsets(
        src,
        f.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| !matches!(n.kind.as_str(), "file" | "import"))
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &f.nodes[i];
        anchors.entry((p, &n.name)).or_default().push(n);
    }
    let mut names = BTreeMap::<Span, Vec<Name>>::new();
    for (decl, name) in declarations(t.root_node()) {
        let spelling = text(name, src);
        if spelling == "_" {
            continue;
        }
        let Some([node]) = anchors
            .get(&(decl.start_byte(), spelling))
            .map(Vec::as_slice)
        else {
            continue;
        };
        let Some(shape) = compatible(decl.kind(), &node.kind) else {
            continue;
        };
        if ids.get(node.id.as_str()) != Some(&1) {
            continue;
        }
        if let Some(s) = span(name) {
            names.entry(s).or_default().push(Name {
                id: node.id.clone(),
                shape,
            });
        }
    }
    Syntax {
        names: names
            .into_iter()
            .filter_map(|(s, mut rows)| (rows.len() == 1).then(|| (s, rows.pop().unwrap())))
            .collect(),
        calls: Callees::from_tree(&t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn positions(src: &str, row: usize, word: &str) -> Vec<Span> {
        src.lines()
            .nth(row)
            .unwrap()
            .match_indices(word)
            .map(|(col, name)| (row, col, col + name.len()))
            .collect()
    }

    #[test]
    fn exact_go_declarations_are_unique_and_not_local_or_body_use() {
        let s = "package p\r\ntype Wallet struct{}\r\ntype Peer struct{}\r\ntype Payer interface { Pay(int) int }\r\ntype Token int\r\nfunc (w Wallet) Pay(x int) int { return w.Pay(x) }\r\nfunc (Peer) Pay(x int) int { return x }\r\nconst RATE = 3\r\nvar Callback = Scalar\r\nfunc Scalar(x int) int { return Scalar(x) }\r\nfunc Local() { var RATE = 4; _ = RATE }\r\n";
        let f = cg_extract::extract("test.go", s, "go").unwrap();
        let checked = inspect(&f, s);
        let wallet = positions(s, 5, "Pay");
        let peer = positions(s, 6, "Pay")[0];
        let iface = positions(s, 3, "Pay")[1];
        for (row, word, shape) in [
            (1, "Wallet", "type"),
            (2, "Peer", "type"),
            (3, "Payer", "type"),
            (4, "Token", "type"),
            (5, "Pay", "method"),
            (6, "Pay", "method"),
            (7, "RATE", "term"),
            (8, "Callback", "term"),
            (9, "Scalar", "method"),
            (10, "Local", "method"),
        ] {
            let at = positions(s, row, word)[0];
            assert_eq!(
                checked.names.get(&at).map(|d| d.shape),
                Some(shape),
                "{row} {word}"
            );
        }
        assert_eq!(checked.names[&iface].shape, "term");
        assert_ne!(checked.names[&wallet[0]].id, checked.names[&peer].id);
        assert_ne!(checked.names[&wallet[0]].id, checked.names[&iface].id);
        assert!(!checked.names.contains_key(&wallet[1]));
        assert!(!checked.names.contains_key(&positions(s, 9, "Scalar")[1]));
        assert!(positions(s, 10, "RATE")
            .iter()
            .all(|p| !checked.names.contains_key(p)));

        let mut dup = f.clone();
        let n = f
            .nodes
            .iter()
            .find(|n| n.id == checked.names[&wallet[0]].id)
            .unwrap();
        dup.nodes.push(n.clone());
        assert!(!inspect(&dup, s).names.contains_key(&wallet[0]));
        dup.nodes.last_mut().unwrap().id.push_str("-other");
        assert!(!inspect(&dup, s).names.contains_key(&wallet[0]));

        // The first anchor is still unique; a repeated ID at a different
        // anchor cannot authorize a second row or the original declaration.
        let mut dup_id = f.clone();
        let other = f
            .nodes
            .iter()
            .find(|n| n.id == checked.names[&peer].id)
            .unwrap();
        let mut moved = n.clone();
        moved.start_line = other.start_line;
        moved.start_column = other.start_column;
        dup_id.nodes.push(moved);
        let found = inspect(&dup_id, s);
        assert!(!found.names.contains_key(&wallet[0]));
        assert!(!found.names.contains_key(&peer));
        assert!(found.names.contains_key(&iface));

        let mut wrong_kind = f.clone();
        wrong_kind
            .nodes
            .iter_mut()
            .find(|row| row.id == n.id)
            .unwrap()
            .kind = "variable".into();
        assert!(!inspect(&wrong_kind, s).names.contains_key(&wallet[0]));
        let invalid = inspect(&f, "package p\nfunc broken(");
        assert!(invalid.names.is_empty());
        assert!(!invalid
            .calls
            .contains("method", wallet[1].0, wallet[1].1, wallet[1].2));
    }
}
