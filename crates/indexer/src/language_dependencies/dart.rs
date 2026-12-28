use super::*;
/// Plain local URI only; no show/hide, prefix, conditional alternatives or
/// imports whose source is a package, SDK, generated part or escaped string.
pub(crate) fn uri<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let mut n = n;
    for kind in [
        "library_import",
        "import_specification",
        "configurable_uri",
        "uri",
        "string_literal",
    ] {
        n = only(n).filter(|v| v.kind() == kind)?;
    }
    let raw = text(s, n);
    let q = raw.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let value = raw.strip_prefix(q)?.strip_suffix(q)?;
    (value.ends_with(".dart") && value.split('/').all(ident)).then_some(value)
}
// A qualified type's terminal identifier is not an unqualified reference.
// Comments are extras but still occupy sibling positions; inspect the
// preceding concrete token even across transparent grammar wrappers.
fn unqualified(n: Node) -> bool {
    let mut at = n;
    while let Some(parent) = at.parent() {
        let mut previous = at.prev_sibling();
        while previous.is_some_and(|p| p.is_extra()) {
            previous = previous.and_then(|p| p.prev_sibling());
        }
        if let Some(mut p) = previous {
            while let Some(last) = p.child_count().checked_sub(1).and_then(|i| p.child(i)) {
                p = last;
            }
            return p.kind() != ".";
        }
        at = parent;
    }
    true
}
pub(super) fn unit(g: &GraphFile, s: &str, root: Node, spans: &Spans) -> Option<Unit> {
    if root.kind() != "program" {
        return None;
    }
    let mut u = Unit {
        complete_dart_scope: true,
        ..Default::default()
    };
    let mut types = BTreeMap::<(u32, u32), &str>::new();
    walk(root, |n| {
        if n.kind() == "type_identifier" && unqualified(n) {
            types.insert(spans.pos(n), text(s, n));
        }
        if n.kind() == "type_parameter" {
            if let Some(v) = kids(n).find(|k| k.kind() == "type_identifier") {
                u.exports.insert(text(s, v).into(), None);
            }
        }
    });
    let decls = g
        .nodes
        .iter()
        .filter(|n| n.name == n.qualified_name && n.kind == "class")
        .map(|n| ((n.name.as_str(), n.start_line), n.id.as_str()))
        .collect::<BTreeMap<_, _>>();
    for n in kids(root) {
        match n.kind() {
            "import_or_export" => {
                let Some(path) = uri(n, s).and_then(|v| local(&g.path, v)) else {
                    u.complete_dart_scope = false;
                    continue;
                };
                if u.paths.len() >= 64 {
                    return None;
                }
                let (line, col) = spans.pos(n);
                u.import_sites.push((path.clone(), line, col));
                if !u.paths.contains(&path) {
                    u.paths.push(path);
                }
            }
            "class_definition"
            | "mixin_declaration"
            | "enum_declaration"
            | "extension_declaration"
            | "type_alias" => {
                let Some(id) = n.child_by_field_name("name").or_else(|| {
                    kids(n).find(|k| matches!(k.kind(), "type_identifier" | "identifier"))
                }) else {
                    u.complete_dart_scope = false;
                    continue;
                };
                let name = text(s, id);
                let graph = if matches!(n.kind(), "class_definition" | "mixin_declaration") {
                    decls.get(&(name, spans.pos(n).0)).map(|d| d.to_string())
                } else {
                    None
                };
                u.exports
                    .entry(name.into())
                    .and_modify(|v| *v = None)
                    .or_insert(graph);
            }
            "part_directive" | "part_of_directive" | "library_augmentation" => {
                u.complete_dart_scope = false
            }
            "library_name" | "documentation_comment" | "annotation" => {}
            // Unknown top-level bindings can shadow an imported identifier.
            _ => u.complete_dart_scope = false,
        }
    }
    for r in &g.references {
        if matches!(
            r.reference_kind.as_str(),
            "references" | "implements" | "extends"
        ) && !r.reference_name.starts_with('_')
            && types
                .get(&(r.line, r.column))
                .is_some_and(|id| *id == r.reference_name)
        {
            u.type_sites.push((
                r.from_node_id.clone(),
                r.reference_name.clone(),
                r.reference_kind.clone(),
                r.line,
                r.column,
            ));
        }
    }
    Some(u)
}
