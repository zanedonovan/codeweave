//! PHP variable identity is lexical and case-sensitive. Nominal identities and
//! method lookup are case-insensitive; a declared parameter is not its runtime class.
use super::*;

fn matches_children(n: Node, kinds: &[&str]) -> bool {
    children(n).map(|c| c.kind()).eq(kinds.iter().copied())
}
fn simple_ctor<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    if n.kind() != "object_creation_expression" || !matches_children(n, &["name", "arguments"]) {
        return None;
    }
    let mut xs = children(n);
    let name = text(xs.next()?, s);
    children(xs.next()?).next().is_none().then_some(name)
}
fn target_methods<'g>(
    root: Node,
    s: &str,
    sites: &Sites<'g>,
) -> BTreeMap<(String, String), &'g str> {
    let mut out = BTreeMap::new();
    for class in children(root).filter(|x| x.kind() == "class_declaration") {
        // No abstract class, unknown parent/traits, attributes or dynamic construction hooks.
        if !matches_children(class, &["name", "declaration_list"]) {
            continue;
        }
        let Some(ty) = atom(class, "name", s) else {
            continue;
        };
        let Some(body) = class.child_by_field_name("body") else {
            continue;
        };
        let mut seen = BTreeSet::new();
        if children(body).any(|x| {
            x.kind() != "method_declaration"
                || atom(x, "name", s).is_none_or(|v| v.starts_with("__") || !seen.insert(key(v)))
        }) {
            continue;
        }
        for m in children(body) {
            if children(m).any(|x| {
                !matches!(
                    x.kind(),
                    "visibility_modifier"
                        | "name"
                        | "formal_parameters"
                        | "compound_statement"
                        | "primitive_type"
                ) || (x.kind() == "visibility_modifier"
                    && !text(x, s).eq_ignore_ascii_case("public"))
            }) {
                continue;
            }
            if !m
                .child_by_field_name("parameters")
                .is_some_and(|p| children(p).next().is_none())
                || m.child_by_field_name("body").is_none()
            {
                continue;
            }
            if let (Some(mname), Some(id)) = (atom(m, "name", s), sites.id(m, s)) {
                out.insert((key(ty), key(mname)), id);
            }
        }
    }
    out
}
fn owner_binding<'s>(call: Node, caller: Node, s: &'s str, var: &str) -> Option<&'s str> {
    let body = caller.child_by_field_name("body")?;
    let ps = caller.child_by_field_name("parameters")?;
    let mut stmts = children(body);
    let first = stmts.next()?;
    let second = stmts.next();
    if stmts.next().is_some() {
        return None;
    }
    let ret = second.unwrap_or(first);
    if ret.kind() != "return_statement" || exact_one(children(ret))? != call {
        return None;
    }
    if second.is_some() {
        if children(ps).next().is_some() || !matches_children(first, &["assignment_expression"]) {
            return None;
        }
        let assignment = first.named_child(0)?;
        let name = assignment.child_by_field_name("left")?;
        if name.kind() != "variable_name" || text(name, s) != var {
            return None;
        }
        simple_ctor(assignment.child_by_field_name("right")?, s)
    } else {
        let p = exact_one(children(ps))?;
        if p.kind() != "simple_parameter"
            || !matches_children(p, &["named_type", "variable_name"])
            || atom(p, "name", s) != Some(var)
        {
            return None;
        }
        let t = exact_one(children(p.child_by_field_name("type")?))?;
        (t.kind() == "name").then(|| text(t, s))
    }
}
pub(super) fn collect(
    f: &GraphFile,
    s: &str,
    root: Node,
    ns: &str,
    sites: &Sites,
) -> Vec<(String, Edge)> {
    let mut out = vec![];
    if children(root).any(|n| {
        !matches!(
            n.kind(),
            "php_tag" | "namespace_definition" | "class_declaration" | "function_definition"
        )
    }) {
        return out;
    }
    let targets = target_methods(root, s, sites);
    sites.calls(f, s, root, "member_call_expression", false, |n, r| {
        let found = (|| {
            let caller = method(n, "function_definition")?;
            if caller.parent() != Some(root) || sites.id(caller, s)? != r.from_node_id {
                return None;
            }
            let recv = n.child_by_field_name("object")?;
            let method = n.child_by_field_name("name")?;
            if recv.kind() != "variable_name"
                || method.kind() != "name"
                || children(n.child_by_field_name("arguments")?)
                    .next()
                    .is_some()
            {
                return None;
            }
            let var = text(recv, s);
            let spelling = text(method, s);
            let name = exact_one(children(recv))?;
            if name.kind() != "name"
                || format!("{}.{}", text(name, s), spelling) != r.reference_name
            {
                return None;
            }
            let ty = owner_binding(n, caller, s, var)?;
            let target = targets.get(&(key(ty), key(spelling)))?;
            let mut e = edge(r, target, "php-local-declared-member");
            e.metadata["dispatch"] = "possible-virtual".into();
            Some((qualified(ns, ty), e))
        })();
        out.extend(found)
    });
    out
}
