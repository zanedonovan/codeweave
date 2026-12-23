//! Byte-preserving certificate for a hidden automatic-semicolon error in the
//! pinned Kotlin grammar. Only a one-member, one-line class body is eligible.
//! Never accept the raw erroneous tree as a general Kotlin program.
use tree_sitter::{Node, Parser, Tree};

const MAX_SITES: usize = 32;

pub const KOTLIN_MEMBER_RECOVERY: &str = "kotlin_terminal_member_semicolon";

pub(super) struct Control {
    pub tree: Tree,
    /// Original source positions: one-based line, zero-based UTF-16 column.
    pub sites: Vec<(usize, usize)>,
}

/// Reproduce exactly the extraction certificate before using the repaired tree
/// for another consumer (e.g. JVM import resolution). A clean or unrelated
/// invalid source is **not** a terminal-member recovery.
pub fn certified_kotlin_member_tree(source: &str) -> Option<Tree> {
    if source.len() > 4 * 1024 * 1024 {
        return None;
    }
    let mut p = Parser::new();
    p.set_language(&crate::grammar_for("kotlin")?).ok()?;
    let raw = p.parse(source, None)?;
    crate::limits::validate_tree(&raw).ok()?;
    certify(&mut p, &raw, source).map(|c| c.tree)
}

// Require all source-visible nodes (including punctuation/comments), their
// parent/child topology, and their original byte ranges to remain unchanged.
// The grammar's explicit/automatic semicolon is deliberately a hidden node.
fn same_visible_tree(raw: &Tree, control: &Tree, source: &str) -> bool {
    let (mut a, mut b) = (raw.walk(), control.walk());
    loop {
        // The native grammar can wrap a property in one coextensive ERROR;
        // the pinned WASM instead reports a hidden missing terminator. Only
        // this exact raw wrapper can disappear. Its sole real child, like
        // every other source-visible node, is compared to the clean control.
        if a.node().is_error()
            && (property_in_error(a.node(), source).is_none()
                || a.field_name() != b.field_name()
                || !a.goto_first_child())
        {
            return false;
        }
        let (x, y) = (a.node(), b.node());
        if x.kind_id() != y.kind_id()
            || x.byte_range() != y.byte_range()
            || a.field_name() != b.field_name()
        {
            return false;
        }
        let down = a.goto_first_child();
        if down != b.goto_first_child() {
            return false;
        }
        if down {
            continue;
        }
        loop {
            // The projected property is a child of the transparent wrapper.
            // At its end, the next real sibling is the wrapper's sibling.
            if a.node().parent().is_some_and(|parent| parent.is_error()) && !a.goto_parent() {
                return false;
            }
            let right = a.goto_next_sibling();
            if right != b.goto_next_sibling() {
                return false;
            }
            if right {
                break;
            }
            let up = a.goto_parent();
            if up != b.goto_parent() {
                return false;
            }
            if !up {
                return true;
            }
        }
    }
}

