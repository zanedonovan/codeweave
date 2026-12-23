//! Narrow declaration evidence for the GoFrame reflected method signature.
use super::*;

#[derive(Clone, Debug)]
pub(super) struct TypeRef {
    pub qualifier: Option<String>,
    pub name: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Declaration {
    Struct,
    Named,
    Opaque,
}

pub(super) struct Handler {
    pub receiver: String,
    pub request: TypeRef,
    pub response: TypeRef,
    pub id: Option<String>,
    pub line: u32,
}

pub(super) fn generic(n: Ast<'_>) -> bool {
    n.child_by_field_name("type_parameters").is_some()
        || kids(n).any(|p| p.kind() == "type_parameter_list")
}

fn names(n: Ast<'_>) -> usize {
    (0..n.child_count())
        .filter(|i| n.field_name_for_child(*i as u32) == Some("name"))
        .count()
}

fn pointer(n: Ast<'_>) -> Option<Ast<'_>> {
    if n.kind() != "pointer_type" {
        return None;
    }
    let mut parts = kids(n);
    let head = parts.next()?;
    parts.next().is_none().then_some(head)
}

fn type_ref(n: Ast<'_>, src: &str) -> Option<TypeRef> {
    let (qualifier, name) = match n.kind() {
        "type_identifier" => (None, text(n, src)),
        "qualified_type" => (
            Some(field(n, "package", src)?.into()),
            field(n, "name", src)?,
        ),
        _ => return None,
    };
    Some(TypeRef {
        qualifier,
        name: name.into(),
    })
}

fn two(n: Ast<'_>) -> Option<[Ast<'_>; 2]> {
    let mut parts = kids(n);
    let a = parts.next()?;
    let b = parts.next()?;
    (parts.next().is_none()
        && [a, b]
            .iter()
            .all(|p| p.kind() == "parameter_declaration" && names(*p) <= 1))
    .then_some([a, b])
}

pub(super) fn signature(
    n: Ast<'_>,
    src: &str,
    imports: &[(Option<String>, String)],
    id: Option<String>,
    line: u32,
) -> Option<Handler> {
    let name = field(n, "name", src)?;
    if !name.chars().next()?.is_uppercase() || matches!(name, "Init" | "Shut") || generic(n) {
        return None;
    }
    let mut receiver = kids(n.child_by_field_name("receiver")?);
    let r = receiver.next()?;
    if receiver.next().is_some() || names(r) > 1 {
        return None;
    }
    let ty = r.child_by_field_name("type")?;
    let r = type_ref(pointer(ty).unwrap_or(ty), src)?;
    if r.qualifier.is_some() {
        return None;
    }
    let [ctx, req] = two(n.child_by_field_name("parameters")?)?;
    let ctx = type_ref(ctx.child_by_field_name("type")?, src)?;
    if ctx.name != "Context"
        || !imports.iter().any(|(local, m)| {
            m == "context"
                && ctx.qualifier.as_deref() == Some(local.as_deref().unwrap_or("context"))
        })
    {
        return None;
    }
    let request = type_ref(pointer(req.child_by_field_name("type")?)?, src)?;
    if !request.name.ends_with("Req") {
        return None;
    }

    // The pinned binder requires two results, a last result implementing error,
    // and a reflected type name ending in Res for the first result. It expressly
    // permits named non-struct first results. We prove only simple named types
    // and the unshadowed predeclared error, not general interface satisfaction.
    let [res, err] = two(n.child_by_field_name("result")?)?;
    let err = err.child_by_field_name("type")?;
    if err.kind() != "type_identifier" || text(err, src) != "error" {
        return None;
    }
    let ty = res.child_by_field_name("type")?;
    let response = type_ref(pointer(ty).unwrap_or(ty), src)?;
    if !response.name.ends_with("Res") {
        return None;
    }
    Some(Handler {
        receiver: r.name,
        request,
        response,
        id,
        line,
    })
}

pub(super) fn decl_kind(n: Ast<'_>) -> Declaration {
    if n.kind() != "type_spec" || generic(n) {
        Declaration::Opaque
    } else if n
        .child_by_field_name("type")
        .is_some_and(|t| t.kind() == "struct_type")
    {
        Declaration::Struct
    } else {
        Declaration::Named
    }
}

// Package declarations may hide the predeclared error even in another file.
// File imports are checked separately in the owning scope.
pub(super) fn shadows_error(root: Ast<'_>, src: &str) -> bool {
    let mut top = kids(root).filter(|n| {
        matches!(
            n.kind(),
            "type_declaration" | "var_declaration" | "const_declaration" | "function_declaration"
        )
    });
    top.any(|n| {
        if n.kind() == "function_declaration" {
            return field(n, "name", src) == Some("error");
        }
        let mut stack = vec![n];
        while let Some(x) = stack.pop() {
            if matches!(
                x.kind(),
                "type_spec" | "type_alias" | "var_spec" | "const_spec"
            ) {
                if (0..x.child_count()).any(|i| {
                    x.field_name_for_child(i as u32) == Some("name")
                        && x.child(i).is_some_and(|v| text(v, src) == "error")
                }) {
                    return true;
                }
            } else {
                stack.extend(kids(x));
            }
        }
        false
    })
}
