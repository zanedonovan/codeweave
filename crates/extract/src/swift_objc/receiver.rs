//! Confirm only a direct Objective-C message in a single-statement method.
//! Do not turn a coincidentally identical selector or a caller-provided hint
//! into an inferred receiver type.
use cg_core::Reference;
use cg_kernel::ts::{Node, Parser};
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn only<'t>(n: Node<'t>, k: &str) -> Option<Node<'t>> {
    let mut v = children(n);
    let x = v.next()?;
    (v.next().is_none() && x.kind() == k).then_some(x)
}
pub(super) fn matches(s: &str, site: &Reference, class: &str, class_member: bool) -> Option<()> {
    if s.len() > 4 * 1024 * 1024
        || s.lines().any(|l| l.trim_start().starts_with('#'))
        || site.line == 0
    {
        return None;
    }
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for("objc")?).ok()?;
    let tree = p.parse(s, None)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let row = usize::try_from(site.line - 1).ok()?;
    let line = s
        .split_inclusive('\n')
        .take(row)
        .map(str::len)
        .sum::<usize>();
    let (receiver, selector) = site.reference_name.split_once('.')?;
    if !super::ident(receiver) || super::selector(selector).is_none() {
        return None;
    }
    for impl_ in children(root).filter(|n| n.kind() == "class_implementation") {
        for method in children(impl_)
            .filter(|n| n.kind() == "implementation_definition")
            .flat_map(children)
            .filter(|n| n.kind() == "method_definition")
        {
            let Some(body) = children(method).find(|n| n.kind() == "compound_statement") else {
                continue;
            };
            let Some(message) =
                only(body, "expression_statement").and_then(|v| only(v, "message_expression"))
            else {
                continue;
            };
            if message.start_position().row != row
                || s.get(line..message.start_byte())?.encode_utf16().count() != site.column as usize
            {
                continue;
            }
            let recv = message.child_by_field_name("receiver")?;
            if recv.kind() != "identifier" || &s[recv.byte_range()] != receiver {
                return None;
            }
            let mut keys = vec![];
            let mut colons = 0;
            for i in 0..message.child_count() {
                let child = message.child(i)?;
                if message.field_name_for_child(i as u32) == Some("method") {
                    keys.push(&s[child.byte_range()])
                }
                if child.kind() == ":" {
                    colons += 1;
                }
            }
            let spelling = if colons == 0 && keys.len() == 1 {
                keys[0].to_owned()
            } else if colons > 0 && keys.len() == colons {
                format!("{}:", keys.join(":"))
            } else {
                return None;
            };
            if spelling != selector {
                return None;
            }
            let mut ps = children(method)
                .filter(|n| n.kind() == "method_parameter")
                .filter(|p| {
                    children(*p).any(|n| n.kind() == "identifier" && &s[n.byte_range()] == receiver)
                });
            if class_member {
                return (receiver == class && ps.next().is_none()).then_some(());
            }
            let param = ps.next()?;
            if ps.next().is_some() {
                return None;
            }
            let ty = children(param)
                .find(|n| n.kind() == "method_type")
                .and_then(|n| only(n, "type_name"))?;
            let mut parts = children(ty);
            let n = parts.next()?;
            let ptr = parts.next()?;
            return (n.kind() == "type_identifier"
                && &s[n.byte_range()] == class
                && ptr.kind() == "abstract_pointer_declarator"
                && &s[ptr.byte_range()] == "*"
                && parts.next().is_none())
            .then_some(());
        }
    }
    None
}
