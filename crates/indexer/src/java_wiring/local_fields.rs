//! A narrow default-package, same-compilation-unit receiver certificate.
//! No classpath, import, injection or runtime dispatch is inferred.
use super::{Ast, Edge, GraphFile, Node, edge, kids, point, text};
use std::collections::BTreeMap;

fn name<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    let v = text(n.child_by_field_name("name")?, src);
    crate::resolution::ident(v).then_some(v)
}
fn modifiers(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    kids(n)
        .find(|x| x.kind() == "modifiers")
        .into_iter()
        .flat_map(|x| (0..x.child_count()).filter_map(move |i| x.child(i)))
        .filter(|x| !x.is_extra())
}
fn ordinary_method(n: Ast<'_>) -> bool {
    n.kind() == "method_declaration"
        && modifiers(n).all(|m| {
            matches!(
                m.kind(),
                "public" | "private" | "protected" | "final" | "synchronized" | "strictfp"
            )
        })
        && n.child_by_field_name("type_parameters").is_none()
        && !kids(n).any(|x| x.kind() == "throws")
        && n.child_by_field_name("body").is_some()
}
fn symbol<'a>(f: &'a GraphFile, class: &str, n: Ast<'_>, src: &str) -> Option<&'a Node> {
    let nm = name(n, src)?;
    let q = format!("{class}::{nm}");
    let start = point(n, src);
    let p = n.end_position();
    let end = (
        p.row as u32 + 1,
        src[n.end_byte() - p.column..n.end_byte()]
            .encode_utf16()
            .count() as u32,
    );
    let mut hits = f.nodes.iter().filter(|x| {
        x.kind == "method"
            && x.name == nm
            && x.qualified_name == q
            && start <= (x.start_line, x.start_column)
            && (x.end_line, x.end_column) <= end
            && x.metadata.get("model").is_none()
    });
    let x = hits.next()?;
    (hits.next().is_none() && f.nodes.iter().filter(|a| a.id == x.id).count() == 1).then_some(x)
}
fn field_call<'s>(method: Ast<'_>, src: &'s str) -> Option<(&'s str, &'s str, (u32, u32))> {
    if !ordinary_method(method) {
        return None;
    }
    let mut statements = kids(method.child_by_field_name("body")?);
    let statement = statements.next()?;
    if statement.kind() != "expression_statement" || statements.next().is_some() {
        return None;
    }
    let mut expressions = kids(statement);
    let call = expressions.next()?;
    if expressions.next().is_some()
        || call.kind() != "method_invocation"
        || call.child_by_field_name("type_arguments").is_some()
        || kids(call.child_by_field_name("arguments")?)
            .next()
            .is_some()
    {
        return None;
    }
    let receiver = call.child_by_field_name("object")?;
    if receiver.kind() != "field_access" || receiver.child_by_field_name("object")?.kind() != "this"
    {
        return None;
    }
    let field = receiver.child_by_field_name("field")?;
    let field_name = text(field, src);
    let target = name(call, src)?;
    (field.kind() == "identifier" && crate::resolution::ident(field_name)).then_some((
        field_name,
        target,
        point(call, src),
    ))
}

pub(super) fn edges(f: &GraphFile, src: &str, root: Ast<'_>) -> Vec<Edge> {
    // Java Unicode escapes are translated before tokenization; this profile
    // must not certify a different lexical program than the compiler sees.
    if src.contains("\\u") {
        return Vec::new();
    }
    let mut classes = BTreeMap::new();
    for class in kids(root) {
        if class.kind() != "class_declaration"
            || ["superclass", "interfaces", "type_parameters"]
                .iter()
                .any(|k| class.child_by_field_name(k).is_some())
            || !modifiers(class).all(|m| matches!(m.kind(), "public" | "final" | "strictfp"))
        {
            return Vec::new();
        }
        let (Some(cls), Some(body)) = (name(class, src), class.child_by_field_name("body")) else {
            return Vec::new();
        };
        if modifiers(class).any(|m| m.kind() == "public")
            && std::path::Path::new(&f.path)
                .file_stem()
                .and_then(|s| s.to_str())
                != Some(cls)
        {
            return Vec::new();
        }
        if classes.insert(cls, body).is_some() {
            return Vec::new();
        }
        // Exclude nested types, anonymous-class bodies and generic shadowing
        // anywhere in the class, not only inside the candidate method.
        let mut stack: Vec<_> = kids(body).collect();
        while let Some(n) = stack.pop() {
            if matches!(
                n.kind(),
                "class_body"
                    | "class_declaration"
                    | "interface_declaration"
                    | "record_declaration"
                    | "annotation_type_declaration"
                    | "enum_declaration"
                    | "type_parameter"
            ) {
                return Vec::new();
            }
            stack.extend(kids(n));
        }
    }
    let mut out = Vec::new();
    for (&cls, &body) in &classes {
        let mut fields = BTreeMap::<&str, Vec<Option<&str>>>::new();
        for field in kids(body).filter(|n| n.kind() == "field_declaration") {
            let ty = field
                .child_by_field_name("type")
                .filter(|t| t.kind() == "type_identifier")
                .filter(|_| {
                    modifiers(field).all(|m| {
                        matches!(
                            m.kind(),
                            "public" | "private" | "protected" | "final" | "volatile" | "transient"
                        )
                    })
                })
                .map(|t| text(t, src));
            for decl in kids(field).filter(|n| n.kind() == "variable_declarator") {
                if let Some(nm) = name(decl, src) {
                    fields
                        .entry(nm)
                        .or_default()
                        .push(ty.filter(|_| decl.child_by_field_name("dimensions").is_none()));
                }
            }
        }
        for method in kids(body).filter(|n| n.kind() == "method_declaration") {
            let Some((field, target, (l, c))) = field_call(method, src) else {
                continue;
            };
            let Some([Some(target_cls)]) = fields.get(field).map(Vec::as_slice) else {
                continue;
            };
            if *target_cls == cls {
                continue;
            }
            let Some(&target_body) = classes.get(target_cls) else {
                continue;
            };
            let mut candidates = kids(target_body)
                .filter(|n| n.kind() == "method_declaration" && name(*n, src) == Some(target));
            let Some(m) = candidates.next() else { continue };
            if candidates.next().is_some()
                || !ordinary_method(m)
                || modifiers(m).any(|m| matches!(m.kind(), "private" | "protected"))
                || m.child_by_field_name("parameters")
                    .is_none_or(|p| kids(p).next().is_some())
            {
                continue;
            }
            let (Some(caller), Some(dst)) =
                (symbol(f, cls, method, src), symbol(f, target_cls, m, src))
            else {
                continue;
            };
            let reference = format!("{field}.{target}");
            let mut exact = f.references.iter().filter(|r| {
                r.from_node_id == caller.id
                    && r.reference_kind == "calls"
                    && r.reference_name == reference
                    && (r.line, r.column) == (l, c)
            });
            if exact.next().is_none() || exact.next().is_some() {
                continue;
            }
            let mut e = edge(
                &caller.id,
                &dst.id,
                "calls",
                l,
                c,
                "java-local-explicit-field-member",
            );
            e.metadata["dispatch"] = "possible-virtual".into();
            out.push(e);
        }
    }
    out
}
