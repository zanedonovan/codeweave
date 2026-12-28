use super::*;
fn marker(n: Node, k: &str) -> bool {
    token(n, k) || kids(n).any(|p| p.kind() == k)
}
fn fields(n: Node, s: &str) -> BTreeMap<String, Option<String>> {
    let mut out = BTreeMap::new();
    for d in kids(n).filter(|p| p.kind() == "declaration") {
        let t = child(d, "type_identifier");
        for f in kids(d)
            .filter(|p| p.kind() == "initialized_identifier_list")
            .flat_map(kids)
        {
            if let Some(id) = child(f, "identifier") {
                out.entry(txt(id, s).into())
                    .and_modify(|p| *p = None)
                    .or_insert_with(|| t.map(|x| txt(x, s).into()));
            }
        }
    }
    out
}
fn sig(p: Node, s: &str, fields: &BTreeMap<String, Option<String>>) -> Option<Signature> {
    let mut args = vec![];
    for a in kids(p) {
        if a.kind() != "formal_parameter" {
            return None;
        }
        let t = if let Some(c) = child(a, "constructor_param") {
            if !marker(c, "this") || kids(c).count() != 2 {
                return None;
            }
            fields.get(txt(child(c, "identifier")?, s))?.as_deref()?
        } else {
            if kids(a).count() != 2 {
                return None;
            }
            txt(child(a, "type_identifier")?, s)
        };
        if t != "int" {
            return None;
        }
        args.push(arg("", t, false));
    }
    Some(Signature {
        args,
        private: false,
    })
}
fn ctype(n: Node, s: &str) -> Option<Class> {
    let mut c = Class::new(n);
    if kids(n).any(|x| matches!(x.kind(), "interfaces" | "mixins" | "type_parameters"))
        || token(n, "abstract")
        || token(n, "mixin")
    {
        return None;
    }
    if let Some(parent) = f(n, "superclass") {
        let t = child(parent, "type_identifier")?;
        if kids(parent).count() != 1 {
            return None;
        }
        c.parent = Some(txt(t, s).into())
    }
    let body = f(n, "body")?;
    let fs = fields(body, s);
    let mut ctors = 0;
    let mut ordinary = None;
    for name in fs.keys() {
        c.add(name, None);
    }
    for d in kids(body) {
        let Some(m) = kids(d).find(|x| {
            matches!(
                x.kind(),
                "function_signature"
                    | "constructor_signature"
                    | "factory_constructor_signature"
                    | "redirecting_factory_constructor_signature"
                    | "getter_signature"
                    | "setter_signature"
            )
        }) else {
            continue;
        };
        if matches!(
            m.kind(),
            "constructor_signature"
                | "factory_constructor_signature"
                | "redirecting_factory_constructor_signature"
        ) {
            ctors += 1;
            let owner = name(n, "name", s)?;
            let ids: Vec<_> = kids(m)
                .filter(|p| p.kind() == "identifier")
                .map(|p| txt(p, s))
                .collect();
            if ids.first().copied() != Some(owner) {
                continue;
            }
            let params = child(m, "formal_parameter_list")?;
            let signature = sig(params, s, &fs);
            match ids.as_slice() {
                [_] if m.kind() == "constructor_signature" => {
                    if ordinary.is_some()
                        || kids(d).any(|p| matches!(p.kind(), "initializers" | "redirection"))
                    {
                        ordinary = Some(None)
                    } else {
                        ordinary = Some(signature)
                    }
                }
                [_, named] => {
                    let fun = signature
                        .filter(|_| {
                            m.kind() == "factory_constructor_signature"
                                && d.next_named_sibling()
                                    .is_some_and(|b| b.kind() == "function_body")
                        })
                        .map(|sig| Fun {
                            at: d.start_byte(),
                            sig,
                            factory: true,
                            result: Some(owner.into()),
                        });
                    c.add(named, fun);
                }
                _ => (),
            }
        } else if let Some(k) = name(m, "name", s) {
            let fun = (|| {
                if m.kind() != "function_signature"
                    || d.next_named_sibling()?.kind() != "function_body"
                {
                    return None;
                }
                let factory = marker(d, "static");
                let sig = sig(child(m, "formal_parameter_list")?, s, &fs)?;
                let result = if factory {
                    let t = child(m, "type_identifier")?;
                    if kids(m).any(|p| {
                        matches!(
                            p.kind(),
                            "type_arguments" | "nullable_type" | "type_parameters"
                        )
                    }) || token(m, "?")
                    {
                        return None;
                    }
                    Some(txt(t, s).into())
                } else {
                    None
                };
                Some(Fun {
                    at: d.start_byte(),
                    sig,
                    factory,
                    result,
                })
            })();
            c.add(k, fun);
        }
    }
    c.construct = if ctors == 0 && fs.is_empty() {
        Some(Signature {
            args: vec![],
            private: false,
        })
    } else {
        ordinary.flatten()
    };
    Some(c)
}
fn args(n: Node, s: &str) -> Option<(usize, Vec<Arg>)> {
    let args = child(child(n, "argument_part")?, "arguments")?;
    let mut v = vec![];
    for a in kids(args) {
        if a.kind() != "argument" || kids(a).count() != 1 {
            return None;
        }
        let i = child(a, "decimal_integer_literal")?;
        if !txt(i, s).bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        v.push(arg("", "int", false));
    }
    Some((args.start_byte(), v))
}
fn access<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let a = child(n, "unconditional_assignable_selector")?;
    Some(txt(child(a, "identifier")?, s))
}
pub(super) fn site(n: Node, s: &str) -> Option<Site> {
    let seq: Vec<_> = kids(n).collect();
    let (first, fac, inner, member, outer) = match seq.as_slice() {
        [f, a] => (*f, None, *a, None, None),
        [f, a, m, b] => (*f, None, *a, Some(access(*m, s)?), Some(*b)),
        [f, fac, a, m, b] => (
            *f,
            Some(access(*fac, s)?),
            *a,
            Some(access(*m, s)?),
            Some(*b),
        ),
        _ => return None,
    };
    if first.kind() != "identifier" {
        return None;
    }
    let (at, items) = args(inner, s)?;
    let at = if let Some(outer) = outer {
        let (at, a) = args(outer, s)?;
        if !a.is_empty() {
            return None;
        }
        at
    } else {
        at
    };
    Some(Site {
        at,
        first: txt(first, s).into(),
        factory: fac.map(Into::into),
        args: items,
        member: member.map(Into::into),
    })
}
pub(super) fn scan(root: Node, s: &str, file: &mut File, sites: &mut Vec<Site>) {
    for c in kids(root).filter(|n| n.kind() == "class_definition") {
        if let Some(k) = name(c, "name", s) {
            file.add(k, ctype(c, s));
        }
    }
    for n in deep(root) {
        match n.kind() {
            "library_import"
            | "import_or_export"
            | "part_directive"
            | "part_of_directive"
            | "extension_declaration"
            | "extension_type_declaration" => file.external = true,
            "initialized_variable_definition"
            | "formal_parameter"
            | "function_signature"
            | "type_alias"
            | "type_parameter"
            | "enum_declaration"
            | "mixin_declaration"
            | "initialized_identifier" => {
                if let Some(k) =
                    name(n, "name", s).or_else(|| child(n, "identifier").map(|c| txt(c, s)))
                {
                    file.shadows.insert(k.into());
                }
            }
            "expression_statement" => {
                if let Some(s) = site(n, s) {
                    sites.push(s)
                }
            }
            _ => (),
        }
    }
}

