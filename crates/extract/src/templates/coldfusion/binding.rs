//! Strict straight-line receiver evidence. No interpretation of CFML, getInstance,
//! CreateObject, WireBox injection, application mappings, or init() side effects.
use super::{attr, identifier, path_name, text, Ast};

fn one(n: Ast<'_>, k: &str) -> bool {
    n.named_child_count() == 1 && n.named_child(0).is_some_and(|x| x.kind() == k)
}

/// The function body must be exactly (typed parameter + return), or a local
/// constructor declaration immediately followed by the return. Material after
/// the call cannot supply a binding. Only literals/variables are accepted as
/// arguments; named/dynamic member access cannot hitchhike on a proven call.
pub(super) fn type_for<'s>(
    call: Ast<'_>,
    src: &'s str,
    tag: Option<(&'s str, &'s str)>,
) -> Option<&'s str> {
    let member = call.child_by_field_name("function")?;
    let obj = member.child_by_field_name("object")?;
    let prop = member.child_by_field_name("property")?;
    let name = text(obj, src);
    if member.kind() != "member_expression"
        || obj.kind() != "identifier"
        || prop.kind() != "property_identifier"
        || !identifier(name)
        || text(member, src) != format!("{name}.{}", text(prop, src))
    {
        return None;
    }
    let args = call.child_by_field_name("arguments")?;
    if args.named_child_count() > 32
        || args.named_children(&mut args.walk()).any(|n| {
            !matches!(
                n.kind(),
                "number" | "identifier" | "true" | "false" | "null"
            )
        })
    {
        return None;
    }
    let ret = call.parent()?;
    if ret.kind() != "return_statement" || !one(ret, "call_expression") {
        return None;
    }
    let block = ret.parent()?;
    if matches!(block.kind(), "program" | "statement_block") && block.named_child_count() == 1 {
        let (key, ty) = if block.kind() == "program" {
            tag?
        } else {
            let f = block.parent()?;
            if !matches!(f.kind(), "function_declaration" | "method_definition") {
                return None;
            }
            let params = f.child_by_field_name("parameters")?;
            if params.named_child_count() != 2 {
                return None;
            }
            let t = params.named_child(0)?;
            let p = params.named_child(1)?;
            if t.kind() != "parameter_type" || p.kind() != "identifier" {
                return None;
            }
            (text(p, src), text(t, src))
        };
        return (name.eq_ignore_ascii_case(key) && path_name(ty)).then_some(ty);
    }
    if block.kind() != "statement_block"
        || block.named_child_count() != 2
        || block.named_child(1)? != ret
    {
        return None;
    }
    let decl = block.named_child(0)?;
    if decl.kind() != "variable_declaration" || !one(decl, "variable_declarator") {
        return None;
    }
    let var = decl.named_child(0)?;
    if !text(var.child_by_field_name("name")?, src).eq_ignore_ascii_case(name) {
        return None;
    }
    let new = var.child_by_field_name("value")?;
    if new.kind() != "new_expression"
        || new.child_by_field_name("arguments")?.named_child_count() != 0
    {
        return None;
    }
    let ty = text(new.child_by_field_name("constructor")?, src);
    path_name(ty).then_some(ty)
}

/// A tag script receives a typed argument only if the containing function has
/// exactly the argument and this script as its body. A <cfset>, conditional
/// declaration or a second argument vetoes the short-path certificate.
pub(super) fn tag_argument<'s>(script: Ast<'_>, src: &'s str) -> Option<(&'s str, &'s str)> {
    let tag = script.parent()?;
    let fun = tag.parent()?;
    if tag.kind() != "cf_script_tag" || fun.kind() != "cf_function_tag" {
        return None;
    }
    let mut cursor = fun.walk();
    let mut body = fun
        .named_children(&mut cursor)
        .filter(|n| n.kind() != "cf_attribute");
    let arg = body.next()?;
    if arg.kind() != "cf_selfclose_tag" || body.next()? != tag || body.next().is_some() {
        return None;
    }
    let open = text(arg, src).split_ascii_whitespace().next()?;
    if !open.eq_ignore_ascii_case("<cfargument") {
        return None;
    }
    let name = attr(arg, src, "name")?;
    let ty = attr(arg, src, "type")?;
    (identifier(name) && path_name(ty)).then_some((name, ty))
}
