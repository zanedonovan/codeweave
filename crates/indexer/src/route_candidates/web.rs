//! Framework fragment inspection has no package or symbol resolution privileges.
//! Ordinary publishing additionally requires independently admitted source authority.
use super::{metadata, Candidates, MAX_SITES};
use anyhow::{ensure, Context, Result};
use cg_core::{GraphFile, Node};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
};
use tree_sitter::{Node as Ast, Parser, Tree};
mod nest;
pub(super) use nest::bound as nest_bound;

pub(super) fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn walk(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    let mut stack = vec![n];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(
            (0..n.named_child_count())
                .rev()
                .filter_map(|i| n.named_child(i))
                .filter(|n| !n.is_extra()),
        );
        Some(n)
    })
}
pub(super) fn parse(lang: &str, src: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
    parser
        .parse(src, None)
        .filter(|t| !t.root_node().has_error())
}
pub(super) fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
pub(super) fn string<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let s = text(n, src);
    let s = s.get(1..s.len().checked_sub(1)?)?;
    (s.len() <= 1024 && !s.contains('\\') && !s.chars().any(char::is_control)).then_some(s)
}
pub(super) fn site(fw: &str, path: &str, lang: &str, src: &str, n: Ast<'_>, name: String) -> Node {
    let l = n.start_position().row as u32 + 1;
    let col = |pos: usize, bytecol: usize| src[pos - bytecol..pos].encode_utf16().count() as u32;
    let c = col(n.start_byte(), n.start_position().column);
    Node {
        id: cg_kernel::node_id(path, "route", &format!("{fw}:{c}:{name}"), l),
        kind: "route".into(),
        qualified_name: format!("{path}::route:{name}"),
        name,
        file_path: path.into(),
        language: lang.into(),
        start_line: l,
        start_column: c,
        end_line: n.end_position().row as u32 + 1,
        end_column: col(n.end_byte(), n.end_position().column),
        metadata: metadata(fw),
        ..Default::default()
    }
}
pub(super) fn candidate(
    out: &mut Candidates,
    route: Node,
    target: Option<Ast<'_>>,
    src: &str,
) -> Result<()> {
    ensure!(out.nodes.len() < MAX_SITES, "too many route candidates");
    if let Some(t) = target {
        let mut r = crate::react_routes::reference(t, src);
        r.from_node_id = route.id.clone();
        out.references.push(r)
    }
    out.nodes.push(route);
    Ok(())
}
const EXPRESS_PATH_BYTES: usize = 16 * 1024;
const EXPRESS_PUBLISHED_PATH_BYTES: usize = 1024;
const EXPRESS_REPLY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy)]
enum Handler<'t> {
    Named(Ast<'t>),
    Member(Ast<'t>),
    Inline,
}

struct ExpressSite<'t> {
    receiver: Ast<'t>,
    label: String,
    handler: Handler<'t>,
    handlers: usize,
}

fn token(n: Ast<'_>, kind: &str) -> bool {
    (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == kind))
}

fn call_parts(n: Ast<'_>) -> Option<(Ast<'_>, Ast<'_>)> {
    if n.kind() != "call_expression" || token(n, "?.") {
        return None;
    }
    let fun = n.child_by_field_name("function")?;
    let args = n.child_by_field_name("arguments")?;
    // No optional invocation, type arguments, or tagged templates.
    (args.kind() == "arguments" && kids(n).eq([fun, args])).then_some((fun, args))
}

fn member_parts(n: Ast<'_>) -> Option<(Ast<'_>, Ast<'_>)> {
    if n.kind() != "member_expression" || token(n, "?.") {
        return None;
    }
    let object = n.child_by_field_name("object")?;
    let property = n.child_by_field_name("property")?;
    (property.kind() == "property_identifier" && kids(n).eq([object, property]))
        .then_some((object, property))
}

fn express_string<'s>(n: Ast<'_>, src: &'s str, limit: usize) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let raw = text(n, src);
    let value = raw
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'')?.strip_suffix('\''))?;
    (value.len() <= limit && !value.contains('\\') && !value.chars().any(char::is_control))
        .then_some(value)
}

