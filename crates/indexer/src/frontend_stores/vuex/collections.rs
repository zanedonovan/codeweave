//! Resolve a module's collection fields by local JavaScript binding, not by file or field name.
use super::*;

struct Bound<'t> {
    object: Node<'t>,
    uses: usize,
}

pub(super) struct Collections<'t, 's>(BTreeMap<&'s str, Bound<'t>>);
impl<'t, 's> Collections<'t, 's> {
    pub fn from_module(root: Node<'t>, src: &'s str) -> Self {
        let mut defs = BTreeMap::new();
        // Non-exported, top-level const object literals only. An exported or
        // mutable value may also be replaced or written by an unknown owner.
        for decl in kids(root).filter(|n| {
            n.kind() == "lexical_declaration" && n.child(0).is_some_and(|c| c.kind() == "const")
        }) {
            for binding in kids(decl).filter(|n| n.kind() == "variable_declarator") {
                if let (Some(name), Some(object)) = (
                    binding
                        .child_by_field_name("name")
                        .and_then(|v| ident(v, src)),
                    binding
                        .child_by_field_name("value")
                        .filter(|v| v.kind() == "object"),
                ) {
                    defs.insert(name, Bound { object, uses: 0 });
                }
            }
        }
        if !defs.is_empty() {
            let mut work = vec![root];
            while let Some(n) = work.pop() {
                work.extend(kids(n));
                if matches!(
                    n.kind(),
                    "identifier"
                        | "shorthand_property_identifier"
                        | "shorthand_property_identifier_pattern"
                ) {
                    if let Some(b) = defs.get_mut(txt(n, src)) {
                        b.uses += 1
                    }
                }
            }
        }
        Self(defs)
    }
    pub fn object(&self, module: Node<'t>, key: &str, src: &str) -> Option<Node<'t>> {
        let member = object_member(module, key, src)?;
        let value = member.child_by_field_name("value").unwrap_or(member);
        if value.kind() == "object" {
            return Some(value);
        }
        let def = self.0.get(ident(value, src)?)?;
        // One declaration + this one verified reference. Reads, writes,
        // aliases, second registrations, and rebinding deliberately abstain.
        (def.uses == 2 && def.object.end_byte() <= value.start_byte()).then_some(def.object)
    }
}
