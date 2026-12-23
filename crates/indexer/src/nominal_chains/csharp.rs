use super::*;
fn modifiers<'s>(n: Node, s: &'s str) -> BTreeSet<&'s str> {
    kids(n)
        .filter(|c| c.kind() == "modifier")
        .map(|c| txt(c, s))
        .collect()
}
fn sig(n: Node, s: &str) -> Option<(Signature, bool)> {
    let mods = modifiers(n, s);
    if mods
        .iter()
        .any(|m| !matches!(*m, "public" | "internal" | "private" | "static"))
        || f(n, "type_parameters").is_some()
    {
        return None;
    }
    let mut args = vec![];
    for p in kids(f(n, "parameters")?) {
        let t = f(p, "type")?;
        if p.kind() != "parameter"
            || t.kind() != "identifier"
            || kids(p).count() != 2
            || token(p, "=")
        {
            return None;
        }
        args.push(arg("", txt(t, s), true))
    }
    Some((
        Signature {
            args,
            private: !mods.contains("public") && !mods.contains("internal"),
        },
        mods.contains("static"),
    ))
}
fn class(n: Node, s: &str) -> Option<Class> {
    if kids(n).any(|p| {
        matches!(
            p.kind(),
            "base_list" | "type_parameter_list" | "parameter_list" | "attribute_list"
        )
    }) || modifiers(n, s)
        .iter()
        .any(|m| !matches!(*m, "public" | "internal" | "sealed" | "file"))
    {
        return None;
    }
    let mut c = Class::new(n);
    let body = f(n, "body")?;
    let cs: Vec<_> = kids(body)
        .filter(|p| p.kind() == "constructor_declaration")
        .collect();
    c.construct = if cs.is_empty() {
        Some(Signature {
            args: vec![],
            private: false,
        })
    } else {
        single(&cs)
            .and_then(|p| sig(*p, s))
            .filter(|(_, stat)| !*stat)
            .map(|(sig, _)| sig)
    };
    for m in kids(body) {
        let Some(k) = name(m, "name", s) else {
            continue;
        };
        if m.kind() == "constructor_declaration" {
            continue;
        }
        let fun = (|| {
            if m.kind() != "method_declaration" || f(m, "body").is_none() {
                return None;
            }
            let (sig, factory) = sig(m, s)?;
            let result = if factory {
                let t = f(m, "returns")?;
                if t.kind() != "identifier" {
                    return None;
                }
                Some(txt(t, s).into())
            } else {
                None
            };
            Some(Fun {
                at: m.start_byte(),
                sig,
                factory,
                result,
            })
        })();
        c.add(k, fun);
    }
    Some(c)
}
fn call(n: Node, s: &str) -> Option<Site> {
    let outer = f(n, "function")?;
    if outer.kind() != "member_access_expression" || kids(f(n, "arguments")?).next().is_some() {
        return None;
    }
    let member = name(outer, "name", s)?;
    let inner = f(outer, "expression")?;
    if inner.kind() != "invocation_expression" {
        return None;
    }
    let head = f(inner, "function")?;
    if head.kind() != "member_access_expression" {
        return None;
    }
    let owner = name(head, "expression", s)?;
    let factory = name(head, "name", s)?;
    let mut args = vec![];
    for v in kids(f(inner, "arguments")?) {
        let x = kids(v).next()?;
        if kids(v).count() != 1
            || v.kind() != "argument"
            || x.kind() != "object_creation_expression"
            || kids(f(x, "arguments")?).next().is_some()
            || f(x, "initializer").is_some()
        {
            return None;
        }
        args.push(arg("", name(x, "type", s)?, true))
    }
    Some(Site {
        at: n.start_byte(),
        first: owner.into(),
        factory: Some(factory.into()),
        args,
        member: Some(member.into()),
    })
}
pub(super) fn scan(root: Node, s: &str, file: &mut File, sites: &mut Vec<Site>) {
    for c in kids(root).filter(|n| n.kind() == "class_declaration") {
        if let Some(k) = name(c, "name", s) {
            file.add(k, class(c, s));
        }
    }
    for n in deep(root) {
        let k = n.kind();
        if k.starts_with("preproc_")
            || matches!(
                k,
                "using_directive"
                    | "extern_alias_directive"
                    | "namespace_declaration"
                    | "file_scoped_namespace_declaration"
            )
        {
            file.external = true;
        }
        if matches!(
            k,
            "variable_declarator"
                | "parameter"
                | "property_declaration"
                | "local_function_statement"
                | "type_parameter"
                | "single_variable_designation"
                | "method_declaration"
                | "event_declaration"
                | "foreach_statement"
        ) || (matches!(
            k,
            "class_declaration"
                | "struct_declaration"
                | "interface_declaration"
                | "record_declaration"
                | "delegate_declaration"
                | "enum_declaration"
        ) && n.parent() != Some(root))
        {
            if let Some(k) = name(n, "name", s) {
                file.shadows.insert(k.into());
            }
        }
        if k == "invocation_expression" {
            if let Some(site) = call(n, s) {
                sites.push(site)
            }
        }
    }
}