fn express_site<'t>(n: Ast<'t>, src: &str, limit: usize) -> Option<ExpressSite<'t>> {
    let (callee, arguments) = call_parts(n)?;
    let (receiver, property) = member_parts(callee)?;
    if receiver.kind() != "identifier" {
        return None;
    }
    let verb = text(property, src);
    if !matches!(
        verb,
        "get" | "post" | "put" | "patch" | "delete" | "options" | "head" | "all"
    ) {
        return None;
    }
    let mut args = kids(arguments);
    let path = express_string(args.next()?, src, limit)?;
    if !path.starts_with('/') {
        return None;
    }
    let mut last = None;
    let mut handlers = 0;
    for arg in args {
        if arg.kind() == "spread_element" {
            return None;
        }
        handlers += 1;
        last = Some(arg);
    }
    let last = last?;
    let handler = match last.kind() {
        "identifier" => Handler::Named(last),
        "member_expression" => Handler::Member(member_parts(last)?.1),
        "arrow_function" | "function_expression" if handlers == 1 => Handler::Inline,
        _ => return None,
    };
    Some(ExpressSite {
        receiver,
        label: format!("{} {path}", verb.to_ascii_uppercase()),
        handler,
        handlers,
    })
}

struct ReplyBudget(usize);
impl Write for ReplyBudget {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(data.len())
            .ok_or_else(|| io::Error::other("Express route output exceeds budget"))?;
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn bounded_express_reply(out: &Candidates) -> Result<()> {
    // Count the exact compact wire representation, without allocating a second
    // potentially large copy or silently returning an incomplete result.
    serde_json::to_writer(ReplyBudget(EXPRESS_REPLY_BYTES), out)
        .context("Express route inspection exceeds 4 MiB output budget")
}

// The typed mode comes from the separately admitted, held root package.json.
// Nothing in the syntax-only inspection path grants that authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExpressMode {
    CommonJs,
    Module,
}

pub(crate) struct ExpressHandler {
    pub(crate) name: String,
    pub(crate) line: u32,
    pub(crate) column: u32,
    pub(crate) declaration_line: u32,
    pub(crate) declaration_column: u32,
}

pub(crate) struct ExpressDeclaration {
    pub(crate) route: Node,
    pub(crate) handler: Option<ExpressHandler>,
}

fn binding_name<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "identifier" {
        return None;
    }
    let name = text(n, src);
    let mut bytes = name.bytes();
    let first = bytes.next()?;
    // No escaped or ambiguous binding spellings in this proof profile.
    (first.is_ascii_alphabetic() || matches!(first, b'_' | b'$'))
        .then_some(())?;
    bytes
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
        .then_some(name)
}

