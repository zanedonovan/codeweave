//! Local static receiver evidence. Only Kotlin is recognized; unknown scope,
//! mutability, dynamic factories and overloaded methods are not guessed.
use cg_core::Reference;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tree_sitter::{Node, Parser};
pub type Hints = BTreeMap<usize, String>; // reference ordinal -> same-file type spelling

#[derive(Clone, Copy)]
enum Binding<'a> {
    Declared(&'a str),
    Constructor(&'a str),
}

fn child<'t>(n: Node<'t>, kind: &str) -> Option<Node<'t>> {
    (0..n.named_child_count())
        .filter_map(|i| n.named_child(i))
        .find(|x| x.kind() == kind)
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn plain_type<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    let ty = child(n, "user_type")?;
    let name = ty.named_child(0)?;
    (name.kind() == "type_identifier" && ty.byte_range() == name.byte_range())
        .then(|| text(name, s))
}
fn ctor<'s>(property: Node<'_>, s: &'s str) -> Option<&'s str> {
    let init = property.named_child(property.named_child_count().checked_sub(1)?)?;
    let callee = init.named_child(0)?;
    let suffix = init.named_child(1)?;
    (init.kind() == "call_expression"
        && init.named_child_count() == 2
        && callee.kind() == "simple_identifier"
        && suffix.kind() == "call_suffix"
        && suffix.named_child_count() == 1
        && suffix.named_child(0)?.kind() == "value_arguments")
        .then(|| text(callee, s))
}
type Table<'s> = BTreeMap<&'s str, Vec<(usize, usize, Option<Binding<'s>>)>>;
fn table<'s>(statements: Node<'_>, s: &'s str) -> Table<'s> {
    let mut result = Table::new();
    if let Some(params) = statements
        .parent()
        .filter(|n| n.kind() == "function_body")
        .and_then(|b| b.parent())
        .filter(|n| n.kind() == "function_declaration")
        .and_then(|n| child(n, "function_value_parameters"))
    {
        for p in (0..params.named_child_count())
            .filter_map(|i| params.named_child(i))
            .filter(|n| n.kind() == "parameter")
        {
            // The Kotlin grammar places parameter modifiers either on the
            // declaration or immediately before it. In particular `vararg`
            // means the parameter is an array, not the annotated element type.
            let plain_parameter = !p
                .prev_named_sibling()
                .is_some_and(|n| n.kind() == "parameter_modifiers")
                && child(p, "parameter_modifiers").is_none();
            if let Some(name) = child(p, "simple_identifier") {
                result.entry(text(name, s)).or_default().push((
                    0,
                    0,
                    plain_parameter
                        .then(|| plain_type(p, s))
                        .flatten()
                        .map(Binding::Declared),
                ));
            }
        }
    }
    for p in (0..statements.named_child_count())
        .filter_map(|i| statements.named_child(i))
        .filter(|n| n.kind() == "property_declaration")
    {
        let immutable = child(p, "binding_pattern_kind").is_some_and(|n| text(n, s) == "val");
        if let Some(var) = child(p, "variable_declaration") {
            if let Some(id) = child(var, "simple_identifier") {
                let binding = immutable
                    .then(|| {
                        if var.named_child_count() == 1 {
                            ctor(p, s).map(Binding::Constructor)
                        } else {
                            plain_type(var, s).map(Binding::Declared)
                        }
                    })
                    .flatten();
                result.entry(text(id, s)).or_default().push((
                    p.start_byte(),
                    p.end_byte(),
                    binding,
                ));
            }
        } else if let Some(vars) = child(p, "multi_variable_declaration") {
            for id in (0..vars.named_child_count())
                .filter_map(|i| vars.named_child(i))
                .filter_map(|v| child(v, "simple_identifier"))
            {
                result
                    .entry(text(id, s))
                    .or_default()
                    .push((p.start_byte(), p.end_byte(), None));
            }
        }
    }
    result
}
/// Block inference if the constructor spelling could refer to a value/function
/// or if a simple type could be an alias or type parameter. This veto is file
/// wide on purpose: abstaining on a harmless namesake beats a wrong call.
fn vetoes<'s>(root: Node<'_>, s: &'s str) -> Option<(BTreeSet<&'s str>, BTreeSet<&'s str>)> {
    let (mut value, mut ty) = (BTreeSet::new(), BTreeSet::new());
    let mut c = root.walk();
    for _ in 0..400_000 {
        let n = c.node();
        match n.kind() {
            "parameter"
            | "class_parameter"
            | "variable_declaration"
            | "function_declaration"
            | "catch_block" => {
                if let Some(id) = child(n, "simple_identifier") {
                    value.insert(text(id, s));
                }
            }
            "type_parameter" | "type_alias" => {
                if let Some(id) = child(n, "type_identifier") {
                    ty.insert(text(id, s));
                }
            }
            "import_header" => {
                if let Some(a) = child(n, "import_alias").and_then(|n| {
                    child(n, "type_identifier").or_else(|| child(n, "simple_identifier"))
                }) {
                    ty.insert(text(a, s));
                } else if let Some(path) = child(n, "identifier") {
                    if let Some(name) = text(path, s).rsplit('.').next() {
                        ty.insert(name);
                    }
                }
            }
            _ => (),
        }
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return Some((value, ty));
            }
        }
    }
    None
}
/// Convert only requested UTF-16 columns to bytes in one pass per source line.
fn positions(s: &str, rs: &[Reference]) -> Vec<(usize, usize)> {
    let mut by_line: BTreeMap<u32, Vec<(usize, usize)>> = BTreeMap::new();
    for (i, r) in rs.iter().enumerate() {
        if r.reference_kind == "calls"
            && r.reference_name
                .split_once('.')
                .is_some_and(|(a, b)| super::resolution::ident(a) && super::resolution::ident(b))
        {
            by_line
                .entry(r.line)
                .or_default()
                .push((r.column as usize, i));
        }
    }
    let mut result = vec![];
    let mut start = 0;
    for (l, line) in s.split_inclusive('\n').enumerate() {
        if let Some(cols) = by_line.get_mut(&(l as u32 + 1)) {
            cols.sort_unstable();
            let mut next = cols.iter().peekable();
            let mut units = 0;
            for (off, ch) in line.char_indices() {
                while let Some(&&(want, i)) = next.peek() {
                    if want > units {
                        break;
                    }
                    if want == units {
                        result.push((i, start + off))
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
    result
}
pub fn kotlin(s: &str, rs: &[Reference]) -> Hints {
    let sites = positions(s, rs);
    if sites.is_empty() {
        return Hints::new();
    }
    let mut p = Parser::new();
    let Some(t) = cg_kernel::grammar_for("kotlin")
        .and_then(|l| p.set_language(&l).ok())
        .and_then(|_| p.parse(s, None))
    else {
        return Hints::new();
    };
    let root = t.root_node();
    let Some((values, types)) = vetoes(root, s) else {
        return Hints::new();
    };
    let mut scopes = HashMap::new();
    let mut hints = Hints::new();
    for (i, off) in sites {
        let (receiver, member) = rs[i].reference_name.split_once('.').unwrap();
        let Some(id) = root.descendant_for_byte_range(off, off + receiver.len()) else {
            continue;
        };
        if id.kind() != "simple_identifier" || text(id, s) != receiver {
            continue;
        }
        let Some(nav) = id
            .parent()
            .filter(|n| n.kind() == "navigation_expression" && n.named_child(0) == Some(id))
        else {
            continue;
        };
        if nav
            .named_child(1)
            .and_then(|n| child(n, "simple_identifier"))
            .map(|n| text(n, s))
            != Some(member)
            || !nav
                .parent()
                .is_some_and(|n| n.kind() == "call_expression" && n.named_child(0) == Some(nav))
        {
            continue;
        }
        let mut a = nav;
        let mut block = None;
        for _ in 0..96 {
            let Some(u) = a.parent() else { break };
            a = u;
            match a.kind() {
                "statements" => {
                    block = Some(a);
                    break;
                }
                // A scope without its own statements list (e.g. single-expression
                // for bodies) can bind a different receiver even with no braces.
                "lambda_literal"
                | "anonymous_function"
                | "function_declaration"
                | "class_declaration"
                | "object_literal"
                | "control_structure_body"
                | "catch_block"
                | "for_statement"
                | "when_expression" => break,
                _ => (),
            }
        }
        let Some(block) = block else { continue };
        let tbl = scopes.entry(block.id()).or_insert_with(|| table(block, s));
        let Some(bindings) = tbl.get(receiver) else {
            continue;
        };
        let Some((_, end, Some(binding))) =
            bindings[..bindings.partition_point(|(start, _, _)| *start <= off)].last()
        else {
            continue;
        };
        if *end > off {
            continue;
        }
        let name = match *binding {
            Binding::Constructor(n) if !values.contains(n) => n,
            Binding::Declared(n) => n,
            _ => continue,
        };
        if !types.contains(name) {
            hints.insert(i, name.to_string());
        }
    }
    hints
}
