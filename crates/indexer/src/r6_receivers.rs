//! Closed source-local R6 generator and instance navigation. This is not a
//! simulation of an R environment or a claim that arbitrary R code was loaded.
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

const MAX_SOURCE: usize = 262_144;
const MAX_NODES: usize = 32_768;
const MAX_REPO_NAMES: usize = 65_536;
const MAX_MEMBERS: usize = 32;

fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'t>(n: Node<'t>, name: &str) -> Option<Node<'t>> {
    n.child_by_field_name(name)
}
fn plain_name(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 128
        && (b[0].is_ascii_alphabetic()
            || (b[0] == b'.' && b.get(1).is_none_or(|x| !x.is_ascii_digit())))
        && b.iter()
            .all(|x| x.is_ascii_alphanumeric() || matches!(*x, b'.' | b'_'))
        && !matches!(s, "." | ".." | "...")
}
fn identifier<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    let s = text(n, src);
    (n.kind() == "identifier" && plain_name(s)).then_some(s)
}
fn op<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    Some(text(field(n, "operator")?, src))
}
fn assign<'t, 's>(n: Node<'t>, src: &'s str) -> Option<(&'s str, Node<'t>)> {
    (n.kind() == "binary_operator" && op(n, src)? == "<-")
        .then_some((identifier(field(n, "lhs")?, src)?, field(n, "rhs")?))
}
fn qualified(n: Node<'_>, package: &str, name: &str, src: &str) -> bool {
    n.kind() == "namespace_operator"
        && op(n, src) == Some("::")
        && field(n, "lhs").and_then(|v| identifier(v, src)) == Some(package)
        && field(n, "rhs").and_then(|v| identifier(v, src)) == Some(name)
}

/// A real positional/named argument list, with exact comma boundaries. Empty
/// slots in a syntactically valid R call are not a niladic constructor.
fn args(n: Node<'_>) -> Option<Vec<Node<'_>>> {
    if n.kind() != "call" {
        return None;
    }
    let list = field(n, "arguments")?;
    let mut iter = kids(list).peekable();
    let mut out = vec![];
    while let Some(a) = iter.next() {
        if out.len() == MAX_MEMBERS || a.kind() != "argument" || field(a, "value").is_none() {
            return None;
        }
        out.push(a);
        match iter.next() {
            None => return Some(out),
            Some(comma) if comma.kind() == "comma" && iter.peek().is_some() => {}
            _ => return None,
        }
    }
    Some(out)
}
fn argument<'t>(a: Node<'t>, key: Option<&str>, src: &str) -> Option<Node<'t>> {
    match (key, field(a, "name")) {
        (None, None) => field(a, "value"),
        (Some(k), Some(n)) if identifier(n, src) == Some(k) => field(a, "value"),
        _ => None,
    }
}
fn class_literal<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    let v = field(n, "content")?;
    let raw = text(n, src);
    let value = text(v, src);
    let first = *raw.as_bytes().first()?;
    (n.kind() == "string"
        && v.kind() == "string_content"
        && kids(n).count() == 1
        && matches!(first, b'\'' | b'"')
        && raw.as_bytes().last() == Some(&first)
        && raw.get(1..raw.len().checked_sub(1)?) == Some(value)
        && plain_name(value))
    .then_some(value)
}
fn function_body(n: Node<'_>) -> Option<Node<'_>> {
    if n.kind() != "function_definition"
        || n.child(0)?.kind() != "function"
        || kids(field(n, "parameters")?).next().is_some()
    {
        return None;
    }
    field(n, "body")
}
fn literal_body(n: Node<'_>) -> bool {
    fn atom(v: Node<'_>) -> bool {
        matches!(
            v.kind(),
            "float" | "integer" | "complex" | "string" | "true" | "false" | "null" | "na"
        )
    }
    if atom(n) {
        return true;
    }
    if n.kind() != "braced_expression" {
        return false;
    }
    let mut values = kids(n);
    match values.next() {
        None => true,
        Some(v) => atom(v) && values.next().is_none(),
    }
}
fn member_call<'s>(n: Node<'_>, src: &'s str) -> Option<(&'s str, &'s str, &'s str)> {
    if !args(n)?.is_empty() {
        return None;
    }
    let fun = field(n, "function")?;
    if fun.kind() != "extract_operator" || op(fun, src)? != "$" {
        return None;
    }
    Some((
        identifier(field(fun, "lhs")?, src)?,
        identifier(field(fun, "rhs")?, src)?,
        text(fun, src),
    ))
}

