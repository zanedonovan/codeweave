//! Compiler definitions can bind only a real declaration identifier. An enclosing
//! class/method span is not enough: a nested use or quoted string can spell its name.
use super::rust_names::Names;
use crate::factory_sites::{children, text, tree};
use cg_core::GraphFile;
use std::collections::{BTreeMap, BTreeSet};

type Span = (usize, usize, usize);
#[derive(Default)]
pub(super) struct Syntax {
    pub names: Names,
    pub calls: BTreeSet<Span>,
    pub imports: Vec<super::covered_imports::Site>,
}
fn call_name(n: cg_kernel::ts::Node<'_>) -> Option<cg_kernel::ts::Node<'_>> {
    if n.kind() != "call_expression" || n.child_by_field_name("arguments")?.kind() != "arguments" {
        return None;
    }
    let mut f = n.child_by_field_name("function")?;
    while f.kind() == "parenthesized_expression" {
        f = children(f).next()?
    }
    match f.kind() {
        "identifier" | "super" => Some(f),
        "member_expression" => f.child_by_field_name("property").filter(|p| {
            matches!(
                p.kind(),
                "property_identifier" | "private_property_identifier"
            )
        }),
        _ => None,
    }
}
pub(super) fn inspect(f: &GraphFile, src: &str) -> Syntax {
    let Some(t) = tree(&f.language, src) else {
        return Syntax::default();
    };
    let mut anchors = BTreeMap::<(usize, &str), Vec<&str>>::new();
    for (i, p) in crate::lexical::positioned_offsets(
        src,
        f.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind != "file" && n.kind != "import")
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &f.nodes[i];
        anchors.entry((p, &n.name)).or_default().push(&n.id);
    }
    let mut todo = vec![t.root_node()];
    let mut result = Syntax {
        imports: super::covered_imports::sites(t.root_node(), src),
        ..Default::default()
    };
    while let Some(n) = todo.pop() {
        todo.extend(children(n));
        if let Some(id) = call_name(n) {
            let (a, z) = (id.start_position(), id.end_position());
            if a.row == z.row {
                result.calls.insert((a.row, a.column, z.column));
            }
        }
        if !matches!(
            n.kind(),
            "class_declaration"
                | "abstract_class_declaration"
                | "class"
                | "function_declaration"
                | "generator_function_declaration"
                | "function_signature"
                | "method_definition"
                | "method_signature"
                | "abstract_method_signature"
                | "interface_declaration"
                | "type_alias_declaration"
                | "enum_declaration"
                | "enum_assignment"
                | "public_field_definition"
                | "field_definition"
                | "property_signature"
                | "variable_declarator"
        ) {
            continue;
        }
        let Some(id) = n.child_by_field_name("name") else {
            continue;
        };
        if !matches!(
            id.kind(),
            "identifier"
                | "property_identifier"
                | "type_identifier"
                | "private_property_identifier"
        ) {
            continue;
        }
        let spelling = text(id, src);
        let mut coords = vec![n.start_byte()];
        let mut carrier = n;
        if n.kind() == "variable_declarator" {
            // The TS extractor anchors a variable's direct arrow to the RHS.
            // Its compiler definition still denotes the LHS identifier.
            if let Some(rhs) = n.child_by_field_name("value").filter(|v| {
                v.kind() == "arrow_function"
                    || (v.kind() == "function_expression"
                        && v.child_by_field_name("name").is_none())
            }) {
                coords.push(rhs.start_byte());
            }
            if let Some(p) = n.parent().filter(|p| {
                matches!(p.kind(), "lexical_declaration" | "variable_declaration")
                    && children(*p)
                        .filter(|x| x.kind() == "variable_declarator")
                        .count()
                        == 1
            }) {
                coords.push(p.start_byte());
                carrier = p;
            }
        }
        if let Some(p) = carrier.parent().filter(|p| {
            p.kind() == "export_statement" && p.child_by_field_name("declaration") == Some(carrier)
        }) {
            coords.push(p.start_byte());
        }
        let ids: BTreeSet<_> = coords
            .into_iter()
            .filter_map(|p| anchors.get(&(p, spelling)))
            .flatten()
            .copied()
            .collect();
        if ids.len() != 1 {
            continue;
        }
        let (a, z) = (id.start_position(), id.end_position());
        if a.row == z.row {
            result.names.insert(
                (a.row, a.column, z.column),
                (*ids.first().unwrap()).to_owned(),
            );
        }
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_names_not_strings_recursive_calls_or_shadowed_same_name_methods() {
        let common="export class Store { put() { this.put(); return 'put'; } }\nexport class Peer { put(){ return 1; } }\n";
        for (f, l, s) in [
            (
                "code.ts",
                "typescript",
                format!("{common}export function café(){{return 1}}"),
            ),
            (
                "code.jsx",
                "jsx",
                format!("{common}export function café(){{return <i/>}}"),
            ),
        ] {
            let g = cg_extract::extract(f, &s, l).unwrap();
            let syn = inspect(&g, &s);
            let m = syn.names;
            let pos = |row: usize, name: &str| {
                s.lines()
                    .nth(row)
                    .unwrap()
                    .match_indices(name)
                    .map(|(off, k)| (row, off, off + k.len()))
                    .collect::<Vec<_>>()
            };
            let a = pos(0, "put");
            let b = pos(1, "put");
            assert_eq!(a.len(), 3);
            assert!(m.contains_key(&a[0]), "{l} {m:?}");
            assert!(!m.contains_key(&a[1]) && !m.contains_key(&a[2]));
            assert!(m.contains_key(&b[0]) && m[&a[0]] != m[&b[0]]);
            assert!(m.contains_key(&pos(2, "café")[0]));
            assert_eq!(syn.calls, BTreeSet::from([a[1]]));
            let broken = s.replace("class Store {", "class Store {{");
            assert!(inspect(&g, &broken).names.is_empty());
        }
    }
    #[test]
    fn expression_receiver_and_argument_vs_invoked_name() {
        let s="export const act=()=>1;\nfunction run(x){ new Box().go(act); return x.go; }\nfunction f(){ return tag`text`; }";
        let g = cg_extract::extract("a.js", s, "javascript").unwrap();
        let obs = inspect(&g, s);
        assert!(obs.names.contains_key(&(0, 13, 16)));
        assert_eq!(obs.calls, BTreeSet::from([(1, 27, 29)]));
    }
}
