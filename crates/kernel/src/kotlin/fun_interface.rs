//! Native counterpart of the original Kotlin "fun interface" recovery hook.
//! A token-level certificate prevents an otherwise broken file from becoming a
//! partial success just because a valid SAM interface appears elsewhere in it.
use super::{Extra, Scope, Walker};
use tree_sitter::{Node, Parser, Tree};

fn named(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count()).filter_map(move |i| node.named_child(i))
}

fn keyword_pair<'a>(n: Node<'a>, src: &str) -> Option<(Node<'a>, Node<'a>)> {
    if !matches!(n.kind(), "ERROR" | "function_declaration") {
        return None;
    }
    if n.kind() == "ERROR" && n.child(0).is_some_and(|c| c.kind() == "{") {
        return None;
    }
    let fun = (0..n.child_count())
        .filter_map(|i| n.child(i))
        .find(|c| !c.is_named() && c.kind() == "fun")?;
    let token = named(n)
        .chain(named(n).filter(|c| c.is_error()).flat_map(named))
        .filter(|c| c.kind() == "user_type")
        .flat_map(named)
        .find(|c| c.kind() == "type_identifier" && &src[c.byte_range()] == "interface")?;
    if fun.end_byte() > token.start_byte()
        || !src[fun.end_byte()..token.start_byte()].trim().is_empty()
    {
        return None;
    }
    Some((fun, token))
}

/// Return only after a second, bounded full-file parse succeeds *without* any
/// error and accounts for each original token pair as a real interface node.
/// Original source is not modified; offsets and facts use the original CST.
pub(super) fn certify(parser: &mut Parser, tree: &Tree, src: &str) -> Option<Vec<(usize, usize)>> {
    if !src.contains("interface") {
        return None;
    }
    let mut anchors = Vec::new();
    let mut todo = vec![tree.root_node()];
    while let Some(n) = todo.pop() {
        if let Some((fun, interface)) = keyword_pair(n, src) {
            anchors.push((
                fun.byte_range(),
                interface.start_byte(),
                fun.start_position(),
            ));
            if anchors.len() > 32 {
                return None;
            }
        }
        todo.extend(named(n));
    }
    if anchors.is_empty() {
        return None;
    }
    anchors.sort_by_key(|a| a.0.start);
    let mut safe = src.as_bytes().to_owned();
    for (r, _, _) in &anchors {
        if safe.get(r.clone()) != Some(b"fun") {
            return None;
        }
        safe[r.clone()].fill(b' ');
    }
    let control = parser.parse(&safe, None)?;
    crate::limits::validate_tree(&control).ok()?;
    if control.root_node().has_error() {
        return None;
    }
    let mut certified = std::collections::BTreeSet::new();
    let mut stack = vec![control.root_node()];
    while let Some(n) = stack.pop() {
        if n.kind() == "class_declaration" {
            if let Some(k) = (0..n.child_count())
                .filter_map(|i| n.child(i))
                .find(|k| k.kind() == "interface" && !k.is_named())
            {
                certified.insert(k.start_byte());
            }
        }
        stack.extend(named(n));
    }
    if !anchors.iter().all(|(_, i, _)| certified.contains(i)) {
        return None;
    }
    Some(
        anchors
            .iter()
            .map(|(r, _, p)| {
                let start = src[..r.start].rfind('\n').map_or(0, |i| i + 1);
                (p.row + 1, src[start..r.start].encode_utf16().count())
            })
            .collect(),
    )
}

pub(super) fn visit<'t>(w: &mut Walker<'t>, n: Node<'t>) -> bool {
    if n.kind() == "lambda_literal" {
        return n
            .prev_sibling()
            .is_some_and(|p| p.is_error() && keyword_pair(p, w.src).is_some());
    }
    if keyword_pair(n, w.src).is_none() {
        return false;
    }
    let nested = (n.kind() == "function_declaration")
        .then(|| {
            named(n)
                .filter(|c| c.is_error())
                .flat_map(named)
                .find(|c| c.kind() == "simple_identifier")
        })
        .flatten();
    let Some(name) = nested.or_else(|| named(n).find(|c| c.kind() == "simple_identifier")) else {
        return false;
    };
    let name = w.text(name).to_owned();
    let Some(row) = w.create_node("interface", &name, n, Extra::default()) else {
        return false;
    };
    w.stack.push(Scope {
        row,
        kind: "interface",
        name,
    });
    if n.is_error() {
        if let Some(body) = n.next_sibling().filter(|c| c.kind() == "lambda_literal") {
            for stmt in named(body)
                .filter(|c| c.kind() == "statements")
                .flat_map(named)
            {
                w.visit_node(stmt);
            }
        }
    }
    w.stack.pop();
    true
}
