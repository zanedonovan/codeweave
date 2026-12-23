//! SCIP definition ranges in Rust point at declaration identifiers, not uses inside their bodies.
use crate::factory_sites::{children, text, tree, Sites};
use cg_core::GraphFile;
use std::collections::BTreeMap;
pub(super) type Names = BTreeMap<(usize, usize, usize), String>;
pub(super) fn declarations(f: &GraphFile, src: &str) -> Names {
    let mut out = Names::new();
    let Some(t) = tree("rust", src) else {
        return out;
    };
    let sites = Sites::new(f, src);
    let mut q = vec![t.root_node()];
    while let Some(n) = q.pop() {
        q.extend(children(n));
        if !matches!(
            n.kind(),
            "function_item"
                | "function_signature_item"
                | "struct_item"
                | "enum_item"
                | "union_item"
                | "trait_item"
                | "type_item"
                | "associated_type"
                | "const_item"
                | "static_item"
                | "mod_item"
                | "enum_variant"
                | "field_declaration"
                | "macro_definition"
        ) {
            continue;
        }
        let Some(name) = n.child_by_field_name("name") else {
            continue;
        };
        let Some(id) = sites.id(n, src) else { continue };
        let p = name.start_position();
        let z = name.end_position();
        if p.row != z.row {
            continue;
        }
        out.insert((p.row, p.column, z.column), id.to_owned());
        if text(name, src).starts_with("r#") {
            out.insert((p.row, p.column + 2, z.column), id.to_owned());
        }
    }
    out
}
