use super::{accessors, ident, method, selector};
use cg_core::GraphFile;
use cg_kernel::ts::{Node, Parser, Tree};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'a>(n: Node, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn tree(s: &str) -> Option<Tree> {
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for("swift")?).ok()?;
    p.parse(s, None).filter(|t| !t.root_node().has_error())
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Exposure {
    pub explicit: Option<String>,
}
/// Only actual attribute nodes attached to this declaration count. Never search
/// a source window for substrings in comments, string literals or a neighbour.
fn attrs(n: Node<'_>, src: &str) -> Option<Exposure> {
    let mut seen = false;
    let mut custom = None;
    for m in children(n).filter(|n| n.kind() == "modifiers") {
        for a in children(m).filter(|n| n.kind() == "attribute") {
            let name = children(a).next()?;
            let tag = text(name, src);
            if tag == "nonobjc" {
                return None;
            }
            if tag != "objc" {
                return None;
            } // other attributes may transform availability or dispatch
            if seen {
                return None;
            }
            seen = true;
            let suffix = src[name.end_byte()..a.end_byte()].trim();
            if !suffix.is_empty() {
                let literal = suffix.strip_prefix('(')?.strip_suffix(')')?.trim();
                selector(literal)?;
                custom = Some(literal.to_string())
            }
        }
    }
    seen.then_some(Exposure { explicit: custom })
}
/// Single-declaration source fragment inspection. No cross-declaration bleed.
/// The fragment can be a standalone parsed member, not necessarily a linked build.
pub fn exposure(src: &str) -> Option<Exposure> {
    if src.len() > 16384 || !src.contains("@objc") {
        return None;
    }
    let t = tree(src)?;
    let mut xs = children(t.root_node());
    let n = xs.next()?;
    if xs.next().is_some()
        || !matches!(
            n.kind(),
            "function_declaration"
                | "init_declaration"
                | "property_declaration"
                | "class_declaration"
        )
    {
        return None;
    }
    attrs(n, src)
}
fn line_starts(s: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(s.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}
fn pos(n: Node, src: &str, lines: &[usize]) -> (u32, u32) {
    let p = n.start_position();
    (
        (p.row + 1) as u32,
        src[lines[p.row]..n.start_byte()].encode_utf16().count() as u32,
    )
}
fn shape(n: Node<'_>, s: &str) -> Option<(String, bool, Vec<String>)> {
    let a = attrs(n, s)?;
    let name_node = n.child_by_field_name("name")?;
    let name = text(name_node, s);
    if !ident(name) {
        return None;
    }
    let mut class_member = false;
    for m in children(n)
        .filter(|v| v.kind() == "modifiers")
        .flat_map(children)
    {
        if m.kind() == "attribute" {
            continue;
        }
        match text(m, s) {
            "static" | "class" => class_member = true,
            "public" | "open" | "final" | "internal" => (),
            _ => return None,
        }
    }
    if children(n).any(|x| {
        matches!(
            x.kind(),
            "type_parameters"
                | "type_constraints"
                | "throws"
                | "throws_clause"
                | "willset_didset_block"
        )
    }) || (0..n.child_count()).any(|i| {
        n.child(i).is_some_and(|x| {
            matches!(x.kind(), "async" | "throws" | "rethrows" | "..." | "=")
                && n.kind() == "function_declaration"
        })
    }) {
        return None;
    }
    let sel = match n.kind() {
        "function_declaration" => {
            let mut labs = vec![];
            for p in children(n).filter(|p| p.kind() == "parameter") {
                if labs.len() >= 32 || children(p).any(|v| v.kind() == "parameter_modifiers") {
                    return None;
                }
                let label = p
                    .child_by_field_name("external_name")
                    .or_else(|| p.child_by_field_name("name"))?;
                if label.kind() != "simple_identifier" {
                    return None;
                }
                labs.push(Some(text(label, s)));
            }
            vec![method(name, &labs, a.explicit.as_deref())?]
        }
        "property_declaration" => {
            let binding = children(n).find(|v| v.kind() == "value_binding_pattern")?;
            let writable = text(binding, s) == "var"
                && n.child_by_field_name("computed_value")
                    .is_none_or(|v| children(v).any(|x| x.kind() == "computed_setter"));
            let names = accessors(name, a.explicit.as_deref(), writable)?;
            std::iter::once(names.getter).chain(names.setter).collect()
        }
        _ => return None,
    };
    Some((name.into(), class_member, sel))
}
pub(crate) fn annotate(g: &mut GraphFile, src: &str) {
    if src.len() > 4 * 1024 * 1024
        || !src.contains("@objc")
        || src.contains("#if")
        || !g.diagnostics.is_empty()
    {
        return;
    }
    let Some(t) = tree(src) else { return };
    let lines = line_starts(src);
    let mut anchors = BTreeMap::<_, Vec<usize>>::new();
    for (i, n) in g.nodes.iter().enumerate() {
        anchors
            .entry((n.start_line, n.start_column, n.name.as_str()))
            .or_default()
            .push(i)
    }
    let mut selected = vec![];
    let mut class_names = vec![];
    let mut owners = BTreeMap::<_, usize>::new();
    for decl in children(t.root_node()).filter(|n| n.kind() == "class_declaration") {
        let Some(name) = decl.child_by_field_name("name") else {
            continue;
        };
        *owners.entry(text(name, src)).or_default() += 1;
        if decl
            .child_by_field_name("declaration_kind")
            .is_none_or(|k| text(k, src) != "class")
            || children(decl).any(|n| n.kind() == "type_parameters")
        {
            continue;
        }
        let Some(body) = decl.child_by_field_name("body") else {
            continue;
        };
        let (row, col) = pos(decl, src, &lines);
        let owner_name = text(name, src);
        let Some([oi]) = anchors.get(&(row, col, owner_name)).map(Vec::as_slice) else {
            continue;
        };
        if g.nodes[*oi].kind != "class" {
            continue;
        }
        // An explicitly named, direct NSObject subclass is the only supported
        // cross-language nominal identity. Member spelling alone cannot supply it.
        if let Some(objc) = attrs(decl, src)
            .and_then(|a| a.explicit)
            .filter(|n| ident(n))
        {
            if children(decl)
                .filter(|n| n.kind() == "inheritance_specifier")
                .map(|n| text(n, src))
                .eq(["NSObject"])
            {
                class_names.push((owner_name, *oi, objc));
            }
        }
        for d in children(body) {
            let Some((n, class, selectors)) = shape(d, src) else {
                continue;
            };
            let (row, col) = pos(d, src, &lines);
            let Some([i]) = anchors.get(&(row, col, n.as_str())).map(Vec::as_slice) else {
                continue;
            };
            if !matches!(
                g.nodes[*i].kind.as_str(),
                "method" | "constant" | "variable" | "field" | "property"
            ) {
                continue;
            }
            selected.push((owner_name, *oi, *i, class, selectors));
        }
    }
    let mut repeated = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (_, o, _, class, sels) in &selected {
        for s in sels {
            let k = (*o, *class, s.as_str());
            if !seen.insert(k) {
                repeated.insert(k);
            }
        }
    }
    let admitted=selected.iter().filter(|(name,o,_,c,ss)|owners.get(name)==Some(&1)&&!ss.iter().any(|s|repeated.contains(&(*o,*c,s.as_str())))).map(|(_,oi,i,class,ss)|(*i,json!({"ownerId":g.nodes[*oi].id,"selectors":ss,"classMember":class,"basis":"explicit-swift-objc-attribute","runtimeVerified":false}))).collect::<Vec<_>>();
    for (name, i, objc) in class_names {
        if owners.get(name) == Some(&1) {
            g.nodes[i].metadata["explicitObjcClassName"] = json!(objc)
        }
    }
    for (i, meta) in admitted {
        g.nodes[i].metadata["objcSelectorCandidate"] = meta;
    }
}
