use super::*;
fn descendants<'a>(n: Node<'a>, kind: &str) -> Vec<Node<'a>> {
    let mut out = vec![];
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        if x.kind() == kind {
            out.push(x)
        }
        stack.extend(kids(x));
    }
    out
}
fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut i = kids(n);
    let first = i.next()?;
    i.next().is_none().then_some(first)
}
struct Reg<'a> {
    kind: &'a str,
    name: String,
    l: u32,
    c: u32,
    has_body: bool,
    has_type_arguments: bool,
}
fn decl_call<'a>(n: Node, src: &'a str, swift: bool) -> Option<Reg<'a>> {
    if n.kind() != "call_expression" {
        return None;
    }
    let mut base = n;
    if !swift {
        if let Some(inner) = kids(n).next().filter(|x| x.kind() == "call_expression") {
            base = inner;
        }
    }
    let ident = kids(base)
        .next()
        .filter(|p| p.kind() == "simple_identifier")?;
    let kind = t(ident, src);
    let suffix = find(base, "call_suffix")?;
    let arglist = find(suffix, "value_arguments")?;
    let arg = only(arglist)?
        .child_by_field_name("value")
        .or_else(|| kids(only(arglist)?).next())?;
    // A Kotlin character literal is not a String-valued DSL registration.
    if !swift && arg.kind() != "string_literal" {
        return None;
    }
    let name = string(arg, src)?;
    // Only direct DSL registrations, never calls nested in an action or another expression.
    let has_body = if swift {
        find(suffix, "lambda_literal").is_some()
    } else {
        find(n, "call_suffix").is_some_and(|s| find(s, "annotated_lambda").is_some())
    };
    let (l, literal_col) = at(arg, src);
    let c = literal_col + 1;
    Some(Reg {
        kind,
        name,
        l,
        c,
        has_body,
        has_type_arguments: find(suffix, "type_arguments").is_some(),
    })
}
pub(super) fn scan(u: &mut Unit, g: &GraphFile, src: &str) {
    scan_inner(u, g, src, false)
}
pub(super) fn scan_inner(u: &mut Unit, g: &GraphFile, src: &str, fragment: bool) {
    let swift = g.language == "swift";
    let Some(tree) = parse(&g.language, src).filter(|tr| !tr.root_node().has_error()) else {
        return;
    };
    let root = tree.root_node();
    let imports = if swift {
        kids(root)
            .filter(|n| n.kind() == "import_declaration")
            .map(|v| t(v, src).trim().to_owned())
            .collect::<BTreeSet<_>>()
    } else {
        find(root, "import_list")
            .into_iter()
            .flat_map(kids)
            .filter(|n| n.kind() == "import_header")
            .map(|v| t(v, src).trim().trim_end_matches(';').trim().into())
            .collect()
    };
    if !fragment && swift && !imports.contains("import ExpoModulesCore") {
        return;
    }
    if !fragment && !swift && !imports.contains("import expo.modules.kotlin.modules.Module") {
        return;
    }
    let syntax_only =
        !swift && !imports.contains("import expo.modules.kotlin.modules.ModuleDefinition");
    // Only the literal, unambiguous import context is supported for tentative
    // Kotlin registrations. Competing imports/aliases/star scopes are not proof.
    if !fragment && syntax_only && imports.len() != 1 {
        return;
    }

    // Reject locally declared replacements (e.g. a function literally named AsyncFunction).
    let reserved = [
        "Module",
        "ModuleDefinition",
        "Name",
        "AsyncFunction",
        "Function",
        "Property",
        "Constants",
    ];
    for n in descendants(root, "class_declaration")
        .into_iter()
        .chain(descendants(root, "function_declaration"))
    {
        let name = if n.kind() == "function_declaration" {
            find(n, "simple_identifier")
        } else {
            find(n, "type_identifier")
        };
        if name.is_some_and(|n| reserved.contains(&t(n, src))) {
            return;
        }
    }
    if syntax_only {
        for kind in [
            "variable_declaration",
            "type_alias",
            "object_declaration",
            "parameter",
            "class_parameter",
        ] {
            if descendants(root, kind).into_iter().any(|d| {
                kids(d).any(|n| {
                    matches!(n.kind(), "simple_identifier" | "type_identifier")
                        && reserved.contains(&t(n, src))
                })
            }) {
                return;
            }
        }
    }
    let platform = if swift { "ios" } else { "android" };
    for class in kids(root).filter(|n| n.kind() == "class_declaration") {
        let Some(cname) = find(class, "type_identifier").map(|v| t(v, src)) else {
            continue;
        };
        let inherited = if swift {
            kids(class)
                .filter(|n| n.kind() == "inheritance_specifier")
                .any(|n| t(n, src).trim() == "Module")
        } else {
            kids(class)
                .filter(|n| n.kind() == "delegation_specifier")
                .any(|n| t(n, src).trim() == "Module()")
        };
        if !inherited {
            continue;
        }
        let Some(owner) = symbol(
            g,
            "class",
            cname,
            class.start_position().row as u32 + 1,
            class.end_position().row as u32 + 1,
        ) else {
            continue;
        };
        let Some(b) = find(class, "class_body") else {
            continue;
        };
        let mut defs = kids(b).filter(|n| {
            n.kind() == "function_declaration"
                && find(*n, "simple_identifier").is_some_and(|v| t(v, src) == "definition")
        });
        let Some(def) = defs.next() else { continue };
        if defs.next().is_some() {
            continue;
        }
        let Some(body) = find(def, "function_body") else {
            continue;
        };
        let stmt = if swift {
            if !kids(def).any(|p| p.kind() == "user_type" && t(p, src) == "ModuleDefinition") {
                continue;
            }
            find(body, "statements")
        } else {
            only(body)
                .filter(|p| {
                    p.kind() == "call_expression"
                        && kids(*p).next().is_some_and(|q| {
                            q.kind() == "simple_identifier" && t(q, src) == "ModuleDefinition"
                        })
                })
                .and_then(|call| find(call, "call_suffix"))
                .and_then(|s| find(s, "annotated_lambda"))
                .and_then(|s| find(s, "lambda_literal"))
                .and_then(|s| find(s, "statements"))
        };
        let Some(stmts) = stmt else { continue };
        if syntax_only && stmts.named_child_count() > sites::MAX_SITES_PER_OWNER + 1 {
            continue;
        }
        if kids(stmts).any(|s| s.kind() != "call_expression") {
            continue;
        }
        let regs = kids(stmts)
            .filter_map(|n| decl_call(n, src, swift))
            .collect::<Vec<_>>();
        let reserved = |n: Node| {
            let a = kids(n).next()?;
            let fun = if a.kind() == "call_expression" {
                kids(a).next()?
            } else {
                a
            };
            Some(t(fun, src))
        };
        if kids(stmts)
            .filter(|n| {
                reserved(*n).is_some_and(|s| {
                    matches!(
                        s,
                        "Name" | "Function" | "AsyncFunction" | "Property" | "Constants"
                    )
                })
            })
            .count()
            != regs
                .iter()
                .filter(|r| {
                    matches!(
                        r.kind,
                        "Name" | "Function" | "AsyncFunction" | "Property" | "Constants"
                    )
                })
                .count()
        {
            continue;
        }
        if fragment {
            let ns = regs.iter().filter(|r| r.kind == "Name").collect::<Vec<_>>();
            let qualifier = match ns.as_slice() {
                [] => cname,
                [r] if !r.has_body => r.name.as_str(),
                _ => continue,
            };
            for r in &regs {
                if matches!(r.kind, "Function" | "AsyncFunction" | "Property")
                    && r.has_body
                    && regs.iter().filter(|q| q.name == r.name).count() == 1
                {
                    let kind = if r.kind == "Property" {
                        "property"
                    } else {
                        "method"
                    };
                    u.specs.push(syntax_node(
                        g,
                        kind,
                        &r.name,
                        r.l,
                        r.c,
                        &format!("{qualifier}.{}", r.name),
                        "expo-declaration-syntax",
                    ));
                }
            }
            continue;
        }
        let mut names = regs.iter().filter(|r| r.kind == "Name" && !r.has_body);
        let Some(name) = names.next() else { continue };
        if names.next().is_some() {
            continue;
        }
        // Unknown/dynamic Name or duplicate late binding makes module identity ambiguous.
        if kids(stmts)
            .filter(|n| {
                n.kind() == "call_expression"
                    && kids(*n)
                        .next()
                        .is_some_and(|p| p.kind() == "simple_identifier" && t(p, src) == "Name")
            })
            .count()
            != 1
        {
            continue;
        }
        if !syntax_only {
            u.owners
                .insert((Family::Expo, name.name.clone(), platform, owner.id.clone()));
        }
        for r in regs
            .iter()
            .filter(|r| matches!(r.kind, "Function" | "AsyncFunction") && r.has_body)
        {
            if regs
                .iter()
                .filter(|other| other.name == r.name && other.kind != "Name")
                .count()
                != 1
            {
                continue;
            }
            if syntax_only {
                if r.kind == "AsyncFunction" && r.has_type_arguments {
                    u.sites.push(sites::Site::new(
                        g,
                        owner,
                        Family::Expo,
                        &r.name,
                        (r.l, r.c),
                        "AsyncFunction",
                    ));
                }
                continue;
            }
            let mut row = published_node(
                g,
                &r.name,
                r.l,
                r.c,
                &format!("{}.{}", name.name, r.name),
                PublishedMobile::ExpoModule,
            );
            row.metadata["declaration"] = r.kind.into();
            u.defs.push(Def {
                owner: owner.id.clone(),
                module: name.name.clone(),
                method: r.name.clone(),
                family: Family::Expo,
                platform,
                row,
                existing: false,
            });
        }
    }
}
