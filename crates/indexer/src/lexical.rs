//! Scope vetoes for import-based resolution. A source-level Python assignment
//! shadows across its entire function, even above the assignment line. JS
//! block/catch/parameter bindings are kept in their corresponding lexical scope.
pub(crate) mod local_calls;
use cg_core::Reference;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tree_sitter::{Node, Parser};

pub fn reference_positions<'a>(
    s: &str,
    refs: impl Iterator<Item = (usize, &'a Reference)>,
) -> Vec<(usize, usize)> {
    positioned_offsets(s, refs.map(|(i, r)| (i, r.line, r.column)))
}
/// Convert sorted or unsorted one-based line / UTF-16 column inputs to byte offsets
/// in one text pass. Ignore missing lines and offsets inside a surrogate pair.
pub(super) fn positioned_offsets(
    s: &str,
    points: impl Iterator<Item = (usize, u32, u32)>,
) -> Vec<(usize, usize)> {
    let mut by_line: BTreeMap<u32, Vec<(usize, usize)>> = BTreeMap::new();
    for (i, line, col) in points {
        by_line.entry(line).or_default().push((col as usize, i));
    }
    let mut out = vec![];
    let mut start = 0;
    for (row, line) in s.split_inclusive('\n').enumerate() {
        if let Some(cols) = by_line.get_mut(&(row as u32 + 1)) {
            cols.sort_unstable();
            let mut next = cols.iter().peekable();
            let mut units = 0;
            for (off, ch) in line.char_indices() {
                while let Some(&&(want, i)) = next.peek() {
                    if want > units {
                        break;
                    }
                    if want == units {
                        out.push((i, start + off))
                    }
                    next.next();
                }
                if next.peek().is_none() {
                    break;
                }
                units += ch.len_utf16();
            }
        }
        start += line.len();
    }
    out
}
fn scope(k: &str) -> bool {
    matches!(
        k,
        "module"
            | "program"
            | "function_definition"
            | "class_definition"
            | "lambda"
            | "list_comprehension"
            | "set_comprehension"
            | "dictionary_comprehension"
            | "generator_expression"
            | "function_declaration"
            | "function_expression"
            | "method_definition"
            | "arrow_function"
            | "generator_function_declaration"
            | "generator_function"
            | "statement_block"
            | "catch_clause"
            | "for_in_statement"
            | "for_statement"
    )
}
fn pattern<'s>(n: Node<'_>, src: &'s str, out: &mut BTreeSet<&'s str>) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(&src[n.byte_range()]);
            }
            "typed_default_parameter"
            | "default_parameter"
            | "assignment_pattern"
            | "pair_pattern"
            | "required_parameter"
            | "optional_parameter" => {
                if let Some(p) = n
                    .child_by_field_name("name")
                    .or_else(|| n.child_by_field_name("left"))
                    .or_else(|| n.child_by_field_name("value"))
                    .or_else(|| n.child_by_field_name("pattern"))
                {
                    stack.push(p);
                }
            }
            "typed_parameter"
            | "list_splat_pattern"
            | "dictionary_splat_pattern"
            | "rest_pattern"
            | "as_pattern_target" => {
                if let Some(p) = n.named_child(0) {
                    stack.push(p)
                }
            }
            "parameters" | "lambda_parameters" | "formal_parameters" | "pattern_list"
            | "tuple_pattern" | "list_pattern" | "array_pattern" | "object_pattern" | "tuple"
            | "list" => {
                for i in 0..n.named_child_count() {
                    if let Some(c) = n.named_child(i) {
                        stack.push(c)
                    }
                }
            }
            _ => (),
        }
    }
}
pub fn blocked(lang: &str, src: &str, refs: &[Reference]) -> BTreeSet<usize> {
    let python = lang == "python";
    if !(python || matches!(lang, "typescript" | "tsx" | "javascript" | "jsx"))
        || !(src.contains("import") || refs.iter().any(|r| r.reference_kind == "function_ref"))
    {
        return BTreeSet::new();
    }
    let mut p = Parser::new();
    let Some(t) = cg_kernel::grammar_for(lang)
        .and_then(|g| p.set_language(&g).ok())
        .and_then(|_| p.parse(src, None))
    else {
        return (0..refs.len()).collect();
    };
    let root = t.root_node();
    let mut c = root.walk();
    let mut scopes = vec![];
    let mut names = HashMap::<usize, BTreeSet<&str>>::new();
    loop {
        let n = c.node();
        let k = n.kind();
        // Python loops do not introduce scope. In particular a loop target
        // shadows the imported binding throughout its enclosing function.
        let enters = scope(k) && (!python || k != "for_statement");
        if enters {
            scopes.push(n.id());
        }
        if let Some(id) = scopes.last().copied() {
            let out = names.entry(id).or_default();
            if python {
                match k {
                    "parameters" | "lambda_parameters" => pattern(n, src, out),
                    "assignment"
                    | "augmented_assignment"
                    | "for_in_clause"
                    | "for_statement"
                    | "named_expression" => {
                        if let Some(p) = n
                            .child_by_field_name("left")
                            .or_else(|| n.child_by_field_name("name"))
                        {
                            pattern(p, src, out)
                        }
                    }
                    "as_pattern" => {
                        if let Some(p) = n.child_by_field_name("alias") {
                            pattern(p, src, out)
                        }
                    }
                    "import_statement" | "import_from_statement" if id != root.id() => {
                        let module = n.child_by_field_name("module_name");
                        for i in 0..n.named_child_count() {
                            let Some(v) = n.named_child(i) else { continue };
                            if Some(v) == module {
                                continue;
                            }
                            if let Some(a) = v.child_by_field_name("alias") {
                                out.insert(&src[a.byte_range()]);
                            } else if v.kind() == "dotted_name" {
                                out.insert(src[v.byte_range()].split('.').next().unwrap());
                            }
                        }
                    }
                    _ => (),
                }
            } else {
                match k {
                    "formal_parameters" => pattern(n, src, out),
                    "arrow_function" | "catch_clause" => {
                        if let Some(p) = n.child_by_field_name("parameter") {
                            pattern(p, src, out)
                        }
                    }
                    "assignment_expression" | "augmented_assignment_expression" => {
                        if let Some(p) = n.child_by_field_name("left") {
                            pattern(p, src, out);
                        }
                    }
                    "variable_declarator" => {
                        if let Some(p) = n.child_by_field_name("name") {
                            pattern(p, src, out)
                        }
                    }
                    _ => (),
                }
            }
        }
        if c.goto_first_child() {
            continue;
        }
        loop {
            let at = c.node();
            if scopes.last() == Some(&at.id()) {
                scopes.pop();
            }
            if c.goto_next_sibling() {
                break;
            }
            if !c.goto_parent() {
                let mut out = BTreeSet::new();
                for (i, off) in reference_positions(src, refs.iter().enumerate()) {
                    let head = refs[i]
                        .reference_name
                        .split(['.', ':'])
                        .next()
                        .unwrap_or("");
                    let mut a = root.descendant_for_byte_range(off, off.saturating_add(1));
                    while let Some(n) = a {
                        if names.get(&n.id()).is_some_and(|s| s.contains(head)) {
                            out.insert(i);
                            break;
                        }
                        a = n.parent();
                    }
                }
                return out;
            }
        }
    }
}
