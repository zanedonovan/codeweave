//! Verified publication-time HOC identities. The compatibility/raw extractor
//! deliberately retains the original name-only behavior for differential tests.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tree_sitter::Node;
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn tok(n: Node<'_>, kind: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|v| v.kind() == kind)
}
fn pascal(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}
fn render_expr(n: Node<'_>) -> bool {
    match n.kind() {
        "jsx_element" | "jsx_self_closing_element" | "null" => true,
        "parenthesized_expression" => kids(n).next().is_some_and(render_expr),
        _ => false,
    }
}
/// A plain, directly declared render function to which a wrapper may refer.
pub(super) fn returns_render(n: Node<'_>) -> bool {
    let Some(body) = n.child_by_field_name("body") else {
        return false;
    };
    if render_expr(body) {
        return true;
    }
    if body.kind() != "statement_block" {
        return false;
    }
    kids(body)
        .filter(|s| s.kind() == "return_statement")
        .any(|r| kids(r).next().is_some_and(render_expr))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Role {
    React,
    Forward,
    Memo,
    Styled,
}
fn builtin_member<'s>(n: Node<'_>, s: &'s str) -> Option<(&'s str, &'s str)> {
    if n.kind() != "member_expression" {
        return None;
    }
    let obj = n.child_by_field_name("object")?;
    let field = n.child_by_field_name("property")?;
    (obj.kind() == "identifier"
        && field.kind() == "property_identifier"
        && !tok(n, "optional_chain"))
    .then(|| (text(obj, s), text(field, s)))
}
fn write_targets<'s>(n: Node<'_>, s: &'s str, out: &mut BTreeSet<&'s str>) {
    let mut visit = vec![n];
    while let Some(n) = visit.pop() {
        match n.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(text(n, s));
            }
            "member_expression" | "subscript_expression" => {
                visit.extend(n.child_by_field_name("object"))
            }
            "assignment_pattern" | "object_assignment_pattern" => {
                visit.extend(n.child_by_field_name("left"))
            }
            "pair_pattern" => visit.extend(n.child_by_field_name("value")),
            "object_pattern" | "array_pattern" | "rest_pattern" | "parenthesized_expression" => {
                visit.extend(kids(n))
            }
            _ => {}
        }
    }
}
fn intrinsic(n: &str) -> bool {
    matches!(
        n,
        "a" | "abbr"
            | "address"
            | "article"
            | "aside"
            | "audio"
            | "b"
            | "button"
            | "canvas"
            | "circle"
            | "code"
            | "col"
            | "details"
            | "dialog"
            | "div"
            | "em"
            | "fieldset"
            | "figure"
            | "footer"
            | "form"
            | "g"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "i"
            | "img"
            | "input"
            | "label"
            | "li"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "option"
            | "p"
            | "path"
            | "picture"
            | "pre"
            | "section"
            | "select"
            | "small"
            | "span"
            | "strong"
            | "summary"
            | "svg"
            | "table"
            | "tbody"
            | "td"
            | "textarea"
            | "th"
            | "thead"
            | "tr"
            | "ul"
            | "video"
    )
}
pub(super) fn certified<'t>(root: Node<'t>, s: &str) -> HashMap<usize, Option<Node<'t>>> {
    let mut bindings = BTreeMap::<&str, Vec<Role>>::new();
    let mut names = BTreeMap::<&str, usize>::new();
    let mut known = BTreeSet::<String>::new();
    let mut decls = vec![];
    for item in kids(root) {
        if item.kind() == "import_statement" {
            let Some(spec) = item.child_by_field_name("source").and_then(|n| {
                let v = text(n, s);
                v.strip_prefix('\'')
                    .and_then(|v| v.strip_suffix('\''))
                    .or_else(|| v.strip_prefix('"')?.strip_suffix('"'))
            }) else {
                continue;
            };
            let Some(clause) = kids(item).find(|n| n.kind() == "import_clause") else {
                continue;
            };
            let role = |name: &str| match (spec, name) {
                ("react", "*" | "default") => Some(Role::React),
                ("react", "forwardRef") => Some(Role::Forward),
                ("react", "memo") => Some(Role::Memo),
                ("styled-components", "default" | "styled") => Some(Role::Styled),
                _ => None,
            };
            let mut all = vec![];
            let ty = tok(item, "type");
            for n in kids(clause) {
                match n.kind() {
                    "identifier" => all.push((text(n, s), "default", ty)),
                    "namespace_import" => {
                        if let Some(id) = kids(n).find(|x| x.kind() == "identifier") {
                            all.push((text(id, s), "*", ty));
                        }
                    }
                    "named_imports" => {
                        for sp in kids(n) {
                            if let Some(id) = sp.child_by_field_name("name") {
                                let orig = text(id, s);
                                let local =
                                    sp.child_by_field_name("alias").map_or(orig, |n| text(n, s));
                                all.push((local, orig, ty || tok(sp, "type")));
                            }
                        }
                    }
                    _ => (),
                }
            }
            for (local, n, ty) in all {
                *names.entry(local).or_default() += 1;
                if let Some(role) = role(n).filter(|_| !ty) {
                    bindings.entry(local).or_default().push(role)
                }
            }
            continue;
        }
        let n = item.child_by_field_name("declaration").unwrap_or(item);
        if let Some(id) = n.child_by_field_name("name") {
            let k = text(id, s);
            *names.entry(k).or_default() += 1;
            if n.kind() == "function_declaration" && pascal(k) && returns_render(n) {
                known.insert(k.to_string());
            }
        }
        if n.kind() == "lexical_declaration" || n.kind() == "variable_declaration" {
            for d in kids(n).filter(|n| n.kind() == "variable_declarator") {
                if let Some(id) = d
                    .child_by_field_name("name")
                    .filter(|n| n.kind() == "identifier")
                {
                    let k = text(id, s);
                    *names.entry(k).or_default() += 1;
                    if pascal(k) && tok(n, "const") {
                        if let Some(v) = d.child_by_field_name("value") {
                            if matches!(v.kind(), "arrow_function" | "function_expression")
                                && returns_render(v)
                            {
                                known.insert(k.to_string());
                            }
                            decls.push((k, v));
                        }
                    }
                }
            }
        }
    }
    if bindings.is_empty() {
        return HashMap::new();
    }
    // Namespace/default objects can have visible member writes. Treat an explicit write as
    // uncertainty; never run code or rely on import spelling as a global component heuristic.
    let mut invalid = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "assignment_expression" | "augmented_assignment_expression" | "update_expression"
        ) {
            if let Some(k) = n
                .child_by_field_name("left")
                .or_else(|| n.child_by_field_name("argument"))
            {
                write_targets(k, s, &mut invalid);
            }
        }
        stack.extend(kids(n))
    }
    let bound = |key: &str| {
        if invalid.contains(key) || names.get(key) != Some(&1) {
            return None;
        }
        let [r] = bindings.get(key)?.as_slice() else {
            return None;
        };
        Some(*r)
    };
    let wrapper_role = |f: Node<'t>| {
        if f.kind() == "identifier" {
            bound(text(f, s))
        } else {
            builtin_member(f, s).and_then(|(obj, m)| {
                if bound(obj) != Some(Role::React) {
                    return None;
                }
                match m {
                    "forwardRef" => Some(Role::Forward),
                    "memo" => Some(Role::Memo),
                    _ => None,
                }
            })
        }
    };
    // Only the explicit memo(forwardRef(render)) shape is additional evidence.
    // The independently imported wrappers are required even when their names
    // are aliases; no recursive evaluation or arbitrary HOC result is inferred.
    let nested_forward = |outer: Node<'t>, call: Node<'t>| {
        let direct = |n: Node<'t>| {
            n.kind() == "call_expression" && !tok(n, "optional_chain") && !tok(n, "?.")
        };
        if !direct(outer)
            || !direct(call)
            || wrapper_role(call.child_by_field_name("function")?) != Some(Role::Forward)
        {
            return None;
        }
        let args = call.child_by_field_name("arguments")?;
        if args.kind() != "arguments" {
            return None;
        }
        let mut values = kids(args);
        let render = values.next()?;
        if values.next().is_some()
            || !matches!(render.kind(), "arrow_function" | "function_expression")
            || tok(render, "async")
            || !returns_render(render)
        {
            return None;
        }
        Some(render)
    };
    let mut out = HashMap::new();
    for (local, v) in decls {
        if names.get(local) != Some(&1) || v.kind() != "call_expression" {
            continue;
        }
        let Some(f) = v.child_by_field_name("function") else {
            continue;
        };
        let args = v.child_by_field_name("arguments");
        let named = args
            .map(|a| kids(a).collect::<Vec<_>>())
            .unwrap_or_default();
        let source_component = |n: Node<'_>| {
            n.kind() == "identifier"
                && known.contains(text(n, s))
                && !invalid.contains(text(n, s))
                && names.get(text(n, s)) == Some(&1)
        };
        let inner = if args.is_some_and(|n| n.kind() == "template_string") {
            let styled = if let Some((obj, prop)) = builtin_member(f, s) {
                bound(obj) == Some(Role::Styled) && intrinsic(prop)
            } else if f.kind() == "call_expression" {
                let name = f.child_by_field_name("function");
                let argv = f
                    .child_by_field_name("arguments")
                    .map(|a| kids(a).collect::<Vec<_>>())
                    .unwrap_or_default();
                name.is_some_and(|n| {
                    n.kind() == "identifier" && bound(text(n, s)) == Some(Role::Styled)
                }) && matches!(argv.as_slice(),[n] if source_component(*n))
            } else {
                false
            };
            if !styled {
                continue;
            }
            None
        } else {
            let Some(role @ (Role::Forward | Role::Memo)) = wrapper_role(f) else {
                continue;
            };
            let Some(arg) = named.first() else { continue };
            if named.len() > if role == Role::Memo { 2 } else { 1 } {
                continue;
            }
            if matches!(arg.kind(), "arrow_function" | "function_expression") {
                Some(*arg)
            } else if role == Role::Memo && source_component(*arg) {
                None
            } else if role == Role::Memo
                && named.len() == 1
                && args.is_some_and(|a| a.kind() == "arguments")
                && arg.kind() == "call_expression"
            {
                let Some(render) = nested_forward(v, *arg) else {
                    continue;
                };
                Some(render)
            } else {
                continue;
            }
        };
        out.insert(v.start_byte(), inner);
        known.insert(local.to_string());
    }
    out
}
