//! An include token at EOF is missing only its terminating newline in these
//! pinned grammars. Repair validation is separate from the original output:
//! use the original tree and coordinates only if appending a single ASCII
//! newline makes the *whole file* error-free.
use tree_sitter::{Parser, Tree};

pub(super) fn certify(parser: &mut Parser, tree: &Tree, src: &str) -> Option<(usize, usize)> {
    if src.ends_with('\n') || !src.ends_with(['>', '"']) {
        return None;
    }
    let root = tree.root_node();
    let last = root.named_child(root.named_child_count().checked_sub(1)?)?;
    if last.kind() != "preproc_include" || !last.has_error() || last.end_byte() != src.len() {
        return None;
    }
    let path = last.child_by_field_name("path")?;
    if !matches!(path.kind(), "system_lib_string" | "string_literal")
        || path.has_error()
        || path.end_byte() != src.len()
    {
        return None;
    }
    let mut control = String::with_capacity(src.len() + 1);
    control.push_str(src);
    control.push('\n');
    let t = parser.parse(&control, None)?;
    crate::limits::validate_tree(&t).ok()?;
    if t.root_node().has_error() {
        return None;
    }
    let p = last.end_position();
    Some((
        p.row + 1,
        src[src.rfind('\n').map_or(0, |i| i + 1)..]
            .encode_utf16()
            .count(),
    ))
}
