//! Typed same-translation-unit bare function-pointer arrays. Stage A facts are
//! cheap *candidate* filters; every type, binding and use is revalidated in a
//! CST. In particular strings containing "typedef" are not type declarations.
use super::{c_tables::declarator, *};
use cg_kernel::cfnptr::FileFacts;
mod cast_address;

pub(super) type Typedefs<'a> = BTreeMap<&'a str, bool>; // true = fn POINTER; false = fn type
pub(super) fn typedefs<'s>(top: &[Node], s: &'s str, facts: &FileFacts) -> Typedefs<'s> {
    let mut defs = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for &d in top.iter().filter(|n| n.kind() == "type_definition") {
        let Some(f) = field(d, "declarator").filter(|n| n.kind() == "function_declarator") else {
            continue;
        };
        let Some(inner) = field(f, "declarator") else {
            continue;
        };
        let Some(id) = declarator(inner) else {
            continue;
        };
        let name = text(s, id);
        if !seen.insert(name) {
            defs.remove(name);
            continue;
        }
        let pointer = inner.kind() == "parenthesized_declarator"
            && inner
                .named_child(0)
                .is_some_and(|p| p.kind() == "pointer_declarator");
        if pointer && facts.fn_ptr_typedefs.iter().any(|t| t == name)
            || inner.kind() == "type_identifier" && facts.fn_type_typedefs.iter().any(|t| t == name)
        {
            defs.insert(name, pointer);
        }
    }
    defs
}

fn bare_type<'s>(d: Node, s: &'s str) -> Option<&'s str> {
    field(d, "type")
        .filter(|t| t.kind() == "type_identifier")
        .map(|n| text(s, n))
}

fn entry<'s>(mut n: Node, ty: &str, s: &'s str) -> Option<&'s str> {
    if n.kind() == "initializer_pair" {
        if field(n, "designator")?.kind() != "subscript_designator" {
            return None;
        }
        n = field(n, "value")?;
    }
    if n.kind() == "cast_expression" {
        let target = field(n, "type")?;
        if text(s, target) != ty {
            return None;
        }
        n = field(n, "value")?;
    }
    if n.kind() == "pointer_expression" {
        if text(s, field(n, "operator")?) != "&" {
            return None;
        }
        n = field(n, "argument")?;
    }
    (n.kind() == "identifier").then(|| text(s, n))
}

