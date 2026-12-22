//! Redux Toolkit dispatch: follow only an imported createAsyncThunk, its actual
//! second callback argument, and calls to other source-verified thunk constants.
use crate::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
type Key = (String, String);
#[derive(Default)]
pub(crate) struct Bridge {
    thunks: BTreeMap<Key, Vec<String>>,
    uses: Vec<Site>,
}
struct Site {
    from: String,
    id: String,
    name: String,
    imported: bool,
    line: u32,
    col: u32,
}
fn ch(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn ident<'s>(n: Node, src: &'s str) -> Option<&'s str> {
    (matches!(
        n.kind(),
        "identifier" | "shorthand_property_identifier_pattern" | "property_identifier"
    ) && crate::resolution::ident(text(n, src)))
    .then(|| text(n, src))
}
fn field<'a>(n: Node<'a>, f: &str) -> Option<Node<'a>> {
    n.child_by_field_name(f)
}
fn simple(n: Node, src: &str) -> Option<String> {
    if let Some(s) = ident(n, src) {
        return Some(s.to_owned());
    }
    if n.kind() != "member_expression" {
        return None;
    }
    Some(format!(
        "{}.{}",
        ident(field(n, "object")?, src)?,
        ident(field(n, "property")?, src)?
    ))
}
fn params(n: Node<'_>) -> Vec<Node<'_>> {
    field(n, "parameters")
        .map(|p| ch(p).map(|p| field(p, "pattern").unwrap_or(p)).collect())
        .unwrap_or_default()
}
fn bind_dispatch(p: Node, src: &str) -> Option<String> {
    if let Some(name) = ident(p, src) {
        return Some(format!("{name}.dispatch"));
    }
    if p.kind() != "object_pattern" {
        return None;
    }
    let mut matches = Vec::new();
    for prop in ch(p) {
        if prop.kind() == "shorthand_property_identifier_pattern" && text(prop, src) == "dispatch" {
            matches.push("dispatch".to_owned());
        } else if prop.kind() == "pair_pattern"
            && field(prop, "key").is_some_and(|k| text(k, src) == "dispatch")
        {
            matches.push(ident(field(prop, "value")?, src)?.to_owned());
        }
    }
    if let [v] = matches.as_slice() {
        Some(v.clone())
    } else {
        None
    }
}
fn body_sites(n: Node, mut f: impl FnMut(Node)) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "class"
                | "class_declaration"
                | "function_declaration"
                | "function_expression"
                | "arrow_function"
                | "method_definition"
        ) {
            if let Some(name) = field(n, "name") {
                f(name)
            }
            continue;
        }
        f(n);
        stack.extend(ch(n));
    }
}
fn pattern_names(n: Node, src: &str, into: &mut BTreeSet<String>) {
    match n.kind() {
        "identifier" | "shorthand_property_identifier_pattern" => {
            into.insert(text(n, src).into());
        }
        "pair_pattern" => {
            if let Some(v) = field(n, "value") {
                pattern_names(v, src, into)
            }
        }
        "object_pattern" | "array_pattern" | "rest_pattern" => {
            for c in ch(n) {
                pattern_names(c, src, into)
            }
        }
        "assignment_pattern" => {
            if let Some(l) = field(n, "left") {
                pattern_names(l, src, into)
            }
        }
        _ => (),
    }
}
impl Bridge {
    pub(crate) fn scan(&mut self, file: &GraphFile, src: &str, module: &Module) {
        if !matches!(
            file.language.as_str(),
            "typescript" | "tsx" | "javascript" | "jsx"
        ) || !src.contains("@reduxjs/toolkit")
        {
            return;
        }
        let Some(g) = cg_kernel::grammar_for(&file.language) else {
            return;
        };
        let mut parser = Parser::new();
        if parser.set_language(&g).is_err() {
            return;
        }
        let Some(tree) = parser.parse(src, None) else {
            return;
        };
        for top in ch(tree.root_node()) {
            let decl = if top.kind() == "export_statement" {
                let Some(d) = field(top, "declaration") else {
                    continue;
                };
                d
            } else {
                top
            };
            if decl.kind() != "lexical_declaration"
                || !(0..decl.child_count())
                    .filter_map(|i| decl.child(i))
                    .any(|n| n.kind() == "const")
            {
                continue;
            }
            for v in ch(decl).filter(|n| n.kind() == "variable_declarator") {
                let Some((ident_node, call)) = field(v, "name").zip(field(v, "value")) else {
                    continue;
                };
                let Some(name) = ident(ident_node, src) else {
                    continue;
                };
                if call.kind() != "call_expression" {
                    continue;
                }
                let Some(factory) = field(call, "function")
                    .and_then(|n| simple(n, src))
                    .and_then(|s| module.binding(&s, true))
                else {
                    continue;
                };
                if factory.module != "@reduxjs/toolkit"
                    || factory.name != "createAsyncThunk"
                    || factory.type_only
                {
                    continue;
                }
                let Some(args) = field(call, "arguments") else {
                    continue;
                };
                let values = ch(args).collect::<Vec<_>>();
                let [prefix, cb, ..] = values.as_slice() else {
                    continue;
                };
                if prefix.kind() != "string"
                    || !matches!(cb.kind(), "arrow_function" | "function_expression")
                {
                    continue;
                }
                let at = ident_node.start_position().row as u32 + 1;
                let mut nodes = file.nodes.iter().filter(|n| {
                    n.kind == "constant" && n.name == name && n.start_line <= at && n.end_line >= at
                });
                let Some(node) = nodes.next() else { continue };
                if nodes.next().is_some() {
                    continue;
                }
                self.thunks
                    .entry((file.path.clone(), name.into()))
                    .or_default()
                    .push(node.id.clone());
                let ps = params(*cb);
                let Some(dispatch) = ps.get(1).and_then(|p| bind_dispatch(*p, src)) else {
                    continue;
                };
                let base = dispatch.split('.').next().unwrap();
                let Some(body) = field(*cb, "body") else {
                    continue;
                };
                let mut shadow = BTreeSet::new();
                for p in &ps {
                    pattern_names(*p, src, &mut shadow)
                }
                let mut locals = BTreeSet::new();
                body_sites(body, |local| match local.kind() {
                    "variable_declarator" => {
                        if let Some(p) = field(local, "name") {
                            pattern_names(p, src, &mut locals)
                        }
                    }
                    "catch_clause" => {
                        if let Some(p) = field(local, "parameter") {
                            pattern_names(p, src, &mut locals)
                        }
                    }
                    "identifier"
                        if local.parent().is_some_and(|p| {
                            matches!(p.kind(), "function_declaration" | "class_declaration")
                                && field(p, "name") == Some(local)
                        }) =>
                    {
                        locals.insert(text(local, src).into());
                    }
                    "assignment_expression"
                    | "augmented_assignment_expression"
                    | "update_expression" => {
                        if let Some(p) = field(local, "left").or_else(|| field(local, "argument")) {
                            if let Some(s) = simple(p, src) {
                                locals.insert(s);
                            }
                        }
                    }
                    _ => (),
                });
                if locals.contains(base) || locals.contains(&dispatch) {
                    continue;
                }
                shadow.extend(locals);
                let file_path = &file.path;
                body_sites(body, |site| {
                    if site.kind() != "call_expression"
                        || field(site, "function")
                            .and_then(|n| simple(n, src))
                            .as_deref()
                            != Some(&dispatch)
                    {
                        return;
                    }
                    let Some(args) = field(site, "arguments") else {
                        return;
                    };
                    let mut it = ch(args);
                    let Some(inner) = it.next().filter(|n| n.kind() == "call_expression") else {
                        return;
                    };
                    if it.next().is_some() {
                        return;
                    }
                    let Some(callee) = field(inner, "function").and_then(|n| simple(n, src)) else {
                        return;
                    };
                    let head = callee.split('.').next().unwrap();
                    if shadow.contains(head) {
                        return;
                    }
                    let imported = module.binding(&callee, true).is_some();
                    if !imported && callee.contains('.') {
                        return;
                    }
                    let pos = site.start_position();
                    let col = src[..site.start_byte()]
                        .rsplit('\n')
                        .next()
                        .unwrap_or("")
                        .encode_utf16()
                        .count() as u32;
                    self.uses.push(Site {
                        from: file_path.clone(),
                        id: node.id.clone(),
                        name: callee,
                        imported,
                        line: pos.row as u32 + 1,
                        col,
                    });
                });
            }
        }
    }
    pub(crate) fn apply(
        self,
        covered: &BTreeSet<&str>,
        es: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for s in self.uses {
            if covered.contains(s.from.as_str()) {
                continue;
            }
            let k = if s.imported {
                let site = Reference {
                    reference_name: s.name.clone(),
                    line: s.line,
                    column: s.col,
                    ..Default::default()
                };
                let Some(k) = es.target(paths, &s.from, &site, true) else {
                    continue;
                };
                k
            } else {
                (s.from.clone(), s.name.clone())
            };
            if covered.contains(k.0.as_str()) {
                continue;
            }
            let Some([to]) = self.thunks.get(&k).map(Vec::as_slice) else {
                continue;
            };
            if *to == s.id || !seen.insert((s.id.clone(), to.clone(), s.line, s.col)) {
                continue;
            }
            out.entry(s.from.clone()).or_default().push(Edge{source:s.id,target:to.clone(),kind:"calls".into(),line:Some(s.line),column:Some(s.col),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"redux-thunk","via":s.name,"registeredAt":format!("{}:{}",s.from,s.line),"dispatchAt":format!("{}:{}",s.from,s.line)})});
        }
        out
    }
}