fn one_child(n: Ast<'_>) -> Option<Ast<'_>> {
    let mut children = kids(n);
    let only = children.next()?;
    children.next().is_none().then_some(only)
}

fn requires_express(n: Ast<'_>, src: &str) -> bool {
    let Some((fun, args)) = call_parts(n) else {
        return false;
    };
    binding_name(fun, src) == Some("require")
        && one_child(args)
            .and_then(|arg| express_string(arg, src, 16))
            == Some("express")
}

fn factory_value(n: Ast<'_>, src: &str, mode: ExpressMode, factories: &BTreeSet<&str>) -> bool {
    let Some((fun, args)) = call_parts(n) else {
        return false;
    };
    if kids(args).next().is_some() {
        return false;
    }
    match mode {
        ExpressMode::CommonJs => {
            requires_express(fun, src)
                || member_parts(fun).is_some_and(|(object, property)| {
                    text(property, src) == "Router" && requires_express(object, src)
                })
        }
        ExpressMode::Module => binding_name(fun, src).is_some_and(|name| factories.contains(name)),
    }
}

fn imported_factories<'s>(n: Ast<'_>, src: &'s str) -> Option<Vec<&'s str>> {
    if n.kind() != "import_statement" || token(n, "type") {
        return None;
    }
    let source = n.child_by_field_name("source")?;
    if express_string(source, src, 16)? != "express" {
        return None;
    }
    let mut nodes = kids(n);
    let clause = nodes.next().filter(|n| n.kind() == "import_clause")?;
    if nodes.next() != Some(source) || nodes.next().is_some() {
        return None;
    }
    let mut names = Vec::new();
    let mut default_seen = false;
    let mut router_seen = false;
    for child in kids(clause) {
        match child.kind() {
            "identifier" if !default_seen => {
                default_seen = true;
                names.push(binding_name(child, src)?);
            }
            "named_imports" if !router_seen => {
                let spec = one_child(child).filter(|n| n.kind() == "import_specifier")?;
                if token(spec, "type") {
                    return None;
                }
                let name = spec.child_by_field_name("name")?;
                if binding_name(name, src)? != "Router" {
                    return None;
                }
                router_seen = true;
                names.push(binding_name(spec.child_by_field_name("alias").unwrap_or(name), src)?);
            }
            _ => return None,
        }
    }
    (!names.is_empty()).then_some(names)
}

fn point(n: Ast<'_>, src: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        src[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}

fn reserve_binding<'s>(bindings: &mut BTreeSet<&'s str>, name: &'s str, mode: ExpressMode) -> bool {
    // CommonJS wrapper parameters are already bound, including before a
    // hoisted root declaration. Do not treat their shadows as authority.
    if mode == ExpressMode::CommonJs
        && matches!(name, "require" | "exports" | "module" | "__filename" | "__dirname")
    {
        return false;
    }
    bindings.insert(name)
}

fn qualified_sites<'t>(
    f: &GraphFile,
    src: &str,
    root: Ast<'t>,
    mode: ExpressMode,
) -> Option<Vec<ExpressDeclaration>> {
    let mut bindings = BTreeSet::new();
    let mut factories = BTreeSet::new();
    let mut instances = BTreeSet::new();
    let mut functions = BTreeMap::new();
    let mut sites = Vec::new();
    for stmt in kids(root) {
        match stmt.kind() {
            "import_statement" if mode == ExpressMode::Module => {
                for name in imported_factories(stmt, src)? {
                    if !reserve_binding(&mut bindings, name, mode) {
                        return None;
                    }
                    factories.insert(name);
                }
            }
            "lexical_declaration" => {
                if stmt.child_by_field_name("kind")?.kind() != "const" {
                    return None;
                }
                let decl = one_child(stmt).filter(|n| n.kind() == "variable_declarator")?;
                let name = decl.child_by_field_name("name")?;
                let value = decl.child_by_field_name("value")?;
                if !kids(decl).eq([name, value])
                    || !factory_value(value, src, mode, &factories)
                {
                    return None;
                }
                let name = binding_name(name, src)?;
                if !reserve_binding(&mut bindings, name, mode) {
                    return None;
                }
                instances.insert(name);
            }
            "function_declaration" => {
                // A plain function declaration is inert here. Do not execute
                // its body or treat nested registrations as top-level sites.
                let name = binding_name(stmt.child_by_field_name("name")?, src)?;
                if !reserve_binding(&mut bindings, name, mode)
                    || kids(stmt).any(|n| n.kind() == "decorator")
                    || stmt.child_by_field_name("body")?.kind() != "statement_block"
                {
                    return None;
                }
                functions.insert(name, stmt);
            }
            "expression_statement" => {
                let n = one_child(stmt)?;
                if n.kind() == "string" {
                    continue; // harmless literal directive
                }
                let candidate = express_site(n, src, EXPRESS_PUBLISHED_PATH_BYTES)?;
                if candidate.handlers != 1
                    || !instances.contains(binding_name(candidate.receiver, src)?)
                    || matches!(candidate.handler, Handler::Member(_))
                    || sites.len() >= MAX_SITES
                {
                    return None;
                }
                sites.push((n, candidate));
            }
            "empty_statement" => (),
            // Unknown top-level effects may change the factory/instance. A
            // prefix-only match would turn an incomplete proof into authority.
            _ => return None,
        }
    }
    let mut result = Vec::new();
    for (n, candidate) in sites {
        let handler = match candidate.handler {
            Handler::Inline => None,
            Handler::Named(h) => {
                let name = binding_name(h, src)?;
                let declaration = *functions.get(name)?;
                let (line, column) = point(h, src);
                let (declaration_line, declaration_column) = point(declaration, src);
                Some(ExpressHandler {
                    name: name.into(),
                    line,
                    column,
                    declaration_line,
                    declaration_column,
                })
            }
            Handler::Member(_) => return None,
        };
        let mut route = site("express", &f.path, &f.language, src, n, candidate.label);
        route.metadata = serde_json::json!({
            "framework":"express","scope":"declaration","registrationVerified":false
        });
        result.push(ExpressDeclaration { route, handler });
    }
    Some(result)
}

