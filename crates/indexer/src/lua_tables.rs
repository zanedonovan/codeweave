//! Same-file Lua/Luau table members are not global function names. Bind only
//! syntactically static paths on a module-local literal table; obvious writes,
//! duplicate methods and shadowing make the reference unresolved.
mod constructed;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn static_name(s: &str) -> Option<Vec<&str>> {
    let v = s.split(['.', ':']).collect::<Vec<_>>();
    v.iter().all(|n| super::resolution::ident(n)).then_some(v)
}
fn local_table(assign: Node<'_>) -> bool {
    assign.parent().is_some_and(|p| {
        p.kind() == "variable_declaration" && p.parent().is_some_and(|g| g.kind() == "chunk")
    }) && children(assign)
        .find(|n| n.kind() == "expression_list")
        .is_some_and(|expr| {
            expr.named_child_count() == 1
                && expr
                    .named_child(0)
                    .is_some_and(|init| init.kind() == "table_constructor")
        })
}
fn prefixes(path: &[&str], excludes: &BTreeSet<String>) -> bool {
    (1..=path.len()).any(|i| excludes.contains(&path[..i].join(".")))
}
pub fn edges(file: &GraphFile, src: &str) -> Vec<Edge> {
    if !matches!(file.language.as_str(), "lua" | "luau")
        || !file
            .references
            .iter()
            .any(|r| r.reference_kind == "calls" && r.reference_name.contains(['.', ':']))
    {
        return vec![];
    }
    let mut p = Parser::new();
    let Some(tree) = cg_kernel::grammar_for(&file.language)
        .and_then(|g| p.set_language(&g).ok())
        .and_then(|_| p.parse(src, None))
    else {
        return vec![];
    };
    let mut roots = BTreeMap::<&str, Vec<usize>>::new();
    let mut excluded = BTreeSet::<String>::new();
    let mut definitions = BTreeMap::<String, Vec<(usize, &str)>>::new();
    let mut def_nodes = BTreeMap::<(&str, u32), Vec<&str>>::new();
    for n in file.nodes.iter().filter(|n| n.kind == "method") {
        def_nodes
            .entry((&n.qualified_name, n.start_line))
            .or_default()
            .push(&n.id);
    }
    let mut stack = vec![tree.root_node()];
    while let Some(n) = stack.pop() {
        stack.extend(children(n));
        match n.kind() {
            "assignment_statement" => {
                // A plain assignment can leak a mutable table to another name.
                // Veto that path rather than pretending to perform alias analysis.
                if let Some(rhs) = children(n).find(|c| c.kind() == "expression_list") {
                    for v in children(rhs) {
                        if let Some(path) = static_name(&src[v.byte_range()]) {
                            excluded.insert(path.join("."));
                        }
                    }
                }
            }
            "variable_list" => {
                let single = n.named_child_count() == 1;
                let is_literal = single
                    && n.parent()
                        .is_some_and(|a| a.kind() == "assignment_statement" && local_table(a));
                for var in children(n) {
                    let s = &src[var.byte_range()];
                    if is_literal && var.kind() == "identifier" {
                        roots.entry(s).or_default().push(var.end_byte());
                    } else if let Some(path) = static_name(s) {
                        excluded.insert(path.join("."));
                    } else if let Some((head, _)) = s.split_once('[') {
                        if let Some(path) = static_name(head) {
                            excluded.insert(path.join("."));
                        }
                    }
                }
            }
            "parameters" | "for_numeric_clause" => {
                let mut ids = if n.kind() == "parameters" {
                    children(n).collect::<Vec<_>>()
                } else {
                    n.child_by_field_name("name").into_iter().collect()
                };
                while let Some(name) = ids.pop() {
                    if name.kind() == "identifier" {
                        excluded.insert(src[name.byte_range()].into());
                    }
                    // Luau wraps each parameter (possibly with a type annotation).
                    else if name.kind() == "parameter" {
                        if let Some(v) = name.named_child(0) {
                            ids.push(v)
                        }
                    }
                }
            }
            "function_declaration" => {
                let Some(name) = n.child_by_field_name("name") else {
                    continue;
                };
                let Some(path) = static_name(&src[name.byte_range()]) else {
                    continue;
                };
                let key = path.join(".");
                if path.len() < 2 || !n.parent().is_some_and(|p| p.kind() == "chunk") {
                    excluded.insert(key);
                    continue;
                }
                let (leaf, parent) = path.split_last().unwrap();
                let q = format!("{}::{leaf}", parent.join("."));
                if let Some([id]) = def_nodes
                    .get(&(q.as_str(), n.start_position().row as u32 + 1))
                    .map(Vec::as_slice)
                {
                    definitions
                        .entry(key)
                        .or_default()
                        .push((name.end_byte(), id));
                }
            }
            // rawset(M, dynamicKey, value) can replace any member.
            "function_call"
                if n.child_by_field_name("name")
                    .is_some_and(|s| &src[s.byte_range()] == "rawset") =>
            {
                if let Some(arg) = n
                    .child_by_field_name("arguments")
                    .and_then(|a| children(a).next())
                {
                    if let Some(path) = static_name(&src[arg.byte_range()]) {
                        excluded.insert(path.join("."));
                    }
                }
            }
            _ => (),
        }
    }
    let mut out = vec![];
    for (i, pos) in crate::lexical::reference_positions(src, file.references.iter().enumerate()) {
        let r = &file.references[i];
        if r.reference_kind != "calls" {
            continue;
        }
        let Some(path) = static_name(&r.reference_name) else {
            continue;
        };
        if path.len() < 2 || prefixes(&path, &excluded) {
            continue;
        }
        let Some([created]) = roots.get(path[0]).map(Vec::as_slice) else {
            continue;
        };
        let Some([(declared, id)]) = definitions.get(&path.join(".")).map(Vec::as_slice) else {
            continue;
        };
        if created >= declared || declared > &pos {
            continue;
        }
        out.push(Edge {
            source: r.from_node_id.clone(),
            target: id.to_string(),
            kind: "calls".into(),
            line: Some(r.line),
            column: Some(r.column),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":"module-table-member"}),
            ..Default::default()
        });
    }
    out.extend(constructed::edges(file, src, tree.root_node()));
    out
}
