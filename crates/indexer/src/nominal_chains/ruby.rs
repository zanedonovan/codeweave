//! Closed, same-unit Ruby construction/member evidence. The graph exposes a
//! possible source member, not the result of executing Ruby's dynamic lookup.
use super::{deep, f, kids, single, token, txt, Anchors};
use cg_core::{Edge, GraphFile, Reference};
use std::collections::BTreeMap;
use tree_sitter::Node;

type Need = Vec<(String, String)>;
#[derive(Default)]
pub(super) struct Proof {
    pub counts: BTreeMap<String, u32>,
    pub opaque: bool,
    pub edges: Vec<(Edge, Need)>,
}
fn identifier<'s>(n: Node, s: &'s str, kind: &str) -> Option<&'s str> {
    (n.kind() == kind && crate::resolution::ident(txt(n, s))).then(|| txt(n, s))
}
fn constant<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    identifier(n, s, "constant").filter(|x| x.as_bytes()[0].is_ascii_uppercase())
}
fn niladic(n: Node, key: &str) -> bool {
    f(n, key).is_none_or(|a| kids(a).next().is_none())
}
fn call<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(Node<'a>, &'s str)> {
    if n.kind() != "call"
        || !token(n, ".")
        || token(n, "&.")
        || token(n, "::")
        || f(n, "block").is_some()
        || !niladic(n, "arguments")
        || kids(n).count() != 2 + usize::from(f(n, "arguments").is_some())
    {
        return None;
    }
    Some((
        f(n, "receiver")?,
        identifier(f(n, "method")?, s, "identifier")?,
    ))
}
fn owner<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let n = f(n, "name")?;
    if let Some(name) = constant(n, s) {
        return Some(name);
    }
    // A qualified declaration elsewhere is still a competing short spelling
    // for this intentionally conservative module-local census.
    (n.kind() == "scope_resolution")
        .then(|| txt(n, s).rsplit("::").next())
        .flatten()
        .filter(|t| crate::resolution::ident(t))
}
fn literal_body(n: Node) -> bool {
    f(n, "body").is_none_or(|body| {
        let v: Vec<_> = kids(body).collect();
        v.is_empty()
            || matches!(v.as_slice(), [value] if matches!(value.kind(), "integer" | "float" | "true" | "false" | "nil"))
    })
}
fn class<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(&'s str, BTreeMap<&'s str, Node<'a>>)> {
    let k = constant(f(n, "name")?, s)?;
    if matches!(k, "Object" | "BasicObject" | "Class" | "Module" | "Kernel")
        || n.kind() != "class"
        || f(n, "superclass").is_some()
        || kids(n).count() != 2
    {
        return None;
    }
    let mut methods = BTreeMap::new();
    for m in kids(f(n, "body")?) {
        let name = identifier(f(m, "name")?, s, "identifier")?;
        if m.kind() != "method"
            || matches!(
                name,
                "initialize" | "new" | "method_missing" | "respond_to_missing"
            )
            || !niladic(m, "parameters")
            || !literal_body(m)
            || methods.insert(name, m).is_some()
        {
            return None;
        }
    }
    Some((k, methods))
}
fn is_mutator(n: Node, s: &str) -> bool {
    matches!(
        n.kind(),
        "singleton_class" | "singleton_method" | "alias" | "undef"
    ) || (n.kind() == "call"
        && f(n, "method").is_some_and(|id| {
            matches!(
                txt(id, s),
                "eval"
                    | "class_eval"
                    | "module_eval"
                    | "instance_eval"
                    | "define_method"
                    | "define_singleton_method"
                    | "alias_method"
                    | "remove_method"
                    | "undef_method"
                    | "const_set"
                    | "remove_const"
                    | "autoload"
                    | "prepend"
                    | "include"
                    | "extend"
                    | "send"
                    | "public_send"
                    | "require"
                    | "require_relative"
                    | "load"
            )
        }))
}
pub(super) fn scan(g: &GraphFile, root: Node, s: &str) -> Proof {
    let mut proof = Proof::default();
    for n in deep(root) {
        if matches!(n.kind(), "class" | "module") {
            if let Some(k) = owner(n, s) {
                *proof.counts.entry(k.into()).or_default() += 1;
                if matches!(k, "Object" | "BasicObject" | "Class" | "Module" | "Kernel") {
                    proof.opaque = true;
                }
            } else {
                proof.opaque = true;
            }
        }
        // Constant writes in any indexed unit are competing source facts,
        // including destructuring, compound assignments and for bindings.
        let written = match n.kind() {
            "assignment" | "operator_assignment" => f(n, "left"),
            "for" => f(n, "pattern"),
            _ => None,
        };
        if let Some(lhs) = written {
            for part in deep(lhs) {
                if let Some(k) = constant(part, s) {
                    *proof.counts.entry(k.into()).or_default() += 1;
                } else if part.kind() == "scope_resolution" {
                    proof.opaque = true;
                }
            }
        }
        if is_mutator(n, s) {
            proof.opaque = true;
        }
    }
    if proof.opaque || kids(root).any(|n| !matches!(n.kind(), "class" | "method")) {
        return proof;
    }
    let mut types = BTreeMap::new();
    for n in kids(root).filter(|n| n.kind() == "class") {
        if let Some((name, methods)) = class(n, s) {
            types.insert(name, (n, methods));
        }
    }
    let mut anchors = Anchors::new();
    let mut unique = BTreeMap::<&str, usize>::new();
    for n in &g.nodes {
        *unique.entry(&n.id).or_default() += 1;
    }
    for (i, off) in crate::lexical::positioned_offsets(
        s,
        g.nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &g.nodes[i];
        if unique.get(n.id.as_str()) == Some(&1) {
            anchors.entry((off, &n.name)).or_default().push(n);
        }
    }
    let mut refs = BTreeMap::<(usize, &str, &str), Vec<&Reference>>::new();
    for (i, off) in crate::lexical::reference_positions(s, g.references.iter().enumerate()) {
        let r = &g.references[i];
        refs.entry((off, &r.reference_name, &r.reference_kind))
            .or_default()
            .push(r);
    }
    for n in kids(root).filter(|n| n.kind() == "method") {
        let found = (|| {
            let name = identifier(f(n, "name")?, s, "identifier")?;
            if !niladic(n, "parameters") {
                return None;
            }
            let statements = kids(f(n, "body")?).collect::<Vec<_>>();
            let [assign, invocation] = statements.as_slice() else {
                return None;
            };
            if assign.kind() != "assignment" {
                return None;
            }
            let local = identifier(f(*assign, "left")?, s, "identifier")?;
            let construct = f(*assign, "right")?;
            let (ty, "new") = call(construct, s)? else {
                return None;
            };
            let ty = constant(ty, s)?;
            let (receiver, member) = call(*invocation, s)?;
            if identifier(receiver, s, "identifier")? != local || proof.counts.get(ty) != Some(&1) {
                return None;
            }
            let (class, methods) = types.get(ty)?;
            let method = methods.get(member)?;
            let caller = single(anchors.get(&(n.start_byte(), name))?)?;
            let target = single(anchors.get(&(method.start_byte(), member))?)?;
            let owner = single(anchors.get(&(class.start_byte(), ty))?)?;
            if caller.kind != "function"
                || caller.qualified_name != name
                || target.kind != "method"
                || target.qualified_name != format!("{ty}::{member}")
                || owner.kind != "class"
                || owner.qualified_name != ty
                || class.start_byte() >= n.start_byte()
            {
                return None;
            }
            let expected = format!("{local}.{member}");
            let r = single(refs.get(&(invocation.start_byte(), expected.as_str(), "calls"))?)?;
            let constructed = single(refs.get(&(construct.start_byte(), ty, "instantiates"))?)?;
            if r.from_node_id != caller.id || constructed.from_node_id != caller.id {
                return None;
            }
            Some((
                Edge {
                    source: caller.id.clone(),
                    target: target.id.clone(),
                    kind: "calls".into(),
                    line: Some(r.line),
                    column: Some(r.column),
                    provenance: "heuristic".into(),
                    metadata: serde_json::json!({"basis":"ruby-local-constructed-receiver","language":"ruby","receiverBinding":"implicit-local","dispatch":"possible-virtual","runtimeVerified":false}),
                },
                vec![("ruby".into(), ty.into())],
            ))
        })();
        if let Some(e) = found {
            proof.edges.push(e);
        }
    }
    proof
}
