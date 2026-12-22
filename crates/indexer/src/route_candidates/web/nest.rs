//! The pinned grammar attaches method decorators to the class body as preceding
//! siblings, but class decorators may be attached to its export statement.
use super::*;
use crate::es_modules::Module;
use cg_core::Edge;
use std::collections::{BTreeMap, BTreeSet};

struct Decor<'t> {
    mark: Ast<'t>,
    arguments: Ast<'t>,
    name: String,
}
fn decorator<'t>(n: Ast<'t>, src: &str, module: Option<&Module>) -> Option<Decor<'t>> {
    if n.kind() != "decorator" {
        return None;
    }
    let call = kids(n).next()?;
    let f = call.child_by_field_name("function")?;
    let raw = text(f, src);
    let name = if let Some(m) = module {
        let b = m.binding(raw, true)?;
        if b.module != "@nestjs/common" {
            return None;
        }
        b.name
    } else {
        if f.kind() != "identifier" {
            return None;
        }
        raw.into()
    };
    Some(Decor {
        mark: n,
        name,
        arguments: call.child_by_field_name("arguments")?,
    })
}
fn arg<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    let mut args = kids(n);
    match args.next() {
        None => Some(""),
        Some(a) => string(a, src).filter(|_| args.next().is_none()),
    }
}
fn prop<'s>(n: Ast<'_>, name: &str, src: &'s str) -> Option<&'s str> {
    if n.kind() != "object" {
        return None;
    }
    let mut field = None;
    for p in kids(n) {
        if p.kind() != "pair" {
            return None;
        }
        let k = p.child_by_field_name("key")?;
        if k.kind() != "property_identifier" {
            return None;
        }
        if text(k, src) == name {
            if field.is_some() {
                return None;
            }
            field = Some(string(p.child_by_field_name("value")?, src)?)
        }
    }
    field
}
fn label(c: &Decor<'_>, d: &Decor<'_>, method: &str, src: &str, bound: bool) -> Option<String> {
    match (c.name.as_str(), d.name.as_str()) {
        (
            "Controller",
            "Get" | "Post" | "Put" | "Patch" | "Delete" | "Options" | "Head" | "All",
        ) => {
            let p = arg(c.arguments, src)?.trim_matches('/');
            let q = arg(d.arguments, src)?.trim_matches('/');
            Some(format!(
                "{} /{}",
                d.name.to_ascii_uppercase(),
                [p, q]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("/")
            ))
        }
        _ if bound => None,
        ("Resolver", "Query" | "Mutation" | "Subscription") => {
            let mut a = kids(d.arguments);
            let mut name = method;
            if let Some(first) = a.next() {
                if let Some(s) = string(first, src) {
                    name = s
                }
                if let Some(p) = a.next() {
                    name = prop(p, "name", src)?
                }
            }
            Some(format!("{} {name}", d.name.to_ascii_uppercase()))
        }
        ("Controller", "MessagePattern" | "EventPattern") => {
            let target = kids(d.arguments).next()?;
            let key = string(target, src).or_else(|| prop(target, "cmd", src))?;
            Some(format!(
                "{} {key}",
                if d.name == "MessagePattern" {
                    "MESSAGE"
                } else {
                    "EVENT"
                }
            ))
        }
        ("WebSocketGateway", "SubscribeMessage") => {
            let sub = arg(d.arguments, src)?;
            let ns = match kids(c.arguments).next() {
                None => "",
                Some(a) => prop(a, "namespace", src)?,
            };
            Some(format!(
                "WS {}{sub}",
                if ns.is_empty() {
                    String::new()
                } else {
                    format!("{ns}:")
                }
            ))
        }
        _ => None,
    }
}
pub(super) struct Reg<'t> {
    pub mark: Ast<'t>,
    pub member: Ast<'t>,
    pub label: String,
    class_name: Ast<'t>,
    class_deco: Ast<'t>,
}
pub(super) fn sites<'t>(root: Ast<'t>, src: &str, module: Option<&Module>) -> Vec<Reg<'t>> {
    let mut sites = Vec::new();
    for top in kids(root) {
        let exported = top.kind() == "export_statement";
        let Some(class) = (if exported {
            top.child_by_field_name("declaration")
        } else {
            Some(top)
        })
        .filter(|n| n.kind() == "class_declaration") else {
            continue;
        };
        let (Some(class_name), Some(body)) = (
            class.child_by_field_name("name"),
            class.child_by_field_name("body"),
        ) else {
            continue;
        };
        let class_decorators = kids(class)
            .chain(kids(top).filter(|_| exported))
            .filter(|n| n.kind() == "decorator")
            .collect::<Vec<_>>();
        // Extra decorators may replace a controller or overwrite metadata. A
        // fragment can still name candidates, but publishing a link requires
        // the *complete* decorator list to be a single evidenced decoration.
        if module.is_some() && class_decorators.len() != 1 {
            continue;
        }
        let cds = class_decorators
            .into_iter()
            .filter_map(|n| decorator(n, src, module))
            .filter(|c| {
                matches!(
                    c.name.as_str(),
                    "Controller" | "Resolver" | "WebSocketGateway"
                )
            })
            .collect::<Vec<_>>();
        let [container] = cds.as_slice() else {
            continue;
        };
        let mut seen = BTreeMap::new();
        for field in kids(body).filter_map(|n| n.child_by_field_name("name")) {
            *seen.entry(text(field, src)).or_insert(0) += 1;
        }
        let mut attrs = Vec::new();
        for n in kids(body) {
            if n.kind() == "decorator" {
                attrs.push(n);
                continue;
            }
            let attached = std::mem::take(&mut attrs);
            if module.is_some() && attached.len() != 1 {
                continue;
            }
            let Some(name) = n.child_by_field_name("name").filter(|v| {
                v.kind() == "property_identifier"
                    && n.kind() == "method_definition"
                    && n.child_by_field_name("body").is_some()
            }) else {
                continue;
            };
            if seen.get(text(name, src)) != Some(&1)
                || (0..n.child_count()).filter_map(|i| n.child(i)).any(|t| {
                    matches!(
                        t.kind(),
                        "static" | "get" | "set" | "*" | "accessibility_modifier"
                    )
                })
            {
                continue;
            }
            let mut annotations = attached.into_iter().filter_map(|n| {
                let d = decorator(n, src, module)?;
                Some((
                    d.mark,
                    label(container, &d, text(name, src), src, module.is_some())?,
                ))
            });
            if let Some((mark, label)) = annotations.next() {
                if annotations.next().is_none() {
                    sites.push(Reg {
                        mark,
                        member: name,
                        label,
                        class_name,
                        class_deco: container.mark,
                    })
                }
            }
        }
    }
    sites
}
pub(in crate::route_candidates) fn bound(f: &mut GraphFile, src: &str) -> Vec<Edge> {
    let (Some(tree), Some(module)) = (parse(&f.language, src), Module::parse(&f.language, src))
    else {
        return vec![];
    };
    let root = tree.root_node();
    let ds = sites(root, src, Some(&module));
    if ds.is_empty() || ds.len() > MAX_SITES {
        return vec![];
    }
    let refs = ds
        .iter()
        .flat_map(|d| [d.class_deco, d.mark])
        .filter_map(|d| kids(d).next()?.child_by_field_name("function"))
        .map(|v| crate::react_routes::reference(v, src))
        .collect::<Vec<_>>();
    let blocked = crate::lexical::blocked(&f.language, src, &refs);
    let declarations: BTreeSet<_> = kids(root)
        .filter_map(|n| {
            if n.kind() == "export_statement" {
                n.child_by_field_name("declaration")
            } else {
                Some(n)
            }
        })
        .filter_map(|n| n.child_by_field_name("name"))
        .map(|n| text(n, src))
        .collect();
    let mut edges = Vec::new();
    for (i, d) in ds.into_iter().enumerate() {
        if [2 * i, 2 * i + 1].iter().any(|k| {
            blocked.contains(k)
                || refs.get(*k).is_none_or(|r| {
                    declarations.contains(r.reference_name.split('.').next().unwrap_or(""))
                })
        }) {
            continue;
        }
        let cl = text(d.class_name, src);
        let name = text(d.member, src);
        let line = d.member.start_position().row as u32 + 1;
        let mut concrete = f.nodes.iter().filter(|n| {
            n.kind == "method"
                && n.name == name
                && n.start_line <= line
                && n.end_line >= line
                && n.qualified_name == format!("{cl}::{name}")
        });
        let Some(target) = concrete.next().map(|n| n.id.clone()) else {
            continue;
        };
        if concrete.next().is_some() {
            continue;
        }
        let mut route = site("nestjs", &f.path, &f.language, src, d.mark, d.label);
        route.metadata = serde_json::json!({"framework":"nestjs","scope":"method-decoration","registrationVerified":false});
        let mut edge = crate::web_routes::direct(&route, &target);
        edge.metadata = serde_json::json!({"framework":"nestjs","basis":"imported-http-method-decorator","role":"decorates-declared-handler"});
        edges.push(edge);
        f.nodes.push(route);
    }
    edges
}