/// Only a non-overlapping lexical lifetime is accepted: one implicit local
/// initialized by a plain niladic constructor and immediately used as receiver.
pub(super) fn locals(root: Node, s: &str) -> Vec<(Site, String)> {
    let mut out = vec![];
    for c in kids(root).filter(|n| n.kind() == "class_declaration") {
        let Some(members) = f(c, "body") else {
            continue;
        };
        for m in kids(members).filter(|n| n.kind() == "method_declaration") {
            let row = (|| {
                let (signature, _) = sig(m, s)?;
                if !signature.args.is_empty() {
                    return None;
                }
                let b = f(m, "body")?;
                let stmts: Vec<_> = kids(b).collect();
                let [decl, stmt] = stmts.as_slice() else {
                    return None;
                };
                if decl.kind() != "local_declaration_statement"
                    || stmt.kind() != "expression_statement"
                {
                    return None;
                }
                let v = single(&kids(*decl).collect::<Vec<_>>()).copied()?;
                if v.kind() != "variable_declaration"
                    || f(v, "type")?.kind() != "implicit_type"
                    || kids(v).count() != 2
                {
                    return None;
                }
                let item = child(v, "variable_declarator")?;
                let local = name(item, "name", s)?;
                if kids(item).count() != 2 {
                    return None;
                }
                let make = child(item, "object_creation_expression")?;
                if kids(make).count() != 2 || kids(f(make, "arguments")?).next().is_some() {
                    return None;
                }
                let t = name(make, "type", s)?;
                let call = single(&kids(*stmt).collect::<Vec<_>>()).copied()?;
                if call.kind() != "invocation_expression"
                    || kids(f(call, "arguments")?).next().is_some()
                {
                    return None;
                }
                let sel = f(call, "function")?;
                if sel.kind() != "member_access_expression" || name(sel, "expression", s)? != local
                {
                    return None;
                }
                let method = name(sel, "name", s)?;
                Some((
                    Site {
                        at: call.start_byte(),
                        first: t.into(),
                        factory: None,
                        args: vec![],
                        member: Some(method.into()),
                    },
                    format!("{local}.{method}"),
                ))
            })();
            out.extend(row);
        }
    }
    out
}

// A real type or global alias named var can win over contextual type inference.
// This pass has no assembly classpath, so unknown global alias scopes fail closed.
pub(super) fn opaque_var_spelling(root: Node, s: &str) -> bool {
    deep(root).any(|n| {
        (n.kind() == "using_directive" && token(n, "global"))
            || (matches!(
                n.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "struct_declaration"
                    | "record_declaration"
                    | "delegate_declaration"
                    | "type_parameter"
            ) && name(n, "name", s) == Some("var"))
    })
}