fn immutable_integer(n: Node<'_>, source: &str) -> bool {
    let mut parent = n.parent();
    if parent.is_some_and(|p| p.is_error()) {
        parent = parent.and_then(|p| p.parent());
    }
    let companion = parent
        .and_then(|p| p.parent())
        .is_some_and(|p| p.kind() == "companion_object");
    let i = usize::from(companion);
    if companion
        && !n.child(0).is_some_and(|m| {
            m.kind() == "modifiers"
                && m.child_count() == 1
                && source.get(m.byte_range()) == Some("const")
        })
    {
        return false;
    }
    if n.kind() != "property_declaration" || n.child_count() != i + 4 {
        return false;
    }
    let (Some(k), Some(v), Some(eq), Some(rhs)) =
        (n.child(i), n.child(i + 1), n.child(i + 2), n.child(i + 3))
    else {
        return false;
    };
    k.kind() == "binding_pattern_kind"
        && source.get(k.byte_range()) == Some("val")
        && v.kind() == "variable_declaration"
        && v.child_count() == 1
        && v.child(0)
            .is_some_and(|id| id.kind() == "simple_identifier")
        && eq.kind() == "="
        && rhs.kind() == "integer_literal"
        && source.as_bytes()[rhs.byte_range()]
            .iter()
            .all(u8::is_ascii_digit)
}
fn property_in_error<'a>(n: Node<'a>, source: &str) -> Option<Node<'a>> {
    let parent = n.parent()?;
    let prop = n.child(0)?;
    (n.is_error()
        && n.child_count() == 1
        && n.byte_range() == prop.byte_range()
        && !prop.has_error()
        && parent.kind() == "class_body"
        && parent.child_count() == 3
        && parent.child(1)? == n
        && immutable_integer(prop, source))
    .then_some(prop)
}
fn spare_byte(body: Node<'_>, source: &str) -> Option<(usize, (usize, usize))> {
    if body.kind() != "class_body"
        || !matches!(
            body.parent()?.kind(),
            "class_declaration" | "companion_object"
        )
        || body.child_count() != 3
    {
        return None;
    }
    let (open, fun, close) = (body.child(0)?, body.child(1)?, body.child(2)?);
    let fun = if fun.is_error() {
        property_in_error(fun, source)?
    } else {
        fun
    };
    if open.kind() != "{"
        || close.kind() != "}"
        || fun.has_error()
        || open.start_position().row != close.start_position().row
    {
        return None;
    }
    if fun.kind() == "function_declaration" && body.parent()?.kind() == "class_declaration" {
        let function_body = fun.named_child(fun.named_child_count().checked_sub(1)?)?;
        if function_body.kind() != "function_body" {
            return None;
        }
        let (a, b) = (function_body.child(0)?, function_body.child(1)?);
        let expression = function_body.child_count() == 2 && a.kind() == "=" && b.is_named();
        let empty_block = function_body.child_count() == 2 && a.kind() == "{" && b.kind() == "}";
        // A single literal-return block has the same hidden terminal-member
        // delimiter defect. Accept neither arbitrary statements nor a rewritten
        // return; the complete visible-tree certificate below is unchanged.
        let integer_return = function_body.child_count() == 3
            && a.kind() == "{"
            && function_body.child(2)?.kind() == "}"
            && b.kind() == "statements"
            && b.child_count() == 1
            && b.child(0).is_some_and(|jump| {
                jump.kind() == "jump_expression"
                    && jump.child_count() == 2
                    && jump.child(0).is_some_and(|kw| kw.kind() == "return")
                    && jump.child(1).is_some_and(|v| {
                        v.kind() == "integer_literal"
                            && source.as_bytes()[v.byte_range()]
                                .iter()
                                .all(u8::is_ascii_digit)
                    })
            });
        if !expression && !empty_block && !integer_return {
            return None;
        }
    } else if !immutable_integer(fun, source) {
        return None;
    }
    let at = close.start_byte().checked_sub(1)?;
    let gap = source.as_bytes().get(fun.end_byte()..close.start_byte())?;
    if gap.is_empty() || !gap.iter().all(|b| matches!(b, b' ' | b'\t')) {
        return None;
    }
    let pos = close.start_position();
    let line_start = close.start_byte().checked_sub(pos.column)?;
    Some((
        at,
        (
            pos.row + 1,
            source.get(line_start..at)?.encode_utf16().count(),
        ),
    ))
}

/// Both callers validate the original tree budget before admission. A bounded
/// number of edits must correct every error in the *whole* original file.
pub(super) fn certify(parser: &mut Parser, raw: &Tree, source: &str) -> Option<Control> {
    if !raw.root_node().has_error() {
        return None;
    }
    let mut anchors = Vec::new();
    let mut stack = vec![raw.root_node()];
    while let Some(n) = stack.pop() {
        if n.kind() == "class_body" && n.child(1).is_some_and(|x| x.is_error()) {
            anchors.push(spare_byte(n, source)?);
            if anchors.len() > MAX_SITES {
                return None;
            }
            continue;
        }
        if n.is_error() || n.is_missing() {
            return None;
        }
        let mut cursor = n.walk();
        let pending = stack.len();
        for child in n.children(&mut cursor).filter(|c| c.has_error()) {
            stack.push(child);
            // Every disjoint pending subtree requires at least one certified site.
            if stack.len() + anchors.len() > MAX_SITES {
                return None;
            }
        }
        if pending == stack.len() {
            anchors.push(spare_byte(n, source)?);
            if anchors.len() > MAX_SITES {
                return None;
            }
        }
    }
    anchors.sort_unstable_by_key(|(at, _)| *at);
    let mut bytes = source.as_bytes().to_owned();
    for &(at, _) in &anchors {
        bytes[at] = b';';
    }
    let tree = parser.parse(&bytes, None)?;
    crate::limits::validate_tree(&tree).ok()?;
    if tree.root_node().has_error() || !same_visible_tree(raw, &tree, source) {
        return None;
    }
    Some(Control {
        tree,
        sites: anchors.into_iter().map(|(_, pos)| pos).collect(),
    })
}
