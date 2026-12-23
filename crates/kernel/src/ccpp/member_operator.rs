//! Certify a specific recovery of the pinned C++ grammar. The control tree is
//! never used with its invented spelling: all visitors read the original text.
use std::collections::BTreeMap;
use std::ops::Range;
use tree_sitter::{Node, Parser, Tree};

const MAX_SITES: usize = 32;
struct Site {
    recv: Range<usize>,
    access: Range<usize>,
    member: Range<usize>,
}
// A returned member of a literal zero-argument call is not a typed receiver
// proof. Accept its well-formed CST so the extractor can keep the *inner*
// call, without manufacturing an outer operator edge.
fn receiver(recv: Node<'_>, access: Node<'_>) -> bool {
    match recv.kind() {
        "identifier" => true,
        "this" => access.kind() == "->",
        "call_expression" => {
            let Some(f) = recv.child_by_field_name("function") else {
                return false;
            };
            let Some(args) = recv.child_by_field_name("arguments") else {
                return false;
            };
            f.kind() == "field_expression"
                && f.child_count() == 3
                && args.kind() == "argument_list"
                && args.child_count() == 2
                && f.child_by_field_name("argument")
                    .is_some_and(|x| x.kind() == "identifier")
                && f.child_by_field_name("field")
                    .is_some_and(|x| x.kind() == "field_identifier")
        }
        _ => false,
    }
}
fn spelling(member: Node<'_>, args: Node<'_>, src: &str) -> Option<()> {
    let keyword = member.child(0)?;
    let op = member.child(1)?;
    let gap = src.as_bytes().get(keyword.end_byte()..op.start_byte())?;
    if keyword.kind() != "operator"
        || gap.len() > 16
        || !gap.iter().all(|c| matches!(c, b' ' | b'\t'))
        || !(matches!(op.kind(), "+" | "[]" | "()" | "==")
            || (op.kind() == "*" && args.child_count() == 2))
        || src.get(op.byte_range())? != op.kind()
    {
        return None;
    }
    Some(())
}
fn parts(n: Node<'_>, src: &str) -> Option<Site> {
    let c = n.parent()?;
    if c.kind() != "call_expression"
        || c.child_count() != 3
        || c.child(1)? != n
        || n.child_count() != 2
    {
        return None;
    }
    let recv = c.child_by_field_name("function")?;
    let args = c.child_by_field_name("arguments")?;
    let access = n.child(0)?;
    let member = n.child(1)?;
    if !receiver(recv, access)
        || recv.has_error()
        || args.kind() != "argument_list"
        || args.has_error()
        || !matches!(access.kind(), "." | "->")
        || member.kind() != "operator_name"
        || member.has_error()
        || member.child_count() != 2
        || member.child(0)?.kind() != "operator"
    {
        return None;
    }
    spelling(member, args, src)?;
    Some(Site {
        recv: recv.byte_range(),
        access: access.byte_range(),
        member: member.byte_range(),
    })
}
fn same_outside<'a>(
    a: Node<'a>,
    b: Node<'a>,
    sites: &BTreeMap<(usize, usize), Site>,
) -> Option<()> {
    if a.kind_id() != b.kind_id() || a.byte_range() != b.byte_range() {
        return None;
    }
    if a.kind() == "call_expression" {
        if let Some(s) = sites.get(&(a.start_byte(), a.end_byte())) {
            let f = b.child_by_field_name("function")?;
            if b.child_count() != 2
                || f.kind() != "field_expression"
                || f.child_count() != 3
                || f.child_by_field_name("argument")?.byte_range() != s.recv
                || f.child_by_field_name("operator")?.byte_range() != s.access
                || f.child_by_field_name("field")?.byte_range() != s.member
                || f.child_by_field_name("field")?.kind() != "field_identifier"
            {
                return None;
            }
            // The complex receiver (including its original nested call) must
            // also match, not only its byte range.
            same_outside(
                a.child_by_field_name("function")?,
                f.child_by_field_name("argument")?,
                sites,
            )?;
            return same_outside(
                a.child_by_field_name("arguments")?,
                b.child_by_field_name("arguments")?,
                sites,
            );
        }
    }
    if a.child_count() != b.child_count() {
        return None;
    }
    for i in 0..a.child_count() {
        if a.field_name_for_child(i as u32) != b.field_name_for_child(i as u32) {
            return None;
        }
        same_outside(a.child(i)?, b.child(i)?, sites)?;
    }
    Some(())
}
pub(super) fn certify(
    parser: &mut Parser,
    raw: &Tree,
    s: &str,
) -> Option<(Tree, Vec<(usize, usize)>)> {
    if !raw.root_node().has_error() {
        return None;
    }
    let mut stack = vec![raw.root_node()];
    let mut sites = BTreeMap::new();
    while let Some(n) = stack.pop() {
        if n.is_missing() {
            return None;
        }
        if n.is_error() {
            if sites.len() >= MAX_SITES {
                return None;
            }
            let site = parts(n, s)?;
            let p = n.parent()?;
            sites.insert((p.start_byte(), p.end_byte()), site);
            continue;
        }
        let mut cur = n.walk();
        stack.extend(n.children(&mut cur).filter(|c| c.has_error()));
    }
    if sites.is_empty() {
        return None;
    }
    let line_starts = crate::textutil::line_starts(s);
    let mut bytes = s.as_bytes().to_owned();
    let mut positions = Vec::new();
    for x in sites.values() {
        bytes[x.member.clone()].fill(b'x');
        let line = line_starts.partition_point(|&b| b <= x.member.start);
        positions.push((
            line,
            s.get(line_starts[line.checked_sub(1)?]..x.member.start)?
                .encode_utf16()
                .count(),
        ));
    }
    let control = parser.parse(bytes, None)?;
    crate::limits::validate_tree(&control).ok()?;
    if control.root_node().has_error() {
        return None;
    }
    same_outside(raw.root_node(), control.root_node(), &sites)?;
    Some((control, positions))
}
/// Byte-aligned certified field-expression view for resolver consumers only.
/// Clean input and unrelated malformed input both return None.
pub fn certified_cpp_member_tree(s: &str) -> Option<Tree> {
    if s.len() > 4 * 1024 * 1024 {
        return None;
    }
    let mut p = Parser::new();
    p.set_language(&crate::grammar_for("cpp")?).ok()?;
    let raw = p.parse(s, None)?;
    crate::limits::validate_tree(&raw).ok()?;
    certify(&mut p, &raw, s).map(|(t, _)| t)
}
