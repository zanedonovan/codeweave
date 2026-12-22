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
fn site(n: Node, s: &str) -> Option<Site> {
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
