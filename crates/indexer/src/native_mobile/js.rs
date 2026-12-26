use super::*;
pub(super) fn origin(m: &Module, q: &str, lib: &str, symbol: &str) -> bool {
    m.binding(q, true)
        .is_some_and(|b| b.module == lib && b.name == symbol)
}
fn one_arg<'s>(call: Node, src: &'s str) -> Option<String> {
    let mut a = kids(f(call, "arguments")?);
    let x = a.next()?;
    a.next().is_none().then(|| string(x, src))?
}
pub(super) fn pair<'a, 's>(m: Node<'a>, src: &'s str) -> Option<(Node<'a>, &'s str)> {
    if m.kind() != "member_expression" {
        return None;
    }
    let p = f(m, "property")?;
    (p.kind() == "property_identifier").then_some((f(m, "object")?, t(p, src)))
}
fn owner(n: Node, src: &str, g: &GraphFile) -> Option<String> {
    let mut at = n.parent();
    while let Some(p) = at {
        if matches!(
            p.kind(),
            "function_declaration" | "arrow_function" | "function_expression" | "method_definition"
        ) {
            let name = f(p, "name").or_else(|| {
                let d = p.parent()?;
                (d.kind() == "variable_declarator" && f(d, "value") == Some(p))
                    .then(|| f(d, "name"))?
            })?;
            let a = p.start_position().row as u32 + 1;
            let b = p.end_position().row as u32 + 1;
            let mut rows = g.nodes.iter().filter(|v| {
                matches!(v.kind.as_str(), "function" | "method" | "component")
                    && v.name == t(name, src)
                    && v.start_line == a
                    && v.end_line == b
            });
            let one = rows.next()?;
            return rows.next().is_none().then(|| one.id.clone());
        }
        at = p.parent()
    }
    None
}
fn block_veto(root: Node, src: &str) -> (BTreeMap<String, usize>, BTreeSet<String>) {
    let mut counts = BTreeMap::new();
    let mut writes = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(kids(n));
        let binding = match n.kind() {
            "variable_declarator"
            | "function_declaration"
            | "class_declaration"
            | "function_expression"
            | "class" => f(n, "name").into_iter().collect::<Vec<_>>(),
            "required_parameter" | "optional_parameter" => f(n, "pattern").into_iter().collect(),
            "formal_parameters" => kids(n)
                .filter(|v| !matches!(v.kind(), "required_parameter" | "optional_parameter"))
                .collect(),
            "arrow_function" | "catch_clause" => f(n, "parameter").into_iter().collect(),
            _ => vec![],
        };
        for b in binding {
            let mut items = vec![b];
            while let Some(v) = items.pop() {
                match v.kind() {
                    "identifier" | "shorthand_property_identifier_pattern" => {
                        *counts.entry(t(v, src).into()).or_default() += 1
                    }
                    "object_pattern" | "array_pattern" | "rest_pattern" => items.extend(kids(v)),
                    "pair_pattern" => items.extend(f(v, "value")),
                    "assignment_pattern" => items.extend(f(v, "left")),
                    _ => (),
                }
            }
        }
        if matches!(
            n.kind(),
            "assignment_expression"
                | "augmented_assignment_expression"
                | "update_expression"
                | "for_in_statement"
        ) {
            let mut lhs = f(n, "left")
                .or_else(|| f(n, "argument"))
                .into_iter()
                .collect::<Vec<_>>();
            while let Some(v) = lhs.pop() {
                match v.kind() {
                    "identifier" | "shorthand_property_identifier_pattern" => {
                        writes.insert(t(v, src).into());
                    }
                    "array_pattern"
                    | "object_pattern"
                    | "rest_pattern"
                    | "parenthesized_expression" => lhs.extend(kids(v)),
                    "pair_pattern" => lhs.extend(f(v, "value")),
                    "assignment_pattern" | "object_assignment_pattern" => lhs.extend(f(v, "left")),
                    "member_expression" | "subscript_expression" => lhs.extend(f(v, "object")),
                    _ => (),
                }
            }
        }
    }
    (counts, writes)
}
pub(super) fn scan(u: &mut Unit, g: &GraphFile, src: &str) {
    scan_inner(u, g, src, false)
}
pub(super) fn scan_inner(u: &mut Unit, g: &GraphFile, src: &str, fragment: bool) {
    if !["react-native", "expo-modules-core", "NativeComponent", "<"]
        .iter()
        .any(|x| src.contains(x))
    {
        return;
    }
    let Some(tree) = parse(&g.language, src).filter(|t| !t.root_node().has_error()) else {
        return;
    };
    let root = tree.root_node();
    let Some(m) = Module::parse(&g.language, src) else {
        return;
    };
    let (counts, writes) = block_veto(root, src);
    let unchanged = |name: &str, n: usize| {
        !writes.contains(name) && counts.get(name).copied().unwrap_or(0) == n
    };
    events::javascript::scan(u, g, src, root, &m, &unchanged);
    let mut bindings = BTreeMap::new();
    for top in kids(root) {
        let d = if top.kind() == "export_statement" {
            f(top, "declaration")
        } else {
            Some(top)
        };
        if let Some(decl) = d.filter(|n| {
            n.kind() == "lexical_declaration" && n.child(0).is_some_and(|c| c.kind() == "const")
        }) {
            for v in kids(decl).filter(|n| n.kind() == "variable_declarator") {
                let (Some(id), Some(value)) = (
                    f(v, "name").filter(|n| n.kind() == "identifier"),
                    f(v, "value"),
                ) else {
                    continue;
                };
                let name = t(id, src);
                if !unchanged(name, 1) {
                    continue;
                }
                let matched = if value.kind() == "call_expression" {
                    f(value, "function")
                        .filter(|p| {
                            p.kind() == "identifier"
                                && unchanged(t(*p, src), 0)
                                && origin(
                                    &m,
                                    t(*p, src),
                                    "expo-modules-core",
                                    "requireNativeModule",
                                )
                        })
                        .and_then(|_| one_arg(value, src))
                        .map(|k| (Family::Expo, k))
                } else {
                    pair(value, src)
                        .filter(|(o, _)| {
                            o.kind() == "identifier"
                                && unchanged(t(*o, src), 0)
                                && origin(&m, t(*o, src), "react-native", "NativeModules")
                        })
                        .map(|(_, m)| (Family::Legacy, m.into()))
                };
                if let Some(key) = matched {
                    bindings.insert(name, (key, v.end_byte()));
                }
            }
        }
        if top.kind() == "export_statement"
            && (0..top.child_count())
                .filter_map(|i| top.child(i))
                .any(|x| x.kind() == "default")
        {
            let Some(v) = f(top, "value").filter(|n| n.kind() == "call_expression") else {
                continue;
            };
            let Some(c) = f(v, "function").filter(|v| v.kind() == "identifier") else {
                continue;
            };
            let q = t(c, src);
            if !unchanged(q, 0) || !origin(&m, q, "react-native", "codegenNativeComponent") {
                continue;
            }
            if !fragment
                && !g
                    .path
                    .rsplit('.')
                    .nth(1)
                    .is_some_and(|n| n.ends_with("NativeComponent"))
            {
                continue;
            }
            let Some((literal, first)) = f(v, "arguments")
                .and_then(|a| kids(a).next())
                .and_then(|p| Some((p, string(p, src)?)))
            else {
                continue;
            };
            let (l, literal_col) = at(literal, src);
            let col = literal_col + 1;
            if fragment {
                standalone::props(u, g, src, root, v, &first);
                u.specs.push(syntax_node(
                    g, "component", &first, l, col, &first, "fabric-spec",
                ));
            } else {
                u.specs.push(published_node(
                    g, &first, l, col, &first, PublishedMobile::FabricComponent,
                ));
            }
        }
    }
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(kids(n));
        if matches!(n.kind(), "jsx_self_closing_element" | "jsx_opening_element") {
            let Some(tag) = f(n, "name").filter(|v| v.kind() == "identifier") else {
                continue;
            };
            let q = t(tag, src);
            if !unchanged(q, 0) || m.binding(q, true).is_none() {
                continue;
            }
            let Some(owner) = owner(n, src, g) else {
                continue;
            };
            let (line, column) = at(tag, src);
            u.renders.push(Render {
                owner: owner.clone(),
                reference: Reference {
                    from_node_id: owner,
                    reference_name: q.into(),
                    reference_kind: "references".into(),
                    line,
                    column,
                    ..Default::default()
                },
            });
            continue;
        }
        if n.kind() != "call_expression" {
            continue;
        }
        let Some((recv, method)) = f(n, "function").and_then(|v| pair(v, src)) else {
            continue;
        };
        let target = if recv.kind() == "identifier" {
            bindings
                .get(t(recv, src))
                .filter(|(_, end)| *end <= n.start_byte())
                .map(|(k, _)| k.clone())
        } else {
            pair(recv, src)
                .filter(|(n, _)| {
                    n.kind() == "identifier"
                        && unchanged(t(*n, src), 0)
                        && origin(&m, t(*n, src), "react-native", "NativeModules")
                })
                .map(|(_, k)| (Family::Legacy, k.into()))
        };
        let Some((family, module)) = target else {
            continue;
        };
        let Some(owner) = owner(n, src, g) else {
            continue;
        };
        let (line, col) = at(n, src);
        u.calls.push(Call {
            owner,
            module,
            family,
            method: method.into(),
            line,
            col,
        });
    }
}