#[derive(Default)]
struct Slots<'s> {
    by_index: BTreeMap<usize, Option<&'s str>>,
    dynamic: BTreeSet<&'s str>,
}
impl<'s> Slots<'s> {
    fn from_list<'t>(
        n: Node<'t>,
        ty: &str,
        s: &'s str,
        mut recover: impl FnMut(Node<'t>) -> Option<&'s str>,
    ) -> Option<Self> {
        let mut out = Self::default();
        let mut next = 0usize;
        for value in children(n).into_iter().filter(|n| n.kind() != "comment") {
            if value.kind() == "initializer_pair" {
                let bracket =
                    field(value, "designator").filter(|d| d.kind() == "subscript_designator")?;
                let index = bracket.named_child(0)?;
                if index.kind() != "number_literal" {
                    return None;
                }
                next = decimal(text(s, index))?;
            }
            out.by_index
                .insert(next, entry(value, ty, s).or_else(|| recover(value)));
            if out.by_index.len() > 8192 {
                return None;
            }
            next = next.checked_add(1)?;
        }
        out.dynamic = out.by_index.values().flatten().copied().collect();
        if out.dynamic.is_empty() || out.dynamic.len() > 300 {
            None
        } else {
            Some(out)
        }
    }
}
fn decimal(s: &str) -> Option<usize> {
    if !s.bytes().all(|b| b.is_ascii_digit()) || s.len() > 1 && s.starts_with('0') {
        return None;
    }
    s.parse().ok()
}
// The pinned C++ grammar uses a list for indices (including C++23
// multi-argument subscripts). Admit a single scalar expression only. C keeps
// its exact existing index field; never guess across grammar families.
fn scalar_index(n: Node, cpp: bool) -> Option<Node> {
    if !cpp {
        return field(n, "index");
    }
    let list = field(n, "indices").filter(|n| n.kind() == "subscript_argument_list")?;
    if list.child(0)?.kind() != "[" || list.child(list.child_count().checked_sub(1)?)?.kind() != "]"
    {
        return None;
    }
    let mut scalar = None;
    for child in (0..list.child_count()).filter_map(|i| list.child(i)) {
        if child.is_extra() {
            continue;
        }
        if child.is_missing() || child.is_error() {
            return None;
        }
        if child.is_named() {
            if scalar.replace(child).is_some() {
                return None;
            }
        } else if !matches!(child.kind(), "[" | "]") {
            return None;
        }
    }
    scalar
}
pub(super) struct Arrays<'s>(BTreeMap<&'s str, Slots<'s>>);
impl<'s> Arrays<'s> {
    pub(super) fn collect(
        top: &[Node],
        s: &'s str,
        defs: &Typedefs,
        facts: &FileFacts,
        c_casts: bool,
    ) -> Self {
        let mut cast_proof = None;
        let mut arrays = BTreeMap::new();
        let wanted = facts
            .array_dispatch_names
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        for &d in top.iter().filter(|n| n.kind() == "declaration") {
            let Some(ty) = bare_type(d, s) else { continue };
            let Some(&pointer) = defs.get(ty) else {
                continue;
            };
            for init in children(d)
                .into_iter()
                .filter(|n| n.kind() == "init_declarator")
            {
                let Some(mut array) = field(init, "declarator") else {
                    continue;
                };
                if !pointer {
                    let Some(a) =
                        field(array, "declarator").filter(|_| array.kind() == "pointer_declarator")
                    else {
                        continue;
                    };
                    array = a;
                }
                if array.kind() != "array_declarator" {
                    continue;
                }
                let Some(id) = field(array, "declarator").filter(|n| n.kind() == "identifier")
                else {
                    continue;
                };
                let name = text(s, id);
                if !wanted.contains(name) {
                    continue;
                }
                if !seen.insert(name) {
                    arrays.remove(name);
                    continue;
                }
                let Some(values) = field(init, "value").filter(|n| n.kind() == "initializer_list")
                else {
                    continue;
                };
                if let Some(slots) = Slots::from_list(values, ty, s, |value| {
                    if !c_casts || !pointer || !cast_address::candidate(value) {
                        return None;
                    }
                    cast_proof
                        .get_or_insert_with(|| cast_address::CastProof::new(top, s))
                        .as_mut()?
                        .recover(top, s, ty, d, init, values, value)
                }) {
                    arrays.insert(name, slots);
                }
            }
        }
        // A writable table or its address can escape into unrelated code.
        // Fail closed on non-call uses, including alias initializers and any
        // indexed assignment in any function (not just the caller).
        for &n in top {
            traverse(n, |id| {
                if id.kind() != "identifier" || !arrays.contains_key(text(s, id)) {
                    return;
                }
                let Some(p) = id.parent() else { return };
                let declared = matches!(
                    p.kind(),
                    "array_declarator" | "pointer_declarator" | "parameter_declaration"
                ) && field(p, "declarator") == Some(id);
                let read_call = p.kind() == "subscript_expression"
                    && field(p, "argument") == Some(id)
                    && p.parent().is_some_and(|call| {
                        call.kind() == "call_expression" && field(call, "function") == Some(p)
                    });
                if !declared && !read_call {
                    arrays.remove(text(s, id));
                }
            });
        }
        Self(arrays)
    }
    pub(super) fn lookup(
        &self,
        n: Node,
        s: &str,
        shadowed: &BTreeSet<String>,
        cpp: bool,
    ) -> Option<(&'s str, Vec<&'s str>)> {
        if n.kind() != "subscript_expression" {
            return None;
        }
        let id = field(n, "argument")?;
        if id.kind() != "identifier" {
            return None;
        }
        let name = text(s, id);
        if shadowed.contains(name) {
            return None;
        }
        let (&name, slots) = self.0.get_key_value(name)?;
        let index = scalar_index(n, cpp)?;
        if index.kind() == "number_literal" {
            let item = slots.by_index.get(&decimal(text(s, index))?)?.as_ref()?;
            Some((name, vec![*item]))
        } else if matches!(index.kind(), "identifier" | "call_expression") {
            Some((name, slots.dynamic.iter().copied().collect()))
        } else {
            None
        }
    }
}
