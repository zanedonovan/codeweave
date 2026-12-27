//! A JSX tag refers to a value; it is not a call instruction.
use crate::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
#[derive(Default)]
pub(super) struct Bridge {
    defs: BTreeMap<(String, String), Vec<String>>,
    sites: BTreeMap<String, Vec<Reference>>,
}
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn pascal(s: &str) -> bool {
    s.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}
fn fun(k: &str) -> bool {
    matches!(
        k,
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    )
}
fn jsx(n: Node<'_>) -> bool {
    matches!(n.kind(), "jsx_element" | "jsx_self_closing_element")
}
fn expr(n: Node<'_>) -> bool {
    if jsx(n) || n.kind() == "null" {
        return true;
    }
    n.kind() == "parenthesized_expression" && kids(n).next().is_some_and(expr)
}
fn renders(n: Node<'_>) -> bool {
    let Some(body) = n.child_by_field_name("body") else {
        return false;
    };
    if expr(body) {
        return true;
    }
    body.kind() == "statement_block"
        && kids(body)
            .filter(|r| r.kind() == "return_statement")
            .any(|r| kids(r).next().is_some_and(expr))
}
fn pattern<'s>(n: Node<'_>, src: &'s str, names: &mut BTreeSet<&'s str>) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        match n.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                names.insert(text(n, src));
            }
            "required_parameter" | "optional_parameter" => {
                stack.extend(
                    n.child_by_field_name("pattern")
                        .or_else(|| n.child_by_field_name("name")),
                );
            }
            "assignment_pattern" | "object_assignment_pattern" => {
                stack.extend(n.child_by_field_name("left"))
            }
            "pair_pattern" => stack.extend(n.child_by_field_name("value")),
            "object_pattern" | "array_pattern" | "rest_pattern" | "formal_parameters" => {
                stack.extend(kids(n))
            }
            _ => (),
        }
    }
}
type Symbols<'a> = BTreeMap<(&'a str, u32, u32), Vec<(&'a str, &'a str)>>;
fn find<'a>(ids: &Symbols<'a>, n: Node<'_>, name: &str) -> Option<(&'a str, &'a str)> {
    let key = (
        name,
        n.start_position().row as u32 + 1,
        n.end_position().row as u32 + 1,
    );
    let [x] = ids.get(&key)?.as_slice() else {
        return None;
    };
    Some(*x)
}
// A second wrapper has an owner only when the *canonical* source extraction
// certified this exact top-level component. In the native TS/JS extractor the
// sole admitted two-call initializer is memo(forwardRef(render)); the original
// compatibility walker is never supplied here. Match both direct arguments,
// the complete declarator span and file containment instead of walking generic
// call ancestors or finding a same-named component.
fn nested_render_owner<'a>(
    render: Node<'_>,
    inner_args: Node<'_>,
    inner_call: Node<'_>,
    outer_args: Node<'_>,
    src: &str,
    graph: &'a GraphFile,
) -> Option<&'a str> {
    let direct = |call: Node<'_>, args: Node<'_>, value: Node<'_>| {
        call.kind() == "call_expression"
            && args.kind() == "arguments"
            && call.child_by_field_name("arguments") == Some(args)
            && kids(args).eq([value])
            && !(0..call.child_count()).any(|i| {
                call.child(i)
                    .is_some_and(|n| matches!(n.kind(), "?." | "optional_chain"))
            })
    };
    let outer_call = outer_args.parent()?;
    if !direct(inner_call, inner_args, render) || !direct(outer_call, outer_args, inner_call) {
        return None;
    }
    let decl = outer_call.parent()?;
    let lexical = decl.parent()?;
    let mut statement = lexical.parent()?;
    if statement.kind() == "export_statement" {
        statement = statement.parent()?;
    }
    if decl.kind() != "variable_declarator"
        || decl.child_by_field_name("value") != Some(outer_call)
        || lexical.kind() != "lexical_declaration"
        || !(0..lexical.child_count())
            .any(|i| lexical.child(i).is_some_and(|n| n.kind() == "const"))
        || statement.kind() != "program"
    {
        return None;
    }
    let name = decl.child_by_field_name("name")?;
    if name.kind() != "identifier" {
        return None;
    }
    let name = text(name, src);
    let start = decl.start_position();
    let end = decl.end_position();
    let start_col = src
        .get(decl.start_byte().checked_sub(start.column)?..decl.start_byte())?
        .encode_utf16()
        .count() as u32;
    let end_col = src
        .get(decl.end_byte().checked_sub(end.column)?..decl.end_byte())?
        .encode_utf16()
        .count() as u32;
    let mut matches = graph.nodes.iter().filter(|n| {
        n.kind == "component"
            && n.name == name
            && n.qualified_name == name
            && n.file_path == graph.path
            && (n.start_line, n.start_column, n.end_line, n.end_column)
                == (start.row as u32 + 1, start_col, end.row as u32 + 1, end_col)
    });
    let matched = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let mut parents = graph
        .edges
        .iter()
        .filter(|e| e.kind == "contains" && e.target == matched.id);
    let parent = &parents.next()?.source;
    (parents.next().is_none()
        && graph
            .nodes
            .iter()
            .any(|n| n.kind == "file" && n.id == *parent && n.file_path == graph.path))
    .then_some(matched.id.as_str())
}
fn owner<'a>(tag: Node<'_>, s: &str, ids: &Symbols<'a>, graph: &'a GraphFile) -> Option<&'a str> {
    let mut a = tag;
    let mut returned = false;
    while let Some(p) = a.parent() {
        if !returned
            && matches!(
                p.kind(),
                "call_expression"
                    | "new_expression"
                    | "assignment_expression"
                    | "variable_declarator"
                    | "array_pattern"
                    | "expression_statement"
                    | "statement_block"
                    | "unary_expression"
                    | "member_expression"
                    | "subscript_expression"
                    | "await_expression"
                    | "tagged_template"
                    | "template_substitution"
                    | "spread_element"
                    | "update_expression"
            )
        {
            return None;
        }
        if !returned {
            let discarded = match p.kind() {
                "sequence_expression" => kids(p).last() != Some(a),
                "ternary_expression" => p.child_by_field_name("condition") == Some(a),
                // In `X && Y` a JSX object on the left cannot be the render result.
                // For other operators do not infer a render path through evaluation.
                "binary_expression" => {
                    let op = p.child_by_field_name("operator").map(|v| text(v, s));
                    !(p.child_by_field_name("right") == Some(a)
                        && matches!(op, Some("&&" | "||" | "??")))
                }
                _ => false,
            };
            if discarded {
                return None;
            }
        }
        if p.kind() == "return_statement" {
            returned = true;
        }
        if fun(p.kind()) {
            if !returned
                && !(p.kind() == "arrow_function"
                    && p.child_by_field_name("body") == Some(a)
                    && a.kind() != "statement_block")
            {
                return None;
            }
            if let Some((id, _)) = p
                .child_by_field_name("name")
                .and_then(|v| find(ids, p, text(v, s)))
            {
                return Some(id);
            }
            let mut bound = p.parent()?;
            if bound.kind() == "arguments" && kids(bound).next() == Some(p) {
                let inner_args = bound;
                let call = bound.parent()?;
                bound = call.parent()?;
                if bound.kind() == "arguments" {
                    return nested_render_owner(p, inner_args, call, bound, s, graph);
                }
                if bound.kind() != "variable_declarator"
                    || bound.child_by_field_name("value") != Some(call)
                {
                    return None;
                }
                let name = bound.child_by_field_name("name")?;
                let (id, k) = find(ids, bound, text(name, s))?;
                return (k == "component").then_some(id);
            }
            if bound.kind() == "variable_declarator"
                && bound.child_by_field_name("value") == Some(p)
            {
                return find(ids, p, text(bound.child_by_field_name("name")?, s)).map(|d| d.0);
            }
            return None;
        }
        a = p
    }
    None
}
fn scope(n: Node<'_>, function_only: bool) -> Option<Node<'_>> {
    let mut p = n.parent();
    while let Some(a) = p {
        if fun(a.kind())
            || a.kind() == "program"
            || (!function_only
                && matches!(
                    a.kind(),
                    "statement_block" | "catch_clause" | "for_in_statement" | "for_statement"
                ))
        {
            return Some(a);
        }
        p = a.parent()
    }
    None
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, s: &str, m: &Module) {
        if !matches!(
            f.language.as_str(),
            "tsx" | "jsx" | "typescript" | "javascript"
        ) {
            return;
        }
        let mut ids = Symbols::new();
        for n in &f.nodes {
            if matches!(n.kind.as_str(), "component" | "function" | "method") {
                ids.entry((&n.name, n.start_line, n.end_line))
                    .or_default()
                    .push((&n.id, &n.kind));
            }
        }
        if ids.is_empty() {
            return;
        }
        let mut candidates = Vec::new();
        for n in f
            .nodes
            .iter()
            .filter(|n| n.kind == "component" && n.qualified_name == n.name && pascal(&n.name))
        {
            candidates.push((n.name.clone(), n.id.clone()));
        }
        if candidates.is_empty() && !(s.contains('<') || s.contains("null")) {
            return;
        }
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(s, None))
        else {
            return;
        };
        if tree.root_node().has_error() {
            return;
        }
        let root = tree.root_node();
        let mut stack = vec![root];
        let mut names = BTreeMap::<usize, BTreeSet<&str>>::new();
        let mut sites = vec![];
        let mut assignments = BTreeSet::new();
        while let Some(n) = stack.pop() {
            if fun(n.kind()) {
                if let Some(p) = n
                    .child_by_field_name("parameters")
                    .or_else(|| n.child_by_field_name("parameter"))
                {
                    pattern(p, s, names.entry(n.id()).or_default())
                }
                let mut dec = n;
                let mut name = n.child_by_field_name("name");
                if let Some(var) = n.parent().filter(|p| {
                    p.kind() == "variable_declarator" && p.child_by_field_name("value") == Some(n)
                }) {
                    dec = var.parent().unwrap_or(var);
                    name = var.child_by_field_name("name");
                }
                if dec.parent().is_some_and(|p| p.kind() == "export_statement") {
                    dec = dec.parent().unwrap();
                }
                if dec.parent() == Some(root) && renders(n) {
                    if let Some(name) = name.map(|v| text(v, s)).filter(|n| pascal(n)) {
                        if let Some((id, "function")) = find(&ids, n, name) {
                            candidates.push((name.into(), id.into()))
                        }
                    }
                }
            }
            match n.kind() {
                "catch_clause" => {
                    if let Some(v) = n.child_by_field_name("parameter") {
                        pattern(v, s, names.entry(n.id()).or_default())
                    }
                }
                "function_declaration" | "class_declaration" | "variable_declarator" => {
                    let hoisted = n
                        .parent()
                        .is_some_and(|p| p.kind() == "variable_declaration");
                    if let Some(ctx) = scope(n, hoisted).filter(|ctx| *ctx != root) {
                        if let Some(v) = n.child_by_field_name("name") {
                            pattern(v, s, names.entry(ctx.id()).or_default())
                        }
                    }
                }
                "assignment_expression"
                | "augmented_assignment_expression"
                | "update_expression" => {
                    if let Some(v) = n
                        .child_by_field_name("left")
                        .or_else(|| n.child_by_field_name("argument"))
                    {
                        pattern(v, s, &mut assignments);
                    }
                }
                "jsx_opening_element" | "jsx_self_closing_element" => {
                    if let Some(tag) = n
                        .child_by_field_name("name")
                        .filter(|v| matches!(v.kind(), "identifier" | "member_expression"))
                    {
                        let word = text(tag, s);
                        let (head, leaf) = word.split_once('.').unwrap_or((word, word));
                        if pascal(leaf)
                            && crate::resolution::ident(leaf)
                            && (head == leaf || m.binding(word, true).is_some())
                        {
                            if let Some(from) = owner(n, s, &ids, f) {
                                let off = tag.start_byte();
                                let q = tag.start_position();
                                let col = s[off - q.column..off].encode_utf16().count() as u32;
                                sites.push((
                                    tag,
                                    head,
                                    Reference {
                                        from_node_id: from.into(),
                                        reference_name: word.into(),
                                        reference_kind: "references".into(),
                                        line: q.row as u32 + 1,
                                        column: col,
                                        ..Default::default()
                                    },
                                ))
                            }
                        }
                    }
                }
                _ => (),
            }
            stack.extend(kids(n))
        }
        for (name, id) in candidates {
            if !assignments.contains(name.as_str()) {
                self.defs
                    .entry((f.path.clone(), name))
                    .or_default()
                    .push(id);
            }
        }
        for (tag, head, r) in sites {
            let mut p = Some(tag);
            let mut veto = assignments.contains(head);
            while let Some(v) = p {
                if names.get(&v.id()).is_some_and(|all| all.contains(head)) {
                    veto = true;
                    break;
                }
                p = v.parent()
            }
            if !veto {
                self.sites.entry(f.path.clone()).or_default().push(r)
            }
        }
    }
    pub fn apply(
        self,
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (p, sites) in self.sites {
            if covered.contains(p.as_str()) {
                continue;
            }
            let Some(m) = modules.0.get(&p) else { continue };
            let mut seen = BTreeSet::new();
            for r in sites {
                let key = if m.has_import(&r.reference_name) {
                    modules.target(paths, &p, &r, true)
                } else {
                    Some((p.clone(), r.reference_name.clone()))
                };
                let Some((path, name)) = key else { continue };
                if covered.contains(path.as_str()) {
                    continue;
                }
                let Some([id]) = self.defs.get(&(path, name)).map(Vec::as_slice) else {
                    continue;
                };
                if &r.from_node_id == id
                    || !seen.insert((r.from_node_id.clone(), id.clone(), r.line, r.column))
                {
                    continue;
                }
                out.entry(p.clone()).or_default().push(Edge{source:r.from_node_id,target:id.clone(),kind:"references".into(),line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),
 metadata:serde_json::json!({"synthesizedBy":"jsx-render","basis":"jsx-render","runtimeVerified":false})});
            }
        }
        out
    }
}
