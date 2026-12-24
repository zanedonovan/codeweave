use super::*;
pub(super) mod local;
fn modifiers<'s>(n: Node, s: &'s str) -> BTreeSet<&'s str> {
    child(n, "modifiers")
        .into_iter()
        .flat_map(kids)
        .map(|c| txt(c, s))
        .collect()
}
fn simple_type<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let t = child(n, "type_identifier")?;
    (n.kind() == "user_type" && kids(n).count() == 1 && txt(n, s) == txt(t, s)).then(|| txt(t, s))
}
fn decl_sig(n: Node, s: &str) -> Option<(Signature, bool)> {
    let mods = modifiers(n, s);
    if mods.iter().any(|m| {
        !matches!(
            *m,
            "private" | "fileprivate" | "public" | "internal" | "static" | "final"
        )
    }) || kids(n).any(|p| {
        matches!(
            p.kind(),
            "type_parameters" | "type_constraints" | "function_type" | "throws" | "throws_clause"
        )
    }) || token(n, "async")
        || token(n, "throws")
        || token(n, "?")
        || token(n, "!")
    {
        return None;
    }
    let mut args = vec![];
    for p in kids(n).filter(|p| p.kind() == "parameter") {
        if token(p, "=") || token(p, "...") {
            return None;
        }
        let label = name(p, "external_name", s).or_else(|| {
            kids(p)
                .find(|c| c.kind() == "simple_identifier")
                .map(|c| txt(c, s))
        })?;
        let t = child(p, "user_type")?;
        if kids(p).any(|c| !matches!(c.kind(), "simple_identifier" | "user_type")) {
            return None;
        }
        args.push(arg(
            if label == "_" { "" } else { label },
            simple_type(t, s)?,
            true,
        ));
    }
    Some((
        Signature {
            args,
            private: mods.contains("private"),
        },
        mods.contains("static"),
    ))
}
fn class(n: Node, s: &str) -> Option<Class> {
    // Attributes on the owner (e.g. @MainActor) change where a member is callable.
    if modifiers(n, s).iter().any(|m| {
        !matches!(
            *m,
            "private" | "fileprivate" | "internal" | "public" | "final" | "open"
        )
    }) || !token(n, "class")
        || kids(n).any(|p| {
            matches!(
                p.kind(),
                "type_parameters" | "inheritance_specifier" | "type_constraints"
            )
        })
    {
        return None;
    }
    let mut c = Class::new(n);
    let b = f(n, "body")?;
    let inits: Vec<_> = kids(b).filter(|v| v.kind() == "init_declaration").collect();
    c.construct = if inits.is_empty() {
        (!kids(b).any(|v| v.kind() == "property_declaration")).then(|| Signature {
            args: vec![],
            private: false,
        })
    } else {
        single(&inits)
            .and_then(|i| decl_sig(*i, s))
            .map(|(sig, _)| sig)
    };
    for m in kids(b) {
        if m.kind() == "property_declaration" {
            if let Some(k) = f(m, "name").and_then(|p| name(p, "bound_identifier", s)) {
                c.add(k, None)
            }
            continue;
        }
        let Some(k) = name(m, "name", s) else {
            continue;
        };
        let fun = (|| {
            if m.kind() != "function_declaration" || f(m, "body").is_none() {
                return None;
            }
            let (sig, factory) = decl_sig(m, s)?;
            let result = if factory {
                Some(simple_type(child(m, "user_type")?, s)?.into())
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
fn nav<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(Node<'a>, &'s str)> {
    if n.kind() != "navigation_expression" {
        return None;
    }
    let suffix = f(n, "suffix")?;
    if !token(suffix, ".") {
        return None;
    }
    Some((f(n, "target")?, name(suffix, "suffix", s)?))
}
fn parts(n: Node) -> Option<(Node, Node)> {
    let k: Vec<_> = kids(n).collect();
    let [base, suffix] = k.as_slice() else {
        return None;
    };
    if n.kind() != "call_expression" || suffix.kind() != "call_suffix" || kids(*suffix).count() != 1
    {
        return None;
    }
    Some((*base, child(*suffix, "value_arguments")?))
}
fn call(n: Node, s: &str) -> Option<Site> {
    let (head, args) = parts(n)?;
    if kids(args).next().is_some() {
        return None;
    }
    let (recv, member) = nav(head, s)?;
    let (base, params) = parts(recv)?;
    let (owner, factory) = if base.kind() == "simple_identifier" {
        (txt(base, s), None)
    } else {
        let (t, k) = nav(base, s)?;
        if t.kind() != "simple_identifier" {
            return None;
        }
        (txt(t, s), Some(k.into()))
    };
    let mut args = vec![];
    for a in kids(params) {
        if a.kind() != "value_argument" {
            return None;
        }
        let (t, inner) = parts(f(a, "value")?)?;
        if t.kind() != "simple_identifier" || kids(inner).next().is_some() {
            return None;
        }
        args.push(arg(
            f(a, "name").map(|n| txt(n, s)).unwrap_or(""),
            txt(t, s),
            true,
        ));
    }
    Some(Site {
        at: n.start_byte(),
        first: owner.into(),
        factory,
        args,
        member: Some(member.into()),
    })
}
pub(super) fn scan(root: Node, s: &str, file: &mut File, sites: &mut Vec<Site>) {
    for n in kids(root).filter(|n| n.kind() == "class_declaration") {
        if let Some(k) = name(n, "name", s) {
            file.add(k, class(n, s))
        } else if token(n, "extension") {
            if let Some(k) = f(n, "name").and_then(|t| simple_type(t, s)) {
                file.add(k, None)
            } else {
                file.external = true
            }
        }
    }
    for n in deep(root) {
        match n.kind() {
            "directive"
            | "import_declaration"
            | "compiler_control_statement"
            | "macro_declaration" => file.external = true,
            "parameter" | "function_declaration" | "typealias_declaration" | "type_parameter" => {
                if let Some(k) = kids(n)
                    .find(|c| matches!(c.kind(), "simple_identifier" | "type_identifier"))
                    .map(|c| txt(c, s))
                {
                    file.shadows.insert(k.into());
                }
                if n.kind() == "parameter" {
                    for k in kids(n).filter(|c| c.kind() == "simple_identifier") {
                        file.shadows.insert(txt(k, s).into());
                    }
                }
            }
            "pattern" => {
                for k in deep(n).filter(|c| c.kind() == "simple_identifier") {
                    file.shadows.insert(txt(k, s).into());
                }
            }
            "class_declaration" if n.parent() != Some(root) => {
                if let Some(k) = name(n, "name", s) {
                    file.shadows.insert(k.into());
                }
            }
            "call_expression" => {
                if let Some(site) = call(n, s) {
                    sites.push(site)
                }
            }
            _ => (),
        }
    }
}