struct Generator<'s> {
    display: &'s str,
    at: usize,
    methods: BTreeMap<&'s str, usize>,
    base_list: bool,
}
fn generator<'s>(n: Node<'_>, src: &'s str) -> Option<Generator<'s>> {
    let factory = field(n, "function")?;
    if !qualified(factory, "R6", "R6Class", src) {
        return None;
    }
    let arguments = args(n)?;
    let [class, public] = arguments.as_slice() else {
        return None;
    };
    let display = class_literal(argument(*class, None, src)?, src)?;
    let list = argument(*public, Some("public"), src)?;
    let list_name = field(list, "function")?;
    let base_list = qualified(list_name, "base", "list", src);
    if !base_list && identifier(list_name, src) != Some("list") {
        return None;
    }
    let mut methods = BTreeMap::new();
    for a in args(list)? {
        let name = identifier(field(a, "name")?, src)?;
        if matches!(
            name,
            "initialize" | "finalize" | "clone" | "new" | "self" | "private" | "super"
        ) || !literal_body(function_body(argument(a, Some(name), src)?)?)
            || methods.insert(name, a.start_byte()).is_some()
        {
            return None;
        }
    }
    Some(Generator {
        display,
        at: n.start_byte(),
        methods,
        base_list,
    })
}
struct Site<'s> {
    caller: &'s str,
    caller_at: usize,
    local: &'s str,
    generator: &'s str,
    class: &'s str,
    class_at: usize,
    member: &'s str,
    member_at: usize,
    construct_at: usize,
    construct_ref: &'s str,
    call_at: usize,
    call_ref: &'s str,
    base_list: bool,
}
fn site<'s>(
    caller: &'s str,
    caller_at: usize,
    body: Node,
    generators: &BTreeMap<&'s str, Generator<'s>>,
    src: &'s str,
) -> Option<Site<'s>> {
    if body.kind() != "braced_expression" {
        return None;
    }
    let mut statements = kids(body);
    let first = statements.next()?;
    let call = statements.next()?;
    if statements.next().is_some() {
        return None;
    }
    let (local, construct) = assign(first, src)?;
    let (ty, "new", construct_ref) = member_call(construct, src)? else {
        return None;
    };
    let g = generators.get(ty)?;
    let (receiver, member, call_ref) = member_call(call, src)?;
    if receiver != local || local == ty || local == caller {
        return None;
    }
    Some(Site {
        caller,
        caller_at,
        local,
        generator: ty,
        class: g.display,
        class_at: g.at,
        member,
        member_at: *g.methods.get(member)?,
        construct_at: construct.start_byte(),
        construct_ref,
        call_at: call.start_byte(),
        call_ref,
        base_list: g.base_list,
    })
}
fn source_sites<'s>(root: Node<'_>, src: &'s str) -> Option<Vec<Site<'s>>> {
    if root.kind() != "program" || root.has_error() || root.named_child_count() > 128 {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut displays = BTreeSet::new();
    let mut generators = BTreeMap::new();
    let mut sites = vec![];
    for statement in kids(root) {
        let (bound, value) = assign(statement, src)?;
        if matches!(bound, "list" | "R6Class") || !names.insert(bound) {
            return None;
        }
        if value.kind() == "call" {
            let g = generator(value, src)?;
            if !displays.insert(g.display) {
                return None;
            }
            generators.insert(bound, g);
        } else {
            let body = function_body(value)?;
            if literal_body(body) {
                continue;
            }
            sites.push(site(bound, statement.start_byte(), body, &generators, src)?);
        }
    }
    if sites.iter().any(|s| names.contains(s.local)) {
        return None;
    }
    Some(sites)
}

fn binding_target<'s>(mut n: Node<'_>, src: &'s str) -> Option<&'s str> {
    for _ in 0..32 {
        match n.kind() {
            "identifier" => return identifier(n, src),
            "extract_operator" => n = field(n, "lhs")?,
            "subset" | "subset2" => n = field(n, "function")?,
            _ => return None,
        }
    }
    None
}
fn mutation_name(s: &str) -> bool {
    matches!(
        s,
        "assign"
            | "assignInNamespace"
            | "delayedAssign"
            | "makeActiveBinding"
            | "unlockBinding"
            | "lockBinding"
            | "lockEnvironment"
            | "source"
            | "sys.source"
            | "load"
            | "attach"
            | "detach"
            | "eval"
            | "evalq"
            | "eval.parent"
            | "parse"
            | "do.call"
            | "get"
            | "mget"
            | "getExportedValue"
            | "getFromNamespace"
            | "rm"
            | "remove"
            | "library"
            | "require"
            | "globalenv"
            | ".GlobalEnv"
    )
}
/// A generator occurrence outside its declaration or direct $new call may be
/// an alias, mutation or escape (including passing it to another function).
/// Named labels and namespace/member spellings are not reads of that binding.
fn generator_escape(n: Node<'_>, src: &str) -> bool {
    let Some(parent) = n.parent() else {
        return true;
    };
    match parent.kind() {
        "binary_operator" if matches!(op(parent, src), Some("<-" | "<<-" | "=")) => {
            field(parent, "lhs") != Some(n)
        }
        "binary_operator" if matches!(op(parent, src), Some("->" | "->>")) => {
            field(parent, "rhs") != Some(n)
        }
        "argument" | "parameter" if field(parent, "name") == Some(n) => false,
        "for_statement" if field(parent, "variable") == Some(n) => false,
        "namespace_operator" => false,
        "extract_operator" if field(parent, "rhs") == Some(n) => false,
        "extract_operator"
            if field(parent, "lhs") == Some(n)
                && op(parent, src) == Some("$")
                && field(parent, "rhs").and_then(|v| identifier(v, src)) == Some("new") =>
        {
            !parent
                .parent()
                .is_some_and(|p| p.kind() == "call" && field(p, "function") == Some(parent))
        }
        _ => true,
    }
}
fn census(
    root: Node<'_>,
    src: &str,
    counts: &mut BTreeMap<String, u32>,
    escapes: &mut BTreeSet<String>,
) -> Option<()> {
    let mut cursor = root.walk();
    for _ in 0..MAX_NODES {
        let n = cursor.node();
        // Backticked identifiers can replace primitive operators or introduce
        // alternative spelling of the list/generator binding; even using one
        // is outside this closed authority profile.
        if n.kind() == "identifier"
            && (text(n, src).starts_with('`') || mutation_name(text(n, src)))
        {
            return None;
        }
        if let Some(name) = identifier(n, src).filter(|_| generator_escape(n, src)) {
            if escapes.len() == MAX_REPO_NAMES && !escapes.contains(name) {
                return None;
            }
            escapes.insert(name.into());
        }
        let target = match n.kind() {
            "binary_operator" => match op(n, src) {
                Some("<-" | "<<-" | "=") => Some(field(n, "lhs")?),
                Some("->" | "->>") => Some(field(n, "rhs")?),
                _ => None,
            },
            "for_statement" => Some(field(n, "variable")?),
            _ => None,
        };
        if let Some(t) = target {
            let name = binding_target(t, src)?;
            if counts.len() == MAX_REPO_NAMES && !counts.contains_key(name) {
                return None;
            }
            let count = counts.entry(name.into()).or_default();
            *count = count.saturating_add(1);
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return Some(());
            }
        }
    }
    None
}

