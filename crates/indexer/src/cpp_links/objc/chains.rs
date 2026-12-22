//! Strictly static navigation for a written nested message. In particular a
//! visible factory returning nil is *not* evidence its result method executes.
use super::{
    field, kids, method, point, text, BTreeMap, BTreeSet, Edge, GraphFile, Node, Selector,
};
pub(super) struct Candidate {
    pub names: BTreeSet<String>,
    pub edge: Edge,
}
type Methods<'a> = BTreeMap<Selector, Vec<Node<'a>>>;
#[derive(Default)]
struct Class<'a> {
    interface: bool,
    implementation: bool,
    base: Option<String>,
    decl: Methods<'a>,
    body: Methods<'a>,
}
fn u<'a>(ns: Option<&Vec<Node<'a>>>) -> Option<Node<'a>> {
    let [n] = ns?.as_slice() else { return None };
    Some(*n)
}
fn child<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    kids(n).find(|c| c.kind() == k)
}
fn return_type(m: Node<'_>) -> Option<Node<'_>> {
    child(child(m, "method_type")?, "type_name")
}
fn result_class<'s>(ty: Node, owner: &'s str, s: &'s str) -> Option<&'s str> {
    let ts = kids(ty).collect::<Vec<_>>();
    match ts.as_slice() {
        [a] if a.kind() == "type_identifier" && text(*a, s) == "instancetype" => Some(owner),
        [a, b]
            if a.kind() == "type_identifier"
                && b.kind() == "type_identifier"
                && matches!(text(*a, s), "nonnull" | "_Nonnull")
                && text(*b, s) == "instancetype" =>
        {
            Some(owner)
        }
        [a, b]
            if a.kind() == "type_identifier"
                && b.kind() == "abstract_pointer_declarator"
                && text(*b, s) == "*"
                && crate::resolution::ident(text(*a, s)) =>
        {
            Some(text(*a, s))
        }
        _ => None,
    }
}
fn single_body<'t>(n: Node<'t>, k: &str) -> Option<Node<'t>> {
    let b = child(n, "compound_statement")?;
    let mut seq = kids(b);
    let one = seq.next()?;
    (one.kind() == k && seq.next().is_none()).then_some(one)
}
fn nil_body(m: Node, s: &str) -> bool {
    single_body(m, "return_statement").is_some_and(|r| {
        let mut more = kids(r);
        more.next()
            .is_some_and(|v| v.kind() == "identifier" && text(v, s) == "nil")
            && more.next().is_none()
    })
}
fn nullary_message<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(Node<'a>, &'s str)> {
    if n.kind() != "message_expression" || n.child_count() != 4 {
        return None;
    }
    let m = field(n, "method")?;
    let receiver = field(n, "receiver")?;
    (m.kind() == "identifier").then(|| (receiver, text(m, s)))
}
fn anchor<'g>(g: &'g GraphFile, n: Node, owner: &str, sel: &Selector, s: &str) -> Option<&'g str> {
    let q = format!("{owner}::{}", sel.name);
    let at = point(n, s);
    let mut ids = g.nodes.iter().filter(|v| {
        v.kind == "method" && v.qualified_name == q && (v.start_line, v.start_column) == at
    });
    let from = ids.next()?;
    ids.next().is_none().then_some(&from.id)
}
fn declarations<'t>(root: Node<'t>, s: &str) -> Option<BTreeMap<String, Class<'t>>> {
    if root.named_child_count() > 256 {
        return None;
    }
    let mut classes = BTreeMap::<String, Class>::new();
    for n in kids(root) {
        // An imported/conditional/category environment is not this local proof.
        if !matches!(n.kind(), "class_interface" | "class_implementation")
            || n.named_child_count() > 256
            || (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == "("))
        {
            return None;
        }
        let name = kids(n).next().filter(|k| k.kind() == "identifier")?;
        let owner = text(name, s);
        if !crate::resolution::ident(owner) {
            return None;
        }
        let c = classes.entry(owner.into()).or_default();
        let interface = n.kind() == "class_interface";
        if interface {
            if c.interface {
                return None;
            }
            c.interface = true;
            c.base = field(n, "superclass").map(|x| text(x, s).to_owned());
        } else {
            if c.implementation {
                return None;
            }
            c.implementation = true;
        }
        for k in kids(n).filter(|k| *k != name && Some(*k) != field(n, "superclass")) {
            let m = if interface && k.kind() == "method_declaration" {
                k
            } else if !interface
                && k.kind() == "implementation_definition"
                && k.named_child_count() == 1
            {
                k.named_child(0)
                    .filter(|m| m.kind() == "method_definition")?
            } else {
                return None;
            };
            let sel = method(m, s)?;
            let map = if interface { &mut c.decl } else { &mut c.body };
            map.entry(sel).or_default().push(m);
        }
    }
    Some(classes)
}
pub(super) fn proposals(g: &GraphFile, root: Node, s: &str) -> Vec<Candidate> {
    if g.nodes.len() > 4096 {
        return vec![];
    }
    let Some(table) = declarations(root, s) else {
        return vec![];
    };
    let mut out = vec![];
    for (name, c) in &table {
        for (sel, defs) in &c.body {
            let [caller] = defs.as_slice() else {
                continue;
            };
            if sel.name.contains(':') {
                continue;
            }
            if let Some(q) = propose(g, s, &table, name, sel, *caller) {
                out.push(q);
            }
        }
    }
    out
}
fn propose(
    g: &GraphFile,
    s: &str,
    table: &BTreeMap<String, Class>,
    caller_owner: &str,
    caller_sel: &Selector,
    caller: Node,
) -> Option<Candidate> {
    let stmt = single_body(caller, "expression_statement")?;
    if stmt.named_child_count() != 1 {
        return None;
    }
    let outer = stmt.named_child(0)?;
    let (inner, leaf) = nullary_message(outer, s)?;
    let (recv, factory) = nullary_message(inner, s)?;
    if recv.kind() != "identifier" || !text(recv, s).as_bytes().first()?.is_ascii_uppercase() {
        return None;
    }
    let recv = text(recv, s);
    let c = table.get(recv)?;
    let fkey = Selector {
        class_method: true,
        name: factory.into(),
    };
    let (decl, body) = (u(c.decl.get(&fkey))?, u(c.body.get(&fkey))?);
    let first = result_class(return_type(decl)?, recv, s)?;
    if result_class(return_type(body)?, recv, s)? != first
        || text(return_type(decl)?, s) != text(return_type(body)?, s)
    {
        return None;
    }
    let skey = Selector {
        class_method: false,
        name: leaf.into(),
    };
    let mut owner = first;
    let mut path = BTreeSet::new();
    let (target_body, dest) = loop {
        if path.len() >= 16 || !path.insert(owner.to_owned()) {
            return None;
        }
        let c = table.get(owner)?;
        if !c.interface || !c.implementation {
            return None;
        }
        if c.decl.contains_key(&skey) || c.body.contains_key(&skey) {
            let d = u(c.decl.get(&skey))?;
            let m = u(c.body.get(&skey))?;
            if text(return_type(d)?, s) != text(return_type(m)?, s) {
                return None;
            }
            break (m, owner);
        }
        owner = c.base.as_deref()?;
    };
    path.insert(recv.into());
    path.insert(caller_owner.into());
    let from = anchor(g, caller, caller_owner, caller_sel, s)?;
    let to = anchor(g, target_body, dest, &skey, s)?;
    if from == to {
        return None;
    }
    let (line, col) = point(outer, s);
    Some(Candidate {
        names: path,
        edge: Edge {
            source: from.into(),
            target: to.into(),
            kind: "calls".into(),
            line: Some(line),
            column: Some(col),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"evidence":"objc-declared-factory-selector","dispatch":"static-selector-navigation","runtimeVerified":false,
          "indexedFactoryBodyReturnsNil":nil_body(body,s),"factoryOwner":recv,"factorySelector":factory,"declaredResultClass":first,"methodOwner":dest,"instanceSelector":leaf}),
        },
    })
}
