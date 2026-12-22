//! Upstream's native TS kernel defers syntax errors to the JS/WASM walker.
//! This one grammar ambiguity can be recovered in Rust: the TS assertion
//! `as import("module").Type[]` is parsed as a subscript with a missing index.
//! All defects must match that exact CST shape, or the file fails as before.
use tree_sitter::{Node, Tree};
fn qualifies(missing: Node) -> bool {
    if !missing.is_missing()
        || missing.kind() != "identifier"
        || missing.start_byte() != missing.end_byte()
    {
        return false;
    }
    let Some(sub) = missing.parent().filter(|n| {
        n.kind() == "subscript_expression" && n.child_by_field_name("index") == Some(missing)
    }) else {
        return false;
    };
    let Some(object) = sub
        .child_by_field_name("object")
        .filter(|o| o.kind() == "as_expression")
    else {
        return false;
    };
    let Some(mut tail) = object.named_child(object.named_child_count().saturating_sub(1)) else {
        return false;
    };
    // Qualified nested package types form a member chain ending at import("…").
    if tail.kind() != "member_expression" {
        return false;
    }
    while tail.kind() == "member_expression" {
        if !tail
            .child_by_field_name("property")
            .is_some_and(|p| p.kind() == "property_identifier")
        {
            return false;
        }
        let Some(o) = tail.child_by_field_name("object") else {
            return false;
        };
        tail = o;
    }
    tail.kind() == "call_expression"
        && tail
            .child_by_field_name("function")
            .is_some_and(|f| f.kind() == "import")
        && tail.child_by_field_name("arguments").is_some_and(|a| {
            a.named_child_count() == 1 && a.named_child(0).is_some_and(|s| s.kind() == "string")
        })
}
pub(super) fn classify(tree: &Tree, s: &str) -> Option<Vec<(usize, usize)>> {
    let mut todo = vec![tree.root_node()];
    let mut diagnostics = Vec::new();
    while let Some(n) = todo.pop() {
        if n.is_error() {
            return None;
        }
        if n.is_missing() {
            if !qualifies(n) || diagnostics.len() >= 32 {
                return None;
            }
            let row = n.start_position().row;
            let byte = n.start_byte();
            let start = s[..byte].rfind('\n').map_or(0, |v| v + 1);
            diagnostics.push((row + 1, s[start..byte].encode_utf16().count()));
            continue;
        }
        let mut cursor = n.walk();
        for c in n.children(&mut cursor).filter(|c| c.has_error()) {
            todo.push(c)
        }
    }
    (!diagnostics.is_empty()).then_some(diagnostics)
}
