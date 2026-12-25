//! Direct ArkUI state-write navigation to a declared build boundary.
//! This is not a call, scheduler observation, or SDK runtime certificate.
use super::{arity, at, children, contains, field, one, ordinary_method, text, tok, Facts};
use cg_core::{Edge, GraphFile, Node as Symbol};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const MAX_BYTES: usize = 128 * 1024;
const MAX_MEMBERS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Number,
    Boolean,
    String,
    StringArray,
}
struct Write<'s> {
    state: &'s str,
    member: usize,
    kind: &'static str,
    source: String,
    site: (u32, u32),
}

fn identifier(name: &str) -> bool {
    crate::resolution::ident(name)
        && !matches!(
            name,
            "Entry" | "Component" | "State" | "build" | "constructor"
        )
}
pub(super) fn decorators<'s>(n: Node<'_>, s: &'s str) -> Option<Vec<&'s str>> {
    let literal = |d| {
        let id = one(children(d))?;
        (id.kind() == "identifier").then(|| text(id, s))
    };
    let mut names = Vec::new();
    let mut previous = n.prev_named_sibling();
    while let Some(d) = previous.filter(|d| d.kind() == "decorator") {
        names.push(literal(d)?);
        if names.len() > 2 {
            return None;
        }
        previous = d.prev_named_sibling();
    }
    names.reverse();
    for d in children(n).filter(|c| c.kind() == "decorator") {
        names.push(literal(d)?);
        if names.len() > 2 {
            return None;
        }
    }
    Some(names)
}
pub(super) fn anchored<'a>(
    graph: &GraphFile,
    facts: &Facts<'a>,
    n: Node<'_>,
    s: &str,
    kind: &str,
    name: &str,
    parent: &str,
    qualified: &str,
) -> Option<&'a Symbol> {
    let got = facts.node(kind, n, s, name)?;
    (got.language == "arkts"
        && got.file_path == graph.path
        && got.qualified_name == qualified
        && graph
            .edges
            .iter()
            .filter(|e| e.kind == "contains" && e.target == got.id)
            .count()
            == 1
        && graph
            .edges
            .iter()
            .any(|e| e.kind == "contains" && e.target == got.id && e.source == parent))
    .then_some(got)
}
fn state_type(n: Node<'_>, source: &str) -> Option<State> {
    let t = one(children(n.child_by_field_name("type")?))?;
    match (t.kind(), text(t, source)) {
        ("predefined_type", "number") => Some(State::Number),
        ("predefined_type", "boolean") => Some(State::Boolean),
        ("predefined_type", "string") => Some(State::String),
        ("array_type", "string[]") => Some(State::StringArray),
        _ => None,
    }
}
fn literal(n: Node<'_>, s: &str, ty: State) -> bool {
    let value = text(n, s);
    match ty {
        State::Number => {
            n.kind() == "number"
                && value.bytes().all(|c| c.is_ascii_digit())
                && (value == "0" || !value.starts_with('0'))
                && value.parse::<i32>().is_ok()
        }
        State::Boolean => matches!((n.kind(), value), ("true", "true") | ("false", "false")),
        State::String => {
            n.kind() == "string"
                && ['\'', '"'].iter().any(|q| {
                    value
                        .strip_prefix(*q)
                        .and_then(|v| v.strip_suffix(*q))
                        .is_some_and(|body| {
                            body.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
                                && !body.contains(['\\', '\'', '"'])
                        })
                })
        }
        State::StringArray => {
            n.kind() == "array"
                && children(n).next().is_none()
                && value
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .is_some_and(|v| v.trim().is_empty())
        }
    }
}
fn direct_member<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    if n.kind() != "member_expression"
        || tok(n, "?.")
        || n.child_by_field_name("optional_chain").is_some()
        || n.child_by_field_name("object")?.kind() != "this"
        || n.child_by_field_name("property")?.kind() != "property_identifier"
    {
        return None;
    }
    field(n, "property", s)
}
pub(super) fn ordinary_field(n: Node<'_>, s: &str) -> bool {
    n.kind() == "public_field_definition"
        && n.child_by_field_name("name")
            .is_some_and(|k| k.kind() == "property_identifier" && identifier(text(k, s)))
        && !["static", "readonly", "abstract", "declare", "!", "?"]
            .iter()
            .any(|k| tok(n, k))
}
fn string_param<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    let p = one(children(n.child_by_field_name("parameters")?))?;
    if p.kind() != "required_parameter"
        || p.child_by_field_name("value").is_some()
        || state_type(p, s) != Some(State::String)
        || children(p).any(|x| matches!(x.kind(), "decorator" | "accessibility_modifier"))
    {
        return None;
    }
    let id = p.child_by_field_name("pattern")?;
    (id.kind() == "identifier" && identifier(text(id, s))).then(|| text(id, s))
}
pub(super) fn void_or_inferred(n: Node<'_>, s: &str) -> bool {
    n.child_by_field_name("return_type").is_none_or(|t| {
        one(children(t)).is_some_and(|v| v.kind() == "predefined_type" && text(v, s) == "void")
    })
}
fn write<'s>(
    method: Node<'_>,
    s: &'s str,
    states: &BTreeMap<&str, State>,
    owner: &Symbol,
) -> Option<Write<'s>> {
    if !void_or_inferred(method, s) {
        return None;
    }
    let stmt = one(children(method.child_by_field_name("body")?))?;
    if stmt.kind() != "expression_statement" {
        return None;
    }
    let expr = one(children(stmt))?;
    let (member, name, kind) = match expr.kind() {
        "assignment_expression" if tok(expr, "=") && arity(method, s) == Some(0) => {
            let lhs = expr.child_by_field_name("left")?;
            let name = direct_member(lhs, s)?;
            let ty = *states.get(name)?;
            if ty == State::StringArray || !literal(expr.child_by_field_name("right")?, s, ty) {
                return None;
            }
            (lhs, name, "assignment")
        }
        "call_expression"
            if !tok(expr, "?.") && expr.child_by_field_name("type_arguments").is_none() =>
        {
            let outer = expr.child_by_field_name("function")?;
            if outer.kind() != "member_expression"
                || tok(outer, "?.")
                || outer.child_by_field_name("optional_chain").is_some()
                || outer.child_by_field_name("property")?.kind() != "property_identifier"
                || field(outer, "property", s) != Some("push")
            {
                return None;
            }
            let inner = outer.child_by_field_name("object")?;
            let name = direct_member(inner, s)?;
            let param = string_param(method, s)?;
            let arg = one(children(expr.child_by_field_name("arguments")?))?;
            if states.get(name) != Some(&State::StringArray)
                || arg.kind() != "identifier"
                || text(arg, s) != param
            {
                return None;
            }
            (inner, name, "array-push")
        }
        _ => return None,
    };
    Some(Write {
        state: name,
        member: member.id(),
        kind,
        source: owner.id.clone(),
        site: at(expr, s),
    })
}
fn unproved_writes<'s>(
    root: Node<'_>,
    s: &'s str,
    states: &BTreeMap<&str, State>,
    proved: &BTreeSet<usize>,
) -> Option<BTreeSet<&'s str>> {
    let mut blocked = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n.kind() == "this" {
            let p = n.parent()?;
            let name = direct_member(p, s)?;
            if let Some(ty) = states.get(name) {
                if !proved.contains(&p.id()) {
                    // A stored or passed array aliases its mutable object.
                    if *ty == State::StringArray {
                        blocked.insert(name);
                    } else {
                        let mut parent = p.parent();
                        while let Some(a) = parent {
                            if matches!(a.kind(), "statement_block" | "method_definition") {
                                break;
                            }
                            let lhs = a
                                .child_by_field_name("left")
                                .or_else(|| a.child_by_field_name("argument"));
                            if (matches!(
                                a.kind(),
                                "assignment_expression"
                                    | "augmented_assignment_expression"
                                    | "update_expression"
                            ) && lhs.is_some_and(|l| contains(l, p)))
                                || a.kind() == "unary_expression" && tok(a, "delete")
                            {
                                blocked.insert(name);
                            }
                            parent = a.parent();
                        }
                    }
                }
            }
        }
        stack.extend(children(n));
    }
    Some(blocked)
}

