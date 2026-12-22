//! A local, *empty* macro between '(' and '*' in a C function-pointer typedef is
//! semantically whitespace. Validate the original CST and the entire corrected
//! document, with a preceding unconditional #define and no intervening
//! directive. Never enable preprocessing, discover includes or suppress general
//! errors. Only return a corrected CST that still indexes the original byte offsets.
use tree_sitter::{Node, Parser, Tree};
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
pub fn certify(parser: &mut Parser, original: &Tree, src: &str) -> Option<(Tree, usize, usize)> {
    let mut def = None;
    let mut ranges = vec![];
    let root = original.root_node();
    let mut c = root.walk();
    for n in root.named_children(&mut c) {
        if n.kind() == "comment" {
            continue;
        }
        if n.kind() == "preproc_def" && !n.has_error() && field(n, "value").is_none() {
            def = field(n, "name").map(|name| &src[name.byte_range()]);
            continue;
        }
        let known = def.take();
        if !n.has_error() || n.kind() != "type_definition" {
            continue;
        }
        let f = field(n, "declarator")?;
        let p = field(f, "declarator")?;
        let err = p.named_child(0)?;
        let ptr = p.named_child(1)?;
        if p.kind() != "parenthesized_declarator"
            || f.kind() != "function_declarator"
            || p.named_child_count() != 2
            || !err.is_error()
            || err.named_child_count() != 1
            || ptr.kind() != "pointer_declarator"
            || ptr.has_error()
            || ptr.start_byte() < err.end_byte()
            || field(ptr, "declarator")?.kind() != "type_identifier"
        {
            return None;
        }
        let name = known?;
        if name.is_empty()
            || &src[err.byte_range()] != name
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || ranges.len() >= 32
        {
            return None;
        }
        ranges.push(err.byte_range());
    }
    let first = ranges.first()?.start;
    let mut buf = src.as_bytes().to_vec();
    for r in ranges {
        buf[r].fill(b' ')
    }
    let control = parser.parse(buf, None)?;
    crate::limits::validate_tree(&control).ok()?;
    if control.root_node().has_error() {
        return None;
    }
    let line = src[..first].bytes().filter(|b| *b == b'\n').count() + 1;
    let start = src[..first].rfind('\n').map_or(0, |i| i + 1);
    Some((control, line, src[start..first].encode_utf16().count()))
}
