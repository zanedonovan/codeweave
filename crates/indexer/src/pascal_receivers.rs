//! Pascal calls are case-insensitive; a bare dot is only a call in statement
//! position. Resolve declared types in one lexical unit, not globally by suffix.
use crate::factory_sites::{children as kids, exact_one, text};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
use tree_sitter::{Node, Parser};
fn id(n: Node, s: &str) -> Option<String> {
    (n.kind() == "identifier" && n.utf8_text(s.as_bytes()).ok()?.is_ascii())
        .then(|| text(n, s).to_ascii_lowercase())
}
fn field(n: Node, k: &str, s: &str) -> Option<String> {
    id(n.child_by_field_name(k)?, s)
}
fn ty(mut n: Node, s: &str) -> Option<String> {
    if n.kind() == "type" {
        n = exact_one(kids(n))?;
    }
    if n.kind() != "typeref" {
        return None;
    }
    id(exact_one(kids(n))?, s)
}
fn has(n: Node, k: &str) -> bool {
    kids(n).any(|c| c.kind() == k)
}
#[derive(Clone)]
enum Role {
    Method,
    Factory(String),
    Constructor,
    Other,
}
struct Member<'g> {
    role: Role,
    target: Option<&'g str>,
}
#[derive(Default)]
struct Class<'g> {
    members: Map<String, Vec<Member<'g>>>,
}
type Classes<'g> = Map<String, Vec<Class<'g>>>;
fn unique<T>(xs: &[T]) -> Option<&T> {
    if let [v] = xs {
        Some(v)
    } else {
        None
    }
}
fn cls<'a, 'g>(classes: &'a Classes<'g>, k: &str) -> Option<&'a Class<'g>> {
    unique(classes.get(k)?)
}
fn member<'a, 'g>(classes: &'a Classes<'g>, c: &str, k: &str) -> Option<&'a Member<'g>> {
    unique(cls(classes, c)?.members.get(k)?)
}
fn declared_class<'g>(
    decl: Node,
    body: Node,
    s: &str,
    anchors: &Map<(usize, String), Vec<&'g cg_core::Node>>,
) -> Option<Class<'g>> {
    let class = field(decl, "name", s)?;
    if unique(anchors.get(&(decl.start_byte(), class.clone()))?)?.kind != "class" {
        return None;
    }
    let mut c = Class::default();
    let mut stack: Vec<_> = kids(body).map(|n| (n, false)).collect();
    while let Some((n, restricted)) = stack.pop() {
        if n.kind() == "declSection" {
            // Even an inaccessible overload or property vetoes same-name selection.
            stack.extend(kids(n).map(|c| (c, restricted || has(n, "kStrict"))));
            continue;
        }
        let Some(key) = field(n, "name", s) else {
            continue;
        };
        let role = if restricted
            || n.kind() != "declProc"
            || n.child_by_field_name("args")
                .is_some_and(|x| kids(x).any(|v| v.kind() == "declArg"))
        {
            Role::Other
        } else if has(n, "kConstructor") {
            Role::Constructor
        } else if has(n, "kClass") && has(n, "kFunction") {
            n.child_by_field_name("type")
                .and_then(|v| ty(v, s))
                .map_or(Role::Other, Role::Factory)
        } else if !has(n, "kClass") && (has(n, "kProcedure") || has(n, "kFunction")) {
            Role::Method
        } else {
            Role::Other
        };
        let target = anchors
            .get(&(n.start_byte(), format!("{class}::{key}")))
            .and_then(|v| unique(v))
            .filter(|n| n.kind == "method")
            .map(|n| n.id.as_str());
        c.members
            .entry(key)
            .or_default()
            .push(Member { role, target });
    }
    Some(c)
}
fn local_id<'a>(vars: &'a Map<String, Vec<Option<String>>>, k: &str) -> Option<&'a str> {
    unique(vars.get(k)?)?.as_deref()
}
fn recv(
    n: Node,
    s: &str,
    scope: &Scope,
    classes: &Classes,
    globals: &Set<String>,
) -> Option<String> {
    if n.kind() == "identifier" {
        let t = local_id(&scope.vars, &id(n, s)?)?;
        cls(classes, t)?;
        return Some(t.into());
    }
    let (entity, args) = if n.kind() == "exprCall" {
        (
            n.child_by_field_name("entity")?,
            n.child_by_field_name("args"),
        )
    } else {
        (n, None)
    };
    let head = if entity.kind() == "identifier" {
        id(entity, s)?
    } else if entity.kind() == "exprDot" {
        field(entity, "lhs", s)?
    } else {
        return None;
    };
    if scope.vars.contains_key(&head)
        || globals.contains(&head)
        || scope
            .owner_class
            .as_ref()
            .and_then(|c| cls(classes, c))
            .is_some_and(|c| c.members.contains_key(&head))
    {
        return None;
    }
    cls(classes, &head)?;
    if entity.kind() == "identifier" {
        let arg = id(exact_one(kids(args?))?, s)?;
        let t = local_id(&scope.vars, &arg)?;
        if t != "tobject" {
            cls(classes, t)?;
        }
        return Some(head);
    }
    if args.is_some_and(|a| kids(a).next().is_some()) {
        return None;
    }
    let m = member(classes, &head, &field(entity, "rhs", s)?)?;
    m.target?;
    match &m.role {
        Role::Constructor => Some(head),
        Role::Factory(t) => {
            cls(classes, t)?;
            Some(t.into())
        }
        _ => None,
    }
}
#[derive(Default)]
struct Scope {
    owner_class: Option<String>,
    vars: Map<String, Vec<Option<String>>>,
}
fn scope_of(d: Node, h: Node, s: &str) -> Option<Scope> {
    let mut out = Scope::default();
    let name = h.child_by_field_name("name")?;
    if name.kind() == "genericDot" {
        out.owner_class = field(name, "lhs", s);
    }
    let mut stack: Vec<_> = kids(d)
        .filter(|n| n.kind() == "declVars" || n.kind() == "declConsts" || n.kind() == "declTypes")
        .collect();
    stack.extend(h.child_by_field_name("args"));
    while let Some(n) = stack.pop() {
        match n.kind() {
            "declArgs" | "declVars" | "declConsts" | "declTypes" => stack.extend(kids(n)),
            "declArg" | "declVar" | "declType" | "declConst" => {
                let t = if matches!(n.kind(), "declArg" | "declVar") {
                    n.child_by_field_name("type").and_then(|v| ty(v, s))
                } else {
                    None
                };
                for i in 0..n.child_count() {
                    if n.field_name_for_child(i as u32) == Some("name") {
                        let k = id(n.child(i)?, s)?;
                        out.vars.entry(k).or_default().push(t.clone());
                    }
                }
            }
            _ => {}
        }
    }
    if kids(d).any(|n| n.kind() == "defProc") {
        return None;
    }
    Some(out)
}
pub(super) fn edges(f: &GraphFile, s: &str) -> Vec<Edge> {
    if f.language != "pascal"
        || !f.references.iter().any(|r| r.reference_kind == "calls")
        || s.contains("{$")
        || s.contains("(*$")
    {
        return vec![];
    }
    let mut parser = Parser::new();
    let Some(mut tree) = cg_kernel::grammar_for("pascal")
        .and_then(|g| parser.set_language(&g).ok())
        .and_then(|_| parser.parse(s, None))
    else {
        return vec![];
    };
    // Some indexable edit buffers contain complete declarations/bodies but omit only the
    // final unit terminator. Accept exclusively when adding that suffix yields a clean
    // unit; never derive a source declaration or call from the appended text.
    if tree.root_node().has_error() {
        if !s.trim_end().ends_with(';') {
            return vec![];
        }
        let Some(complete) = parser
            .parse(format!("{s}\nend.\n"), None)
            .filter(|t| !t.root_node().has_error())
        else {
            return vec![];
        };
        tree = complete;
    }
    let root = tree.root_node();
    let Some(unit) = exact_one(kids(root).filter(|n| n.kind() == "unit")) else {
        return vec![];
    };
    let mut anchors = Map::new();
    for (i, b) in crate::lexical::positioned_offsets(
        s,
        f.nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &f.nodes[i];
        anchors
            .entry((b, n.qualified_name.to_ascii_lowercase()))
            .or_insert_with(Vec::new)
            .push(n);
    }
    let mut classes = Classes::new();
    let mut globals = Set::new();
    let mut defs = vec![];
    let mut todo: Vec<_> = kids(unit)
        .filter(|n| matches!(n.kind(), "interface" | "implementation"))
        .collect();
    while let Some(n) = todo.pop() {
        match n.kind() {
            "interface" | "implementation" | "declTypes" | "declVars" | "declConsts" => {
                todo.extend(kids(n))
            }
            "declType" => {
                if let Some(k) = field(n, "name", s) {
                    if let Some(body) = n
                        .child_by_field_name("type")
                        .filter(|d| d.kind() == "declClass")
                    {
                        classes
                            .entry(k)
                            .or_default()
                            .push(declared_class(n, body, s, &anchors).unwrap_or_default());
                    } else {
                        globals.insert(k);
                    }
                }
            }
            "declVar" | "declConst" | "declProc" => {
                if let Some(k) = field(n, "name", s) {
                    globals.insert(k);
                }
            }
            "defProc" => {
                if n.end_byte() <= s.len() {
                    if let Some(h) = n.child_by_field_name("header") {
                        if let Some(k) = field(h, "name", s) {
                            globals.insert(k);
                        }
                        defs.push((n, h));
                    }
                }
            }
            _ => {}
        }
    }
    let mut sites = Map::new();
    for (d, h) in defs {
        let Some(sc) = scope_of(d, h, s) else {
            continue;
        };
        let Some(full) = h.child_by_field_name("name") else {
            continue;
        };
        let q = if full.kind() == "genericDot" {
            let (Some(a), Some(b)) = (field(full, "lhs", s), field(full, "rhs", s)) else {
                continue;
            };
            format!("{a}::{b}")
        } else {
            let Some(k) = id(full, s) else { continue };
            k
        };
        let Some(body) = d.child_by_field_name("body") else {
            continue;
        };
        let mut todo = vec![body];
        while let Some(n) = todo.pop() {
            if n.kind() == "statement" {
                let Some(entity) = exact_one(kids(n)) else {
                    continue;
                };
                let dot = if entity.kind() == "exprCall" {
                    if entity
                        .child_by_field_name("args")
                        .is_some_and(|a| kids(a).next().is_some())
                    {
                        continue;
                    }
                    let Some(dot) = entity.child_by_field_name("entity") else {
                        continue;
                    };
                    dot
                } else {
                    entity
                };
                if dot.kind() != "exprDot" {
                    continue;
                }
                let Some(c) = dot
                    .child_by_field_name("lhs")
                    .and_then(|v| recv(v, s, &sc, &classes, &globals))
                else {
                    continue;
                };
                let Some(k) = field(dot, "rhs", s) else {
                    continue;
                };
                let Some(m) = member(&classes, &c, &k) else {
                    continue;
                };
                let Some(target) = m.target.filter(|_| matches!(m.role, Role::Method)) else {
                    continue;
                };
                sites.insert(entity.start_byte(), (q.clone(), target));
            } else if matches!(n.kind(), "block" | "statements") {
                todo.extend(kids(n));
            }
        }
    }
    let indexed: Map<_, _> = f.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut out = vec![];
    for (i, b) in crate::lexical::reference_positions(
        s,
        f.references
            .iter()
            .enumerate()
            .filter(|(_, r)| r.reference_kind == "calls"),
    ) {
        let r = &f.references[i];
        if let Some((q, to)) = sites.get(&b) {
            if indexed.get(r.from_node_id.as_str()).is_some_and(|n| {
                matches!(n.kind.as_str(), "function" | "method")
                    && n.qualified_name.eq_ignore_ascii_case(q)
            }) {
                out.push(crate::factory_sites::edge(
                    r,
                    to,
                    "pascal-local-declared-receiver",
                ));
            }
        }
    }
    out
}