/// A closed top-level function body. Only supported local declarations or
/// a nonnullable, ordinary parameter qualify the receiver. Exact call and
/// constructor coordinates are joined with the raw graph by the bridge.
pub(super) struct Local {
    pub site: Site,
    pub expected: String,
    pub caller_at: usize,
    pub caller: String,
    pub construction: Option<(usize, String)>,
}
fn ordinary_local_type(n: Node, s: &str) -> Option<(String, BTreeMap<String, String>)> {
    if n.kind() != "class_definition"
        || n.children(&mut n.walk()).find(|x| !x.is_extra())?.kind() != "class"
        || kids(n).count() != 2
    {
        return None;
    }
    let body = f(n, "body")?;
    let decls = kids(body).collect::<Vec<_>>();
    // This local profile does not model fields, explicit constructors,
    // inherited classes, extension types, or bodyless/unsupported members.
    if decls.len() % 2 != 0 {
        return None;
    }
    let mut results = BTreeMap::new();
    for pair in decls.chunks_exact(2) {
        let [method, body] = [pair[0], pair[1]];
        if method.kind() != "method_signature"
            || kids(method).count() != 1
            || method
                .children(&mut method.walk())
                .any(|n| !n.is_extra() && n.kind() != "function_signature")
            || marker(method, "static")
            || body.kind() != "function_body"
            || token(body, "async")
            || token(body, "sync")
            || kids(body).count() != 1
            || child(body, "block").is_none()
        {
            return None;
        }
        let sig = child(method, "function_signature")?;
        let parts = kids(sig).collect::<Vec<_>>();
        let [result, name, params] = parts.as_slice() else {
            return None;
        };
        if params.kind() != "formal_parameter_list" || f(sig, "name") != Some(*name) {
            return None;
        }
        let result = ordinary_identifier(*result, s, "type_identifier")?;
        let name = ordinary_identifier(*name, s, "identifier")?;
        if results.insert(name.into(), result.into()).is_some() {
            return None;
        }
    }
    let k = name(n, "name", s)?;
    ctype(n, s)?;
    Some((k.into(), results))
}
fn ordinary_identifier<'s>(n: Node, s: &'s str, kind: &str) -> Option<&'s str> {
    let v = txt(n, s);
    (n.kind() == kind && crate::resolution::ident(v)).then_some(v)
}
fn local_call<'s>(n: Node, s: &'s str) -> Option<(&'s str, &'s str, usize)> {
    if n.kind() != "return_statement" {
        return None;
    }
    let seq = kids(n).collect::<Vec<_>>();
    let [id, member, selector] = seq.as_slice() else {
        return None;
    };
    let receiver = ordinary_identifier(*id, s, "identifier")?;
    let m = access(*member, s)?;
    if !crate::resolution::ident(m) || m.starts_with('_') {
        return None;
    }
    let (at, params) = args(*selector, s)?;
    if !params.is_empty() {
        return None;
    }
    Some((receiver, m, at))
}
fn fresh_local<'s>(n: Node, s: &'s str) -> Option<(&'s str, &'s str, usize)> {
    if n.kind() != "local_variable_declaration" || kids(n).count() != 1 {
        return None;
    }
    let decl = child(n, "initialized_variable_definition")?;
    let seq = kids(decl).collect::<Vec<_>>();
    let [inference, local, ty, ctor] = seq.as_slice() else {
        return None;
    };
    if inference.kind() != "inferred_type"
        || txt(*inference, s) != "var"
        || f(decl, "name") != Some(*local)
    {
        return None;
    }
    let local = ordinary_identifier(*local, s, "identifier")?;
    let ty = ordinary_identifier(*ty, s, "identifier")?;
    let (at, params) = args(*ctor, s)?;
    if !params.is_empty() {
        return None;
    }
    Some((local, ty, at))
}
fn typed<'s>(n: Node, s: &'s str) -> Option<(&'s str, &'s str)> {
    if n.kind() != "formal_parameter" || token(n, "?") || token(n, "=") {
        return None;
    }
    let seq = kids(n).collect::<Vec<_>>();
    let [ty, local] = seq.as_slice() else {
        return None;
    };
    if f(n, "name") != Some(*local) {
        return None;
    }
    Some((
        ordinary_identifier(*local, s, "identifier")?,
        ordinary_identifier(*ty, s, "type_identifier")?,
    ))
}
pub(super) fn locals(root: Node, s: &str) -> Vec<Local> {
    let types = kids(root)
        .filter_map(|n| ordinary_local_type(n, s))
        .collect::<BTreeMap<_, _>>();
    let mut out = Vec::new();
    for sig in kids(root).filter(|n| n.kind() == "function_signature") {
        let row = (|| {
            let seq = kids(sig).collect::<Vec<_>>();
            let [result, caller, params] = seq.as_slice() else {
                return None;
            };
            if params.kind() != "formal_parameter_list" || f(sig, "name") != Some(*caller) {
                return None;
            }
            let result = ordinary_identifier(*result, s, "type_identifier")?;
            let caller = ordinary_identifier(*caller, s, "identifier")?;
            let body = sig.next_named_sibling()?;
            if body.kind() != "function_body"
                || token(body, "async")
                || token(body, "sync")
                || kids(body).count() != 1
            {
                return None;
            }
            let statements = kids(child(body, "block")?).collect::<Vec<_>>();
            let ps = kids(*params).collect::<Vec<_>>();
            let (local, ty, construction, return_stmt) =
                match (ps.as_slice(), statements.as_slice()) {
                    ([], [binding, statement]) => {
                        let (l, t, at) = fresh_local(*binding, s)?;
                        (l, t, Some((at, t.into())), *statement)
                    }
                    ([param], [statement]) => {
                        let (l, t) = typed(*param, s)?;
                        (l, t, None, *statement)
                    }
                    _ => return None,
                };
            if local == ty {
                return None;
            }
            let (receiver, member, at) = local_call(return_stmt, s)?;
            if receiver != local || types.get(ty)?.get(member)?.as_str() != result {
                return None;
            }
            Some(Local {
                site: Site {
                    at,
                    first: ty.into(),
                    factory: None,
                    args: vec![],
                    member: Some(member.into()),
                },
                expected: format!("{local}.{member}"),
                caller_at: sig.start_byte(),
                caller: caller.into(),
                construction,
            })
        })();
        if let Some(row) = row {
            out.push(row);
        }
    }
    out
}
