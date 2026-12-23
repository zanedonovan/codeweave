//! An explicit new, unlike creator-application syntax, does not depend on Scala 3.
use super::*;
pub(super) fn bind(u: &Unit, n: Node, r: &Reference) -> Option<(Proof, Edge)> {
    let fun = n.child_by_field_name("function")?;
    let recv = fun.child_by_field_name("value")?;
    let m = fun.child_by_field_name("field")?;
    if fun.kind() != "field_expression"
        || recv.kind() != "identifier"
        || m.kind() != "identifier"
        || children(n.child_by_field_name("arguments")?)
            .next()
            .is_some()
    {
        return None;
    }
    let name = text(m, u.s);
    if r.reference_name != format!("{}.{}", text(recv, u.s), name) {
        return None;
    }
    let caller = method(n, "function_definition")?;
    let body = caller.child_by_field_name("body")?;
    if u.sites.id(caller, u.s)? != r.from_node_id
        || !clean(caller)
        || body.kind() != "block"
        || children(exact_one(direct(caller, "parameters"))?)
            .next()
            .is_some()
    {
        return None;
    }
    let mut statements = children(body);
    let binding = statements.next()?;
    if statements.next()? != n || statements.next().is_some() || binding.kind() != "val_definition"
    {
        return None;
    }
    let pat = binding.child_by_field_name("pattern")?;
    if pat.kind() != "identifier"
        || text(pat, u.s) != text(recv, u.s)
        || binding.child_by_field_name("type").is_some()
    {
        return None;
    }
    let construct = binding.child_by_field_name("value")?;
    if construct.kind() != "instance_expression" {
        return None;
    }
    // Supported Scala grammars represent new T() as either a nested call or a type & arguments pair.
    let xs: Vec<_> = children(construct).collect();
    let (ty, args) = match xs.as_slice() {
        [c] if c.kind() == "call_expression" => (
            c.child_by_field_name("function")?,
            c.child_by_field_name("arguments")?,
        ),
        [t, a] if a.kind() == "arguments" => (*t, *a),
        _ => return None,
    };
    if !matches!(ty.kind(), "identifier" | "type_identifier") || children(args).next().is_some() {
        return None;
    }
    let owner = caller.parent()?.parent()?;
    let mut proof = Proof::default();
    if owner.kind() != "object_definition"
        || u.resolve(named(owner, u.s)?, &mut proof)? != owner
        || owner.child_by_field_name("extend").is_some()
    {
        return None;
    }
    let class = u.resolve(text(ty, u.s), &mut proof)?;
    if class.kind() != "class_definition"
        || children(class).any(|x| {
            !matches!(
                x.kind(),
                "identifier" | "template_body" | "class_parameters"
            )
        })
        || direct(class, "class_parameters").any(|x| children(x).next().is_some())
        || class
            .child_by_field_name("body")
            .is_some_and(|b| children(b).any(|m| named(m, u.s) == Some("this")))
    {
        return None;
    }
    let method = same_member(class, name, u.s)?;
    let mut e = edge(r, u.sites.id(method, u.s)?, "scala-local-declared-member");
    e.metadata["dispatch"] = "possible-virtual".into();
    Some((proof, e))
}
