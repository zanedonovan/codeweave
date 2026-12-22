//! An iterative guard on recursive walkers: oversized valid trees produce a
//! diagnostic instead of overflowing the indexing thread.
pub(crate) fn validate_tree(tree: &tree_sitter::Tree) -> Result<(), String> {
    let mut cursor = tree.walk();
    let mut visited = 0usize;
    loop {
        visited += 1;
        if visited > 1_000_000 || cursor.depth() > 96 {
            return Err("syntax tree exceeds traversal budget".into());
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return Ok(());
            }
        }
    }
}
