//! Declaration-level virtual targets on `new Base() { ... }`. Do not infer a caller or live instance.
use super::*;

fn modifier(n: Node, key: &str) -> bool {
    child(n, "modifiers").is_some_and(|mods| {
        (0..mods.child_count())
            .filter_map(|i| mods.child(i))
            .any(|x| x.kind() == key)
    })
}
fn access(n: Node) -> u8 {
    if modifier(n, "public") {
        3
    } else if modifier(n, "protected") {
        2
    } else if modifier(n, "private") {
        0
    } else {
        1
    }
}
fn decl_name<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    field(n, "name").map(|v| text(v, s))
}
fn named_type(n: Node) -> bool {
    matches!(
        n.kind(),
        "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "annotation_type_declaration"
            | "record_declaration"
            | "type_parameter"
    )
}
fn ty(n: Node, s: &str) -> Option<String> {
    // Limit to primitive/void, primitive arrays, and explicit java.lang reference types;
    // a bare custom name can be shadowed at the anonymous class's lexical location.
    match n.kind() {
        "void_type" | "integral_type" | "floating_point_type" | "boolean_type" => {
            Some(text(n, s).into())
        }
        "scoped_type_identifier"
            if matches!(text(n, s), "java.lang.String" | "java.lang.Object") =>
        {
            Some(text(n, s).into())
        }
        "array_type" => {
            let base = field(n, "element").or_else(|| children(n).next())?;
            let dim = field(n, "dimensions")?;
            if !children(dim).all(|c| c.is_extra()) {
                return None;
            }
            let dim: String = text(dim, s)
                .chars()
                .filter(|x| !x.is_whitespace())
                .collect();
            if dim.is_empty() || dim != "[]".repeat(dim.len() / 2) {
                return None;
            }
            Some(ty(base, s)? + &dim)
        }
        _ => None,
    }
}
#[derive(Debug, Eq, PartialEq)]
struct Sig<'s> {
    name: &'s str,
    params: Vec<String>,
    ret: String,
}
fn signature<'s>(m: Node, s: &'s str) -> Option<Sig<'s>> {
    if field(m, "type_parameters").is_some()
        || field(m, "dimensions").is_some()
        || child(m, "throws").is_some()
    {
        return None;
    }
    let mut params = vec![];
    for p in children(field(m, "parameters")?) {
        if p.kind() != "formal_parameter" || field(p, "dimensions").is_some() {
            return None;
        }
        params.push(ty(field(p, "type")?, s)?);
    }
    Some(Sig {
        name: decl_name(m, s)?,
        params,
        ret: ty(field(m, "type")?, s)?,
    })
}
fn override_annotation(m: Node, plain_allowed: bool, s: &str) -> bool {
    child(m, "modifiers").is_some_and(|q| {
        children(q)
            .filter(|n| n.kind() == "marker_annotation")
            .any(|n| {
                field(n, "name").is_some_and(|k| match text(k, s) {
                    "java.lang.Override" => true,
                    "Override" => plain_allowed,
                    _ => false,
                })
            })
    })
}
pub(super) fn scan(root: Node, s: &str, g: &GraphFile) -> Vec<Edge> {
    let mut result = vec![];
    let mut counts = BTreeMap::<&str, usize>::new();
    for n in all(root).filter(|n| named_type(*n)) {
        // type_parameter exposes a type_identifier rather than a name field.
        if let Some(name) =
            decl_name(n, s).or_else(|| child(n, "type_identifier").map(|x| text(x, s)))
        {
            *counts.entry(name).or_default() += 1;
        }
    }
    let imports = children(root)
        .filter(|n| n.kind() == "import_declaration")
        .collect::<Vec<_>>();
    let plain_override = !counts.contains_key("Override")
        && !imports.iter().any(|i| {
            let v = text(*i, s).trim_end_matches(';').trim_end();
            (v.ends_with(".Override") && !v.ends_with(" java.lang.Override")) || v.ends_with(".*")
        });
    let local = children(root)
        .filter(|q| matches!(q.kind(), "class_declaration" | "interface_declaration"))
        .collect::<Vec<_>>();
    // The pinned extractor identifies anonymous classes by base spelling + start line.
    // Two objects on that line could collapse to one row; no possible-dispatch assertion then.
    let mut anonymous_sites = BTreeMap::new();
    for new in all(root)
        .filter(|n| n.kind() == "object_creation_expression" && child(*n, "class_body").is_some())
    {
        if let Some(t) = field(new, "type") {
            *anonymous_sites
                .entry((text(t, s), new.start_position().row))
                .or_insert(0usize) += 1;
        }
    }
    for new in all(root).filter(|q| q.kind() == "object_creation_expression") {
        let (Some(b), Some(named), Some(args)) = (
            child(new, "class_body"),
            field(new, "type"),
            field(new, "arguments"),
        ) else {
            continue;
        };
        if named.kind() != "type_identifier"
            || children(args).next().is_some()
            || field(new, "type_arguments").is_some()
        {
            continue;
        }
        let name = text(named, s);
        if anonymous_sites.get(&(name, new.start_position().row)) != Some(&1) {
            continue;
        }
        if counts.get(name) != Some(&1)
            || imports.iter().any(|i| {
                text(*i, s)
                    .trim_end_matches(';')
                    .trim_end()
                    .ends_with(&format!(".{name}"))
            })
        {
            continue;
        }
        let Some(base) = local
            .iter()
            .copied()
            .find(|q| decl_name(*q, s) == Some(name))
        else {
            continue;
        };
        let interface = base.kind() == "interface_declaration";
        if (!interface && !modifier(base, "abstract"))
            || modifier(base, "sealed")
            || modifier(base, "final")
            || field(base, "type_parameters").is_some()
        {
            continue;
        }
        let Some(base_body) = field(base, "body") else {
            continue;
        };
        let ctors = children(base_body)
            .filter(|c| c.kind() == "constructor_declaration")
            .collect::<Vec<_>>();
        if !ctors.is_empty()
            && !ctors.iter().any(|c| {
                access(*c) > 0
                    && field(*c, "parameters").is_some_and(|p| children(p).next().is_none())
            })
        {
            continue;
        }
        for target in
            children(b).filter(|c| c.kind() == "method_declaration" && field(*c, "body").is_some())
        {
            if !override_annotation(target, plain_override, s)
                || ["static", "private", "abstract"]
                    .iter()
                    .any(|m| modifier(target, m))
            {
                continue;
            }
            let Some(sig) = signature(target, s) else {
                continue;
            };
            let names = children(b)
                .filter(|m| {
                    m.kind() == "method_declaration" && signature(*m, s).as_ref() == Some(&sig)
                })
                .count();
            if names != 1 {
                continue;
            }
            let mut candidates = children(base_body).filter(|m| {
                m.kind() == "method_declaration"
                    && field(*m, "body").is_none()
                    && (interface || modifier(*m, "abstract"))
                    && ["static", "private", "final"]
                        .iter()
                        .all(|k| !modifier(*m, k))
                    && access(target) >= if interface { 3 } else { access(*m) }
                    && signature(*m, s).as_ref() == Some(&sig)
            });
            let Some(method) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() {
                continue;
            }
            let (Some(source), Some(dest)) = (
                row(g, "method", sig.name, method, method),
                row(g, "method", sig.name, target, target),
            ) else {
                continue;
            };
            let Some(anon) = row(
                g,
                "class",
                &format!("<{name}$anon@{}>", new.start_position().row + 1),
                new,
                new,
            ) else {
                continue;
            };
            let Some(base_row) = row(
                g,
                if interface { "interface" } else { "class" },
                name,
                base,
                base,
            ) else {
                continue;
            };
            let contains = |parent: &Row, m: &Row| {
                g.edges
                    .iter()
                    .any(|e| e.kind == "contains" && e.source == parent.id && e.target == m.id)
            };
            if !contains(anon, dest) || !contains(base_row, source) {
                continue;
            }
            add(
                &mut result,
                source,
                dest,
                field(target, "name").unwrap(),
                s,
                serde_json::json!({"synthesizedBy":"interface-impl","dispatch":"possible-virtual","base":name,"evidence":"anonymous-override","meaning":"abstract declaration to source-declared possible implementation, not a direct call"}),
            );
        }
    }
    result
}