fn qualified(graph: &GraphFile, s: &str, root: Node<'_>, facts: &Facts<'_>) -> Option<Vec<Edge>> {
    // No ambient imports, competing same-file declarations or annotation
    // bindings are inferred. One ordinary directly declared ArkUI component.
    let component = one(children(root).filter(|n| n.kind() != "decorator"))?;
    if component.kind() != "struct_declaration"
        || tok(component, "class_heritage")
        || component.child_by_field_name("type_parameters").is_some()
        || decorators(component, s)? != ["Entry", "Component"]
        || children(root)
            .any(|n| n.kind() == "decorator" && n.start_byte() > component.start_byte())
    {
        return None;
    }
    let name = field(component, "name", s)?;
    if !identifier(name) {
        return None;
    }
    let file = one(graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == graph.path && n.language == "arkts"))?;
    let owner = anchored(graph, facts, component, s, "struct", name, &file.id, name)?;
    if owner.metadata["decorators"] != json!(["Entry", "Component"]) {
        return None;
    }
    let body = component.child_by_field_name("body")?;
    // Annotation spellings are reserved for the exact literal decorator leaves.
    // Other same-file identifier uses cannot qualify their binding authority.
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "identifier" | "property_identifier" | "type_identifier"
        ) && matches!(text(n, s), "Entry" | "Component" | "State")
            && !n.parent().is_some_and(|p| p.kind() == "decorator")
        {
            return None;
        }
        stack.extend(children(n));
    }
    if children(body)
        .last()
        .is_some_and(|n| n.kind() == "decorator")
    {
        return None;
    }
    let members = children(body)
        .filter(|m| m.kind() != "decorator")
        .collect::<Vec<_>>();
    if members.len() > MAX_MEMBERS {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut states = BTreeMap::new();
    let mut methods = Vec::new();
    let mut build = None;
    for m in members {
        let member = field(m, "name", s)?;
        if !names.insert(member) {
            return None;
        }
        let annotations = decorators(m, s)?;
        if ordinary_field(m, s) {
            if annotations.is_empty() {
                if !literal(m.child_by_field_name("value")?, s, state_type(m, s)?) {
                    return None;
                }
                continue;
            }
            if annotations != ["State"] {
                return None;
            }
            let ty = state_type(m, s)?;
            if !literal(m.child_by_field_name("value")?, s, ty) {
                return None;
            }
            let p = anchored(
                graph,
                facts,
                m,
                s,
                "property",
                member,
                &owner.id,
                &format!("{name}::{member}"),
            )?;
            if p.metadata["decorators"] != json!(["State"]) {
                return None;
            }
            states.insert(member, ty);
        } else if ordinary_method(m) && annotations.is_empty() && arity(m, s).is_some() {
            if member != "build" && !identifier(member) {
                return None;
            }
            let method = anchored(
                graph,
                facts,
                m,
                s,
                "method",
                member,
                &owner.id,
                &format!("{name}::{member}"),
            )?;
            if member == "build" {
                if arity(m, s) != Some(0) || !void_or_inferred(m, s) {
                    return None;
                }
                build = Some(method);
            } else {
                methods.push((m, method));
            }
        } else {
            return None;
        }
    }
    let build = build?;
    let writes: Vec<_> = methods
        .into_iter()
        .filter_map(|(m, owner)| write(m, s, &states, owner))
        .collect();
    let proved = writes.iter().map(|w| w.member).collect();
    let blocked = unproved_writes(body, s, &states, &proved)?;
    Some(
        writes
            .into_iter()
            .filter(|w| !blocked.contains(w.state))
            .map(|w| Edge {
                source: w.source,
                target: build.id.clone(),
                kind: "possible_render_impact".into(),
                line: Some(w.site.0),
                column: Some(w.site.1),
                provenance: "heuristic".into(),
                metadata: json!({"synthesizedBy":"arkui-state","runtimeVerified":false,"stateName":w.state,"writeKind":w.kind}),
            })
            .collect(),
    )
}
pub(super) fn scan(graph: &GraphFile, s: &str, root: Node<'_>, facts: &Facts<'_>) -> Vec<Edge> {
    if graph.language != "arkts" || s.len() > MAX_BYTES || !graph.path.ends_with(".ets") {
        return Vec::new();
    }
    qualified(graph, s, root, facts).unwrap_or_default()
}