#[derive(Default)]
pub(crate) struct Bridge {
    counts: BTreeMap<String, u32>,
    escapes: BTreeSet<String>,
    opaque: bool,
    proposed: BTreeMap<String, Vec<Proposed>>,
}
struct Proposed {
    edge: Edge,
    generator: String,
    caller: String,
    base_list: bool,
}
fn single<T>(v: &[T]) -> Option<&T> {
    if let [v] = v {
        Some(v)
    } else {
        None
    }
}
impl Bridge {
    pub fn scan(&mut self, g: &GraphFile, src: &str) {
        if g.language != "r" || self.opaque {
            return;
        }
        let tree = if src.len() <= MAX_SOURCE {
            let mut parser = Parser::new();
            cg_kernel::grammar_for("r")
                .and_then(|l| parser.set_language(&l).ok())
                .and_then(|_| parser.parse(src, None))
        } else {
            None
        };
        let Some(tree) = tree else {
            self.opaque = true;
            return;
        };
        let root = tree.root_node();
        if root.has_error() || census(root, src, &mut self.counts, &mut self.escapes).is_none() {
            self.opaque = true;
            return;
        }
        let Some(sites) = source_sites(root, src) else {
            return;
        };
        if sites.is_empty() {
            return;
        }
        let mut anchors = BTreeMap::<(usize, &str, &str), Vec<&cg_core::Node>>::new();
        let mut unique = BTreeMap::<&str, usize>::new();
        for n in &g.nodes {
            *unique.entry(&n.id).or_default() += 1;
        }
        for (i, off) in crate::lexical::positioned_offsets(
            src,
            g.nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (i, n.start_line, n.start_column)),
        ) {
            let n = &g.nodes[i];
            if n.file_path == g.path && n.language == "r" && unique.get(n.id.as_str()) == Some(&1) {
                anchors.entry((off, &n.kind, &n.name)).or_default().push(n);
            }
        }
        let roots: Vec<_> = g
            .nodes
            .iter()
            .filter(|n| {
                n.kind == "file"
                    && n.file_path == g.path
                    && n.language == "r"
                    && unique.get(n.id.as_str()) == Some(&1)
            })
            .collect();
        let Some(file_root) = single(&roots) else {
            return;
        };
        let contains = g
            .edges
            .iter()
            .filter(|e| e.kind == "contains")
            .map(|e| (e.source.as_str(), e.target.as_str()))
            .collect::<BTreeSet<_>>();
        let mut refs = BTreeMap::<(usize, &str), Vec<&Reference>>::new();
        for (i, off) in crate::lexical::reference_positions(
            src,
            g.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls"),
        ) {
            let r = &g.references[i];
            refs.entry((off, &r.reference_name)).or_default().push(r);
        }
        let mut proposals = vec![];
        for s in sites {
            let found = (|| {
                let caller = single(anchors.get(&(s.caller_at, "function", s.caller))?)?;
                let class = single(anchors.get(&(s.class_at, "class", s.class))?)?;
                let member = single(anchors.get(&(s.member_at, "method", s.member))?)?;
                let construct = single(refs.get(&(s.construct_at, s.construct_ref))?)?;
                let call = single(refs.get(&(s.call_at, s.call_ref))?)?;
                if caller.qualified_name != s.caller
                    || class.qualified_name != s.class
                    || member.qualified_name != format!("{}::{}", s.class, s.member)
                    || !contains.contains(&(file_root.id.as_str(), caller.id.as_str()))
                    || !contains.contains(&(file_root.id.as_str(), class.id.as_str()))
                    || !contains.contains(&(class.id.as_str(), member.id.as_str()))
                    || [construct, call].iter().any(|r| {
                        r.from_node_id != caller.id
                            || r.source_file_path.as_deref().is_some_and(|p| p != g.path)
                    })
                {
                    return None;
                }
                Some(Proposed {
                    edge: Edge {
                        source: caller.id.clone(),
                        target: member.id.clone(),
                        kind: "calls".into(),
                        line: Some(call.line),
                        column: Some(call.column),
                        provenance: "heuristic".into(),
                        metadata: serde_json::json!({"basis":"r6-local-public-member","language":"r","dispatch":"possible-virtual","runtimeVerified":false}),
                        ..Default::default()
                    },
                    generator: s.generator.into(),
                    caller: s.caller.into(),
                    base_list: s.base_list,
                })
            })();
            if let Some(e) = found {
                proposals.push(e);
            }
        }
        if !proposals.is_empty() {
            self.proposed
                .entry(g.path.clone())
                .or_default()
                .extend(proposals);
        }
    }
    pub fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        if self.opaque {
            return BTreeMap::new();
        }
        self.proposed
            .into_iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
            .filter_map(|(p, proposals)| {
                let edges = proposals
                    .into_iter()
                    .filter(|v| {
                        self.counts.get(&v.generator) == Some(&1)
                            && !self.escapes.contains(&v.generator)
                            && self.counts.get(&v.caller) == Some(&1)
                            && (v.base_list || !self.counts.contains_key("list"))
                    })
                    .map(|v| v.edge)
                    .collect::<Vec<_>>();
                (!edges.is_empty()).then_some((p, edges))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = "Logger <- R6::R6Class(\"Logger\", public = list(log = function() 1))\nuse <- function() { lg <- Logger$new(); lg$log() }\n";
    const OTHER: &str = "Other <- R6::R6Class(\"Other\", public = list(log = function() 2))\n";

    fn graph(path: &str, src: &str) -> GraphFile {
        cg_extract::extract(path, src, "r").unwrap()
    }
    fn edges(src: &str, others: &[&str], covered: &[&str]) -> Vec<Edge> {
        let f = graph("svc.R", src);
        let mut bridge = Bridge::default();
        bridge.scan(&f, src);
        for (i, s) in others.iter().enumerate() {
            let g = graph(&format!("other{i}.R"), s);
            bridge.scan(&g, s);
        }
        bridge
            .apply(&covered.iter().copied().collect())
            .remove("svc.R")
            .unwrap_or_default()
    }

    #[test]
    fn exact_r6_provider_constructor_and_method_anchors() {
        let raw = cg_extract::extract_raw("svc.R", SOURCE, "r").unwrap();
        assert!(raw
            .nodes
            .iter()
            .any(|n| n.kind == "class" && n.name == "Logger"));
        assert!(raw
            .nodes
            .iter()
            .any(|n| n.kind == "method" && n.qualified_name == "Logger::log"));
        assert!(raw
            .references
            .iter()
            .any(|r| r.reference_name == "Logger$new" && r.reference_kind == "calls"));
        assert!(raw
            .references
            .iter()
            .any(|r| r.reference_name == "lg$log" && r.reference_kind == "calls"));
        let src = format!("{OTHER}{SOURCE}");
        let g = graph("svc.R", &src);
        let actual = edges(&src, &[], &[]);
        let [e] = actual.as_slice() else {
            panic!("expected unique actual member: {actual:?}")
        };
        let target = g.nodes.iter().find(|n| n.id == e.target).unwrap();
        let caller = g.nodes.iter().find(|n| n.id == e.source).unwrap();
        assert_eq!(
            (
                caller.qualified_name.as_str(),
                target.qualified_name.as_str()
            ),
            ("use", "Logger::log")
        );
        assert_eq!(e.metadata["basis"], "r6-local-public-member");
        assert_eq!(e.metadata["runtimeVerified"], false);
        assert!(edges(&src, &[], &["svc.R"]).is_empty());

        // The generator binding and source class display string are different
        // identities; use actual declaration anchors, not a suffix join.
        let renamed = SOURCE
            .replace("Logger <-", "Alias <-")
            .replace("Logger$new()", "Alias$new()")
            .replace("\"Logger\"", "\"Display\"");
        let g = graph("svc.R", &renamed);
        let actual = edges(&renamed, &[], &[]);
        let [e] = actual.as_slice() else {
            panic!("generator alias")
        };
        assert_eq!(
            g.nodes
                .iter()
                .find(|n| n.id == e.target)
                .unwrap()
                .qualified_name,
            "Display::log"
        );

        let unicode = SOURCE
            .replace("function() 1))\n", "function() \"🧭\")); ")
            .replace('\n', "\r\n");
        let actual = edges(&unicode, &[], &[]);
        let [e] = actual.as_slice() else {
            panic!("UTF16")
        };
        let prefix = unicode.split_once("lg$log").unwrap().0;
        assert_eq!(e.line, Some(1));
        assert_eq!(e.column, Some(prefix.encode_utf16().count() as u32));
    }

    #[test]
    fn rejects_uncertified_r6_shapes_without_global_member_guesses() {
        for src in [
            SOURCE.replace("R6::R6Class","R6Class"),
            SOURCE.replace("R6::R6Class","Other::R6Class"),
            SOURCE.replace("R6::R6Class","R6:::R6Class"),
            SOURCE.replace("R6Class(\"Logger\"","R6Class(name=\"Logger\""),
            SOURCE.replace("\"Logger\"","display"),
            SOURCE.replace("\"Logger\"","\"has spaces\""),
            SOURCE.replace("public = list","private = list"),
            SOURCE.replace("public = list","active = list"),
            SOURCE.replace("public = list","inherit = Other, public = list"),
            SOURCE.replace("public = list","portable = FALSE, public = list"),
            SOURCE.replace("list(log", "list(initialize = function() 1, log"),
            SOURCE.replace("log = function() 1","log = 1"),
            SOURCE.replace("log = function() 1","log = function(x) 1"),
            SOURCE.replace("log = function() 1","log = function() 1, log = function() 2"),
            SOURCE.replace("log = function() 1","other = function() 1"),
            SOURCE.replace("Logger$new()","Logger$new(1)"),
            SOURCE.replace("lg$log()","lg$log(,)"),
            SOURCE.replace("lg$log()","lg$log(1)"),
            SOURCE.replace("lg$log()","lg[[\"log\"]]()"),
            SOURCE.replace("lg$log()","lg$missing()"),
            SOURCE.replace("lg <- Logger$new()","lg = Logger$new()"),
            SOURCE.replace("lg$log()","lg <- Other$new(); lg$log()"),
            SOURCE.replace("lg$log()","other$log()"),
            SOURCE.replace("use <- function()","use <- function(lg)"),
            format!("{SOURCE}Logger$set(\"public\", \"log\", function() 2, overwrite=TRUE)\n"),
            format!("list <- function(...) base::list(log=function() 2)\n{SOURCE}"),
            format!("R6Class <- function(...) base::list(new=function() base::list(log=function() 2))\n{}",SOURCE.replace("R6::R6Class","R6Class")),
            format!("{OTHER}{}",SOURCE.replace("\"Logger\"","\"Other\"")),
            format!("{SOURCE}Logger <- 1\n"),
        ] {
            assert!(edges(&src,&[],&[]).is_empty(),"{src}");
        }
    }

    #[test]
    fn whole_project_binding_and_escape_census_includes_compiler_owned_files() {
        for other in [
            "Logger <- 1\n",
            "1 -> Logger\n",
            "f <- function(){Logger <<- 1}\n",
            "for (Logger in 1:3) {}\n",
            "Logger$new <- function() 2\n",
            "Logger$set(\"public\", \"log\", function()2, overwrite=TRUE)\n",
            "alias <- Logger\nalias$set(\"public\",\"log\",function()2)\n",
            "capture(Logger)\n",
            "assignInNamespace(\"R6Class\", other,ns=\"R6\")\n",
            "f <- assign\nf(\"Logger\", 2)\n",
            "f <- function(){eval(parse(text=\"Logger <- 1\"))}\n",
            "`$` <- function(x,y) function() 2\n",
            "`<-` <- function(x,y) 1\n",
            "`list` <- function(...) base::list()\n",
            "list <- function(...) base::list()\n",
            "use <- function() 2\n",
        ] {
            assert!(edges(SOURCE, &[other], &[]).is_empty(), "{other}");
            assert!(
                edges(SOURCE, &[other], &["other0.R"]).is_empty(),
                "covered competitor: {other}"
            );
        }
        // Literal labels or namespaces sharing a spelling do not read the
        // same generator binding. Normal unrelated writes are not global vetoes.
        for other in [
            "x <- 2\n",
            "x[1] <- 2\n",
            "x <- other::Logger\n",
            "foo(Logger=123)\n",
            "x$Logger\n",
        ] {
            assert_eq!(edges(SOURCE, &[other], &[]).len(), 1, "{other}");
        }
        let qualified = SOURCE.replace("public = list", "public = base::list");
        assert_eq!(
            edges(&qualified, &["list <- function(...) base::list()\n"], &[]).len(),
            1
        );
    }

    #[test]
    fn source_budget_and_graph_evidence_fail_closed() {
        let g = graph("svc.R", SOURCE);
        for (path, src) in [
            ("bad.R", "x <-".to_string()),
            ("large.R", " ".repeat(MAX_SOURCE + 1)),
            ("nodes.R", "#\n".repeat(MAX_NODES + 1)),
        ] {
            let mut b = Bridge::default();
            b.scan(&g, SOURCE);
            let bad = GraphFile {
                path: path.into(),
                language: "r".into(),
                ..Default::default()
            };
            b.scan(&bad, &src);
            assert!(b.apply(&BTreeSet::new()).is_empty(), "{path}");
        }
        for variant in 0..5 {
            let mut bad = g.clone();
            let method = bad
                .nodes
                .iter()
                .find(|n| n.kind == "method" && n.name == "log")
                .unwrap()
                .clone();
            let r = bad
                .references
                .iter()
                .find(|r| r.reference_name == "lg$log")
                .unwrap()
                .clone();
            match variant {
                0 => bad.nodes.push(method),
                1 => bad
                    .edges
                    .retain(|e| e.target != method.id || e.kind != "contains"),
                2 => bad.references.push(r),
                3 => bad
                    .references
                    .iter_mut()
                    .filter(|x| x.reference_name == "Logger$new")
                    .for_each(|x| x.source_file_path = Some("wrong.R".into())),
                4 => bad
                    .references
                    .iter_mut()
                    .filter(|x| x.reference_name == "lg$log")
                    .for_each(|x| x.column += 1),
                _ => unreachable!(),
            }
            let mut b = Bridge::default();
            b.scan(&bad, SOURCE);
            assert!(b.apply(&BTreeSet::new()).is_empty(), "{variant}");
        }
    }

    #[test]
    fn literal_r6_bodies_and_exact_argument_boundaries() {
        // Native R syntax supports these literal bodies; member navigation
        // must still anchor the actual source declaration, never an evaluator.
        for body in [
            "1.5", "1i", "TRUE", "FALSE", "NULL", "NA", "'x'", "{}", "{1}",
        ] {
            let src = SOURCE.replace("function() 1", &format!("function() {body}"));
            assert_eq!(edges(&src, &[], &[]).len(), 1, "{body}");
        }
        for name in [".Display", "Display_2", "Display2"] {
            let src = SOURCE.replace("\"Logger\"", &format!("\"{name}\""));
            let actual = edges(&src, &[], &[]);
            let [e] = actual.as_slice() else {
                panic!("literal display {name}")
            };
            let g = graph("svc.R", &src);
            assert_eq!(
                g.nodes
                    .iter()
                    .find(|n| n.id == e.target)
                    .unwrap()
                    .qualified_name,
                format!("{name}::log")
            );
        }
        assert_eq!(
            edges(&SOURCE.replace("\"Logger\"", "'Logger'"), &[], &[]).len(),
            1
        );
        for src in [
            SOURCE.replace("function() 1", "function() {1;2}"),
            SOURCE.replace("function() 1", "function() {dynamic()}"),
            SOURCE.replace("function() 1", "function() dynamic()"),
            SOURCE.replace("\"Logger\"", "\"\""),
            SOURCE.replace("\"Logger\"", "\".2\""),
            SOURCE.replace("\"Logger\"", "\"..\""),
            SOURCE.replace("\"Logger\"", "\"Log\\u0067er\""),
            SOURCE.replace("list(log", "list(, log"),
            SOURCE.replace("function() 1))", "function() 1, ))"),
            SOURCE.replace(
                "function() 1",
                &format!(
                    "function() 1, {}",
                    (0..MAX_MEMBERS)
                        .map(|i| format!("m{i}=function()1"))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            ),
            SOURCE.replace("lg$log()", "(lg$log())"),
            SOURCE.replace("lg <- Logger$new()", "Logger <- Logger$new()"),
            SOURCE.replace("lg <- Logger$new()", "use <- Logger$new()"),
            format!("{SOURCE}lg <- function() 2\n"),
            format!(
                "{SOURCE}{}",
                (0..128)
                    .map(|i| format!("other{i} <- function() 1\n"))
                    .collect::<String>()
            ),
        ] {
            assert!(edges(&src, &[], &[]).is_empty(), "{src}");
        }
    }

    #[test]
    fn explicit_r_binding_replacement_and_census_limits() {
        for other in [
            "alias <- Logger$new\n",
            "alias <- Logger@new\n",
            "names(x) <- 'n'\n",
            "Logger[[1]] <- 1\n",
            "x <- 1 -> Logger\n",
            "f <- function(Logger) Logger\n",
        ] {
            assert!(edges(SOURCE, &[other], &[]).is_empty(), "{other}");
        }
        assert_eq!(
            edges(
                SOURCE,
                &["for (unrelated in 1:3) {}\n", "x[[1]][1] <- 2\n"],
                &[]
            )
            .len(),
            1
        );
        let parse = |s: &str| {
            let mut p = Parser::new();
            p.set_language(&cg_kernel::grammar_for("r").unwrap())
                .unwrap();
            p.parse(s, None).unwrap()
        };
        let mut counts = (0..MAX_REPO_NAMES)
            .map(|i| (format!("bound{i}"), 1))
            .collect::<BTreeMap<_, _>>();
        let mut escapes = BTreeSet::new();
        let known = "bound0 <- 1\n";
        assert!(census(parse(known).root_node(), known, &mut counts, &mut escapes).is_some());
        assert_eq!(counts["bound0"], 2);
        let new = "newBinding <- 1\n";
        assert!(census(parse(new).root_node(), new, &mut counts, &mut escapes).is_none());
        let mut escapes = (0..MAX_REPO_NAMES)
            .map(|i| format!("bound{i}"))
            .collect::<BTreeSet<_>>();
        let known = "bound0\n";
        assert!(census(
            parse(known).root_node(),
            known,
            &mut BTreeMap::new(),
            &mut escapes
        )
        .is_some());
        let new = "newEscape\n";
        assert!(census(
            parse(new).root_node(),
            new,
            &mut BTreeMap::new(),
            &mut escapes
        )
        .is_none());
        let deep = format!("x{} <- 1\n", "[1]".repeat(33));
        assert!(census(
            parse(&deep).root_node(),
            &deep,
            &mut BTreeMap::new(),
            &mut BTreeSet::new()
        )
        .is_none());
    }

    #[test]
    fn complete_r6_raw_owner_identity_required() {
        let clean = graph("svc.R", SOURCE);
        for variant in 0..10 {
            let mut g = clean.clone();
            let class = g.nodes.iter().find(|n| n.kind == "class").unwrap().clone();
            let caller = g
                .nodes
                .iter()
                .find(|n| n.kind == "function")
                .unwrap()
                .clone();
            let target = g.nodes.iter().find(|n| n.kind == "method").unwrap().clone();
            match variant {
                0 => g.nodes.retain(|n| n.kind != "file"),
                1 => g
                    .nodes
                    .iter_mut()
                    .filter(|n| n.id == class.id)
                    .for_each(|n| n.qualified_name = "Other".into()),
                2 => g
                    .nodes
                    .iter_mut()
                    .filter(|n| n.id == caller.id)
                    .for_each(|n| n.qualified_name = "Other::use".into()),
                3 => g
                    .nodes
                    .iter_mut()
                    .filter(|n| n.id == target.id)
                    .for_each(|n| n.qualified_name = "Other::log".into()),
                4 => g
                    .edges
                    .retain(|e| e.target != caller.id || e.kind != "contains"),
                5 => g
                    .edges
                    .retain(|e| e.target != class.id || e.kind != "contains"),
                6 => g
                    .references
                    .iter_mut()
                    .filter(|r| r.reference_name == "lg$log")
                    .for_each(|r| r.from_node_id = class.id.clone()),
                7 => g
                    .nodes
                    .iter_mut()
                    .filter(|n| n.id == target.id)
                    .for_each(|n| n.language = "ruby".into()),
                8 => g
                    .nodes
                    .iter_mut()
                    .filter(|n| n.id == class.id)
                    .for_each(|n| n.file_path = "other.R".into()),
                9 => g.references.retain(|r| r.reference_name != "Logger$new"),
                _ => unreachable!(),
            }
            let mut b = Bridge::default();
            b.scan(&g, SOURCE);
            assert!(
                b.apply(&BTreeSet::new()).is_empty(),
                "raw variant {variant}"
            );
        }
    }
}
