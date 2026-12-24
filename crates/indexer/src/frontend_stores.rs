//! Frontend stores: resolve only statically witnessed owner objects and package imports.
//! MIT, adapted from the RTK Query and Vuex cases of SpannerCG's callback synthesizer.
mod rtk;
mod vuex;
mod zustand;
use super::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{Edge, GraphFile, Node as Symbol, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn txt<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn ident<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    matches!(
        n.kind(),
        "identifier"
            | "property_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
    )
    .then(|| txt(n, src))
}
fn prop<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    n.child_by_field_name("key")
        .or_else(|| n.child_by_field_name("name"))
        .and_then(|k| ident(k, src))
        .or_else(|| ident(n, src))
}
fn field<'s>(n: Node<'_>, key: &str, s: &'s str) -> Option<&'s str> {
    Some(txt(n.child_by_field_name(key)?, s))
}
fn point(n: Node<'_>, src: &str, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        src[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn contains(node: Node<'_>, src: &str, sym: &Symbol) -> bool {
    let start = (sym.start_line, sym.start_column);
    let end = (sym.end_line, sym.end_column);
    point(node, src, false) <= start && end <= point(node, src, true)
}
fn callable(n: Node<'_>) -> bool {
    matches!(
        n.kind(),
        "method_definition" | "function_expression" | "arrow_function" | "function_declaration"
    )
}
fn string<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let s = txt(n, src);
    let rest = s
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| s.strip_prefix('"')?.strip_suffix('"'))?;
    (!rest.contains(['\\', '\0'])).then_some(rest)
}
fn object_member<'t>(obj: Node<'t>, key: &str, src: &str) -> Option<Node<'t>> {
    if obj.kind() != "object" || kids(obj).any(|p| prop(p, src).is_none()) {
        return None;
    }
    let mut found = kids(obj).filter(|p| prop(*p, src) == Some(key));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}
fn ret_object(mut fun: Node<'_>) -> Option<Node<'_>> {
    let mut body = fun.child_by_field_name("body")?;
    if body.kind() == "statement_block" {
        let mut stack: Vec<_> = kids(body).collect();
        let mut result = None;
        while let Some(n) = stack.pop() {
            if n.kind() == "return_statement" {
                if result.is_some() || n.parent() != Some(body) {
                    return None;
                }
                result = n.named_child(0)
            } else if !callable(n) {
                stack.extend(kids(n))
            }
        }
        body = result?;
    }
    fun = body;
    while fun.kind() == "parenthesized_expression" {
        fun = fun.named_child(0)?
    }
    (fun.kind() == "object").then_some(fun)
}
fn consts(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    kids(root)
        .flat_map(|i| {
            if i.kind() == "export_statement" {
                i.child_by_field_name("declaration")
            } else {
                Some(i)
            }
        })
        .filter(|n| {
            n.kind() == "lexical_declaration" && n.child(0).is_some_and(|c| c.kind() == "const")
        })
        .flat_map(kids)
        .filter(|n| n.kind() == "variable_declarator")
}
fn origin(module: &Module, spelling: &str, package: &str, name: &str) -> bool {
    module
        .binding(spelling, true)
        .is_some_and(|b| b.module == package && b.name == name)
}
fn unique_symbol<'a>(
    f: &'a GraphFile,
    name: &str,
    span: Node<'_>,
    src: &str,
) -> Option<&'a Symbol> {
    let mut found = f.nodes.iter().filter(|n| {
        matches!(n.kind.as_str(), "function" | "method") && n.name == name && contains(span, src, n)
    });
    let n = found.next()?;
    found.next().is_none().then_some(n)
}
fn edge(from: &str, to: &str, pass: &str, via: &str, path: &str, line: u32) -> Edge {
    let at = format!("{path}:{line}");
    Edge {
        source: from.into(),
        target: to.into(),
        kind: "calls".into(),
        line: Some(line),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"synthesizedBy":pass,"via":via,"registeredAt":at,"dispatchAt":at}),
        ..Default::default()
    }
}
#[derive(Default)]
pub(crate) struct Bridge {
    rtk: BTreeMap<String, Vec<Edge>>,
    hooks: BTreeMap<String, rtk::Hooks>,
    hook_calls: BTreeMap<String, Vec<rtk::Consumer>>,
    vuex: vuex::State,
    zustand: zustand::State,
}
impl Bridge {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str, esm: &Module) {
        if !matches!(
            f.language.as_str(),
            "typescript" | "javascript" | "tsx" | "jsx"
        ) {
            return;
        }
        let rtk = src.contains("@reduxjs/toolkit");
        let hook_calls = rtk::has_consumer(f, esm);
        let vuex = ["vuex", "namespaced", "dispatch", "commit"]
            .iter()
            .any(|k| src.contains(k));
        let zustand = zustand::State::relevant(src, esm);
        if !rtk && !vuex && !hook_calls && !zustand {
            return;
        }
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(src, None))
            .filter(|t| !t.root_node().has_error())
        else {
            if zustand {
                self.zustand.opaque_file(f, esm);
            }
            return;
        };
        if rtk {
            let (rows, hooks) = rtk::edges(f, src, esm, tree.root_node());
            if !hooks.is_empty() {
                self.hooks.insert(f.path.clone(), hooks);
            }
            if !rows.is_empty() {
                self.rtk.insert(f.path.clone(), rows);
            }
        }
        if hook_calls {
            let calls = rtk::consumers(f, src, esm, tree.root_node());
            if !calls.is_empty() {
                self.hook_calls.insert(f.path.clone(), calls);
            }
        }
        if vuex {
            self.vuex.scan(f, src, esm, tree.root_node())
        }
        if zustand {
            self.zustand.scan(f, src, tree.root_node(), esm);
        }
    }
    pub(crate) fn managed_zustand(
        &self,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, BTreeSet<usize>> {
        self.zustand.managed(modules, paths)
    }
    pub(crate) fn zustand_scopes(
        &mut self,
        dir: &cap_std::fs::Dir,
    ) -> anyhow::Result<BTreeMap<String, String>> {
        self.zustand.project_scopes(dir)
    }
    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut result = self.vuex.apply(covered, modules, paths);
        for (f, edges) in self.zustand.apply(covered, modules, paths) {
            result.entry(f).or_default().extend(edges);
        }
        for (f, rows) in self.rtk {
            if !covered.contains(f.as_str()) {
                result.entry(f).or_default().extend(rows)
            }
        }
        let known: BTreeSet<_> = files.iter().map(|f| f.path.as_str()).collect();
        for (f, calls) in self.hook_calls {
            if covered.contains(f.as_str()) {
                continue;
            }
            for call in calls {
                if let Some(e) = call.link(&f, &self.hooks, &known, covered, paths) {
                    result.entry(f.clone()).or_default().push(e);
                }
            }
        }
        result
    }
}