pub(crate) fn qualified_express(
    f: &GraphFile,
    src: &str,
    mode: ExpressMode,
) -> Result<Vec<ExpressDeclaration>> {
    // Defense in depth: no nested package path, other language, or source
    // beyond the ordinary corpus budget. Caller supplies held/admitted bytes.
    if !super::valid_path(&f.path)
        || f.path.contains('/')
        || !((f.language == "javascript" && f.path.ends_with(".js"))
            || (f.language == "typescript" && f.path.ends_with(".ts") && !f.path.ends_with(".d.ts")))
        || src.len() as u64 > crate::corpus::SOURCE_LIMIT
    {
        return Ok(vec![]);
    }
    let Some(tree) = parse(&f.language, src) else {
        return Ok(vec![]);
    };
    Ok(qualified_sites(f, src, tree.root_node(), mode).unwrap_or_default())
}

fn next_page<'t>(path: &str, src: &str, root: Ast<'t>) -> Option<(String, Ast<'t>)> {
    // Deliberately only ordinary pages with a directly default-exported function.
    let segments = path.split('/').collect::<Vec<_>>();
    let i = segments.iter().rposition(|s| *s == "pages")?;
    let (body, ext) = segments[i + 1..]
        .join("/")
        .rsplit_once('.')
        .map(|(a, b)| (a.to_owned(), b.to_owned()))?;
    if !matches!(ext.as_str(), "tsx" | "jsx" | "js" | "ts")
        || body.split('/').any(|p| {
            p.is_empty()
                || p.starts_with('_')
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
    {
        return None;
    }
    let mut declarations = kids(root)
        .filter(|n| {
            n.kind() == "export_statement"
                && (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == "default"))
        })
        .filter_map(|n| n.child_by_field_name("declaration"))
        .filter(|n| n.kind() == "function_declaration");
    let n = declarations.next()?;
    let name = n.child_by_field_name("name")?;
    if declarations.next().is_some() || !text(name, src).as_bytes().first()?.is_ascii_uppercase() {
        return None;
    }
    let body = body
        .strip_suffix("/index")
        .unwrap_or(if body == "index" { "" } else { &body });
    Some((format!("/{body}"), n))
}
pub(super) fn inspect(fw: &str, path: &str, src: &str, out: &mut Candidates) -> Result<()> {
    let Some(lang) = cg_extract::detect_language(path, src)
        .filter(|s| matches!(*s, "typescript" | "javascript" | "tsx" | "jsx"))
    else {
        return Ok(());
    };
    let Some(tree) = parse(lang, src) else {
        return Ok(());
    };
    let root = tree.root_node();
    match fw {
        "express" => {
            for n in walk(root) {
                if let Some(d) = express_site(n, src, EXPRESS_PATH_BYTES)
                    .filter(|d| matches!(text(d.receiver, src), "app" | "router"))
                {
                    let target = match d.handler {
                        Handler::Named(h) | Handler::Member(h) => Some(h),
                        Handler::Inline => None,
                    };
                    candidate(out, site(fw, path, lang, src, n, d.label), target, src)?
                }
            }
            bounded_express_reply(out)?;
        }
        "react" => {
            for n in walk(root) {
                for d in crate::react_routes::declarations(n, src, |n, expected| {
                    text(n, src) == expected
                }) {
                    candidate(
                        out,
                        site(fw, path, lang, src, d.mark, d.path),
                        Some(d.component),
                        src,
                    )?
                }
            }
            if let Some((name, n)) = next_page(path, src, root) {
                candidate(out, site("next-pages", path, lang, src, n, name), None, src)?
            }
        }
        "nestjs" => {
            for d in nest::sites(root, src, None) {
                candidate(
                    out,
                    site(fw, path, lang, src, d.mark, d.label),
                    Some(d.member),
                    src,
                )?
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub(super) fn lexical_controller(src: &str) -> bool {
    parse("typescript", src).is_some_and(|t| {
        walk(t.root_node())
            .filter(|n| n.kind() == "class_declaration" || n.kind() == "export_statement")
            .any(|n| {
                kids(n).filter(|v| v.kind() == "decorator").any(|v| {
                    kids(v)
                        .next()
                        .and_then(|v| v.child_by_field_name("function"))
                        .is_some_and(|v| v.kind() == "identifier" && text(v, src) == "Controller")
                })
            })
    })
}
