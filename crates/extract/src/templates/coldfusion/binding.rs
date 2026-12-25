//! Strict straight-line source receiver evidence. No CFML evaluation, WireBox
//! or application mappings, dynamic loaders, or init() side effects.
use super::{attr, identifier, path_name, text, Ast};
use std::{borrow::Cow, collections::BTreeMap};

fn one(n: Ast<'_>, k: &str) -> bool {
    n.named_child_count() == 1 && n.named_child(0).is_some_and(|x| x.kind() == k)
}

const MAX_AUTHORITY_NODES: usize = 32_768;

pub(super) enum Evidence<'s> {
    Declared(&'s str),
    LiteralFactory { path: &'s str, arity: usize },
}

impl Evidence<'_> {
    pub(super) fn candidate(self) -> String {
        match self {
            Self::Declared(path) => format!("cfml-component:{path}"),
            Self::LiteralFactory { path, arity } => format!("cfml-literal-factory:{arity}:{path}"),
        }
    }
}

fn direct_factory_callee(n: Ast<'_>, src: &str) -> bool {
    n.kind() == "identifier"
        && text(n, src).eq_ignore_ascii_case("createObject")
        && n.parent().is_some_and(|p| {
            p.kind() == "call_expression" && p.child_by_field_name("function") == Some(n)
        })
}

pub(super) fn ordinary_component(root: Ast<'_>) -> Option<Ast<'_>> {
    if root.has_error() || root.named_child_count() > MAX_AUTHORITY_NODES {
        return None;
    }
    let mut cursor = root.walk();
    let mut top = root
        .named_children(&mut cursor)
        .filter(|n| n.kind() != "comment");
    let component = top.next()?;
    if top.next().is_some() {
        return None;
    }
    ordinary_body(component)
}

fn ordinary_body(component: Ast<'_>) -> Option<Ast<'_>> {
    if component.kind() != "component" || component.child(0)?.kind() != "component" {
        return None;
    }
    let body = component.child_by_field_name("body")?;
    if body.named_child_count() > MAX_AUTHORITY_NODES {
        return None;
    }
    let mut cursor = component.walk();
    if component
        .named_children(&mut cursor)
        .any(|n| n != body && n.kind() != "comment")
    {
        return None;
    }
    let mut cursor = body.walk();
    if body
        .named_children(&mut cursor)
        .any(|n| !matches!(n.kind(), "function_declaration" | "comment"))
    {
        return None;
    }
    Some(body)
}

/// The pinned grammar recognizes only lowercase `import`, while CFScript
/// keywords are case-insensitive. Normalize *only* exact leading named import
/// (or unsupported wildcard-import) keywords before parsing. Never rewrite a
/// path, body, string, comment or byte offset; all graph text uses the original.
pub(super) fn import_header_for_parser(src: &str) -> Cow<'_, str> {
    let mut rewritten = None;
    let mut tail = src;
    for _ in 0..MAX_AUTHORITY_NODES {
        tail = tail.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if let Some(comment) = tail.strip_prefix("//") {
            tail = comment.split_once('\n').map_or("", |(_, rest)| rest);
            continue;
        }
        if let Some(comment) = tail.strip_prefix("/*") {
            let Some((_, rest)) = comment.split_once("*/") else {
                break;
            };
            tail = rest;
            continue;
        }
        let Some(keyword) = tail.get(..6) else { break };
        if !keyword.eq_ignore_ascii_case("import")
            || !tail.as_bytes().get(6).is_some_and(u8::is_ascii_whitespace)
        {
            break;
        }
        let Some(end) = tail.find(';') else { break };
        let path = tail[6..end].trim();
        let named = path.contains('.') && path_name(path);
        let wildcard = path.strip_suffix(".*").is_some_and(path_name);
        if !named && !wildcard {
            break;
        }
        if keyword != "import" {
            let start = src.len() - tail.len();
            rewritten
                .get_or_insert_with(|| src.to_owned())
                .replace_range(start..start + 6, "import");
        }
        tail = &tail[end + 1..];
    }
    rewritten.map_or(Cow::Borrowed(src), Cow::Owned)
}

/// Complete script-level named-import profile. An opaque import census cannot
/// authorize a new target or fall back to a possible locally shadowed alias.
pub(super) enum NamedImports<'s> {
    Absent,
    Unsupported,
    Exact(BTreeMap<String, &'s str>),
}

impl NamedImports<'_> {
    pub(super) fn candidate(&self, evidence: Evidence<'_>, call: Ast<'_>) -> Option<String> {
        let Evidence::Declared(ty) = evidence else {
            return Some(evidence.candidate());
        };
        if ty.contains('.') {
            return Some(evidence.candidate());
        }
        match self {
            Self::Absent => Some(evidence.candidate()),
            Self::Unsupported => None,
            Self::Exact(imports) => match imports.get(&ty.to_ascii_lowercase()) {
                None => Some(evidence.candidate()),
                Some(path) => {
                    let method = call.parent()?.parent()?.parent()?;
                    if method.kind() != "function_declaration"
                        || method.parent()?.kind() != "component_body"
                    {
                        return None;
                    }
                    Some(format!("cfml-imported-component:{path}"))
                }
            },
        }
    }
}

pub(super) fn named_imports<'s>(root: Ast<'_>, src: &'s str) -> NamedImports<'s> {
    // Census includes nested imports, even when the raw import-node extractor
    // only records direct program statements.
    let mut cursor = root.walk();
    let mut count = 0;
    for _ in 0..MAX_AUTHORITY_NODES {
        let n = cursor.node();
        if n.kind() == "import_statement" {
            if n.parent() != Some(root) {
                return NamedImports::Unsupported;
            }
            count += 1;
        } else if matches!(n.kind(), "identifier" | "import")
            && text(n, src).eq_ignore_ascii_case("import")
            && !n.parent().is_some_and(|p| p.kind() == "import_statement")
        {
            // A mixed-case keyword outside the certified header can appear
            // as an identifier or an error token in this grammar. It cannot
            // establish a complete import census or authorize local fallback.
            return NamedImports::Unsupported;
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return if count == 0 {
                    NamedImports::Absent
                } else {
                    exact_imports(root, src, count)
                        .map_or(NamedImports::Unsupported, NamedImports::Exact)
                };
            }
        }
    }
    NamedImports::Unsupported
}

fn exact_imports<'s>(
    root: Ast<'_>,
    src: &'s str,
    count: usize,
) -> Option<BTreeMap<String, &'s str>> {
    if root.has_error() || count > 128 || root.named_child_count() > MAX_AUTHORITY_NODES {
        return None;
    }
    let mut cursor = root.walk();
    let mut top = root
        .named_children(&mut cursor)
        .filter(|n| n.kind() != "comment");
    let mut imports = BTreeMap::new();
    for _ in 0..count {
        let n = top.next()?;
        if n.kind() != "import_statement" {
            return None;
        }
        let path = text(n.child_by_field_name("source")?, src);
        let (_, alias) = path.rsplit_once('.')?;
        let spelling = text(n, src).trim().strip_suffix(';')?.trim();
        let mut words = spelling.split_ascii_whitespace();
        if !path_name(path)
            || !words.next()?.eq_ignore_ascii_case("import")
            || words.next()? != path
            || words.next().is_some()
            || imports.insert(alias.to_ascii_lowercase(), path).is_some()
        {
            return None;
        }
    }
    let body = ordinary_body(top.next()?)?;
    if top.next().is_some() {
        return None;
    }
    let mut cursor = body.walk();
    for method in body
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "function_declaration")
    {
        let name = text(method.child_by_field_name("name")?, src);
        if imports.contains_key(&name.to_ascii_lowercase()) {
            return None;
        }
    }
    Some(imports)
}

/// A source-level authority certificate, computed once for a complete component.
/// A known spelling anywhere outside direct call position (including method,
/// parameter, alias, or string key) defeats it. Explicit scopes or opaque
/// evaluation/mutation are deliberately unsupported; this isn't a runtime
/// proof against code outside the indexed source.
pub(super) fn factory_authority(root: Ast<'_>, src: &str) -> bool {
    if root.has_error() || ordinary_component(root).is_none() {
        return false;
    }
    let mut cursor = root.walk();
    for _ in 0..MAX_AUTHORITY_NODES {
        let n = cursor.node();
        if matches!(n.kind(), "include_statement" | "tag_statement") {
            return false;
        }
        if n.child_count() == 0 && n.kind() != "comment" {
            let word = text(n, src);
            if word.eq_ignore_ascii_case("createObject") && !direct_factory_callee(n, src) {
                return false;
            }
            if [
                "arguments",
                "local",
                "variables",
                "this",
                "super",
                "caller",
                "attributes",
                "request",
                "application",
                "session",
                "server",
                "client",
                "cookie",
                "form",
                "url",
                "cgi",
                "thread",
                "evaluate",
                "invoke",
                "setVariable",
                "getVariable",
                "isDefined",
                "include",
                "cfinclude",
                "onMissingMethod",
            ]
            .iter()
            .any(|w| word.eq_ignore_ascii_case(w))
            {
                return false;
            }
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return true;
            }
        }
    }
    false
}

fn literal<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" || !one(n, "string_fragment") {
        return None;
    }
    let raw = text(n, src);
    let content = text(n.named_child(0)?, src);
    let q = *raw.as_bytes().first()?;
    (matches!(q, b'\'' | b'"')
        && raw.as_bytes().last() == Some(&q)
        && raw.get(1..raw.len().checked_sub(1)?) == Some(content))
    .then_some(content)
}

fn literal_factory<'s>(init: Ast<'_>, src: &'s str) -> Option<&'s str> {
    if init.kind() != "call_expression"
        || !direct_factory_callee(init.child_by_field_name("function")?, src)
    {
        return None;
    }
    let args = init.child_by_field_name("arguments")?;
    let path = match args.named_child_count() {
        1 => literal(args.named_child(0)?, src)?,
        2 if literal(args.named_child(0)?, src)?.eq_ignore_ascii_case("component") => {
            literal(args.named_child(1)?, src)?
        }
        _ => return None,
    };
    (path.contains('.') && path_name(path)).then_some(path)
}

/// Fixed positional arity of a native, ordinary script method with a real
/// body. Do not treat a static modifier, defaults, complex parameters or an
/// opaque tag signature as a compatible instance method.
pub(super) fn factory_target_arity(method: Ast<'_>, src: &str) -> Option<usize> {
    if method.kind() != "function_declaration"
        || method.parent()?.kind() != "component_body"
        || method.child_by_field_name("body")?.kind() != "statement_block"
        || method.has_error()
    {
        return None;
    }
    let mut cursor = method.walk();
    let mut specs = method
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "access_type");
    if let Some(spec) = specs.next() {
        if specs.next().is_some()
            || !["public", "private", "package", "remote"]
                .iter()
                .any(|s| text(spec, src).eq_ignore_ascii_case(s))
        {
            return None;
        }
    }
    let params = method.child_by_field_name("parameters")?;
    if params.byte_range().len() > 4096 {
        return None;
    }
    let spelling = text(params, src)
        .strip_prefix('(')?
        .strip_suffix(')')?
        .trim();
    if spelling.is_empty() {
        return Some(0);
    }
    let mut names = std::collections::BTreeSet::new();
    for parameter in spelling.split(',') {
        if names.len() == 32 {
            return None;
        }
        let mut words = parameter.split_ascii_whitespace();
        let first = words.next()?;
        let name = match (words.next(), words.next(), words.next()) {
            (None, None, None) if identifier(first) => first,
            (Some(name), None, None) if path_name(first) && identifier(name) => name,
            (Some(ty), Some(name), None)
                if first.eq_ignore_ascii_case("required") && path_name(ty) && identifier(name) =>
            {
                name
            }
            _ => return None,
        };
        if !names.insert(name.to_ascii_lowercase()) {
            return None;
        }
    }
    Some(names.len())
}

/// The function body must be exactly (typed parameter + return), or a local
/// constructor declaration immediately followed by the return. Material after
/// the call cannot supply a binding. Only literals/variables are accepted as
/// arguments; named/dynamic member access cannot hitchhike on a proven call.
pub(super) fn type_for<'s>(
    call: Ast<'_>,
    src: &'s str,
    tag: Option<(&'s str, &'s str)>,
    factory_allowed: bool,
) -> Option<Evidence<'s>> {
    let member = call.child_by_field_name("function")?;
    let obj = member.child_by_field_name("object")?;
    let prop = member.child_by_field_name("property")?;
    let name = text(obj, src);
    if member.kind() != "member_expression"
        || obj.kind() != "identifier"
        || prop.kind() != "property_identifier"
        || !identifier(name)
        || text(member, src) != format!("{name}.{}", text(prop, src))
    {
        return None;
    }
    let args = call.child_by_field_name("arguments")?;
    if args.named_child_count() > 32
        || args.named_children(&mut args.walk()).any(|n| {
            !matches!(
                n.kind(),
                "number" | "identifier" | "true" | "false" | "null"
            )
        })
    {
        return None;
    }
    let ret = call.parent()?;
    if ret.kind() != "return_statement" || !one(ret, "call_expression") {
        return None;
    }
    let block = ret.parent()?;
    if matches!(block.kind(), "program" | "statement_block") && block.named_child_count() == 1 {
        let (key, ty) = if block.kind() == "program" {
            tag?
        } else {
            let f = block.parent()?;
            if !matches!(f.kind(), "function_declaration" | "method_definition") {
                return None;
            }
            let params = f.child_by_field_name("parameters")?;
            if params.named_child_count() != 2 {
                return None;
            }
            let t = params.named_child(0)?;
            let p = params.named_child(1)?;
            if t.kind() != "parameter_type" || p.kind() != "identifier" {
                return None;
            }
            (text(p, src), text(t, src))
        };
        return (name.eq_ignore_ascii_case(key) && path_name(ty)).then_some(Evidence::Declared(ty));
    }
    if block.kind() != "statement_block"
        || block.named_child_count() != 2
        || block.named_child(1)? != ret
    {
        return None;
    }
    let decl = block.named_child(0)?;
    if decl.kind() != "variable_declaration" || !one(decl, "variable_declarator") {
        return None;
    }
    let var = decl.named_child(0)?;
    if !text(var.child_by_field_name("name")?, src).eq_ignore_ascii_case(name) {
        return None;
    }
    let init = var.child_by_field_name("value")?;
    if init.kind() == "new_expression" {
        if init.child_by_field_name("arguments")?.named_child_count() != 0 {
            return None;
        }
        let ty = text(init.child_by_field_name("constructor")?, src);
        return path_name(ty).then_some(Evidence::Declared(ty));
    }
    if !factory_allowed || decl.child(0)?.kind() != "var" {
        return None;
    }
    let method = block.parent()?;
    if method.kind() != "function_declaration"
        || method.parent()?.kind() != "component_body"
        || method.child_by_field_name("body") != Some(block)
    {
        return None;
    }
    Some(Evidence::LiteralFactory {
        path: literal_factory(init, src)?,
        arity: args.named_child_count(),
    })
}

/// A tag script receives a typed argument only if the containing function has
/// exactly the argument and this script as its body. A <cfset>, conditional
/// declaration or a second argument vetoes the short-path certificate.
pub(super) fn tag_argument<'s>(script: Ast<'_>, src: &'s str) -> Option<(&'s str, &'s str)> {
    let tag = script.parent()?;
    let fun = tag.parent()?;
    if tag.kind() != "cf_script_tag" || fun.kind() != "cf_function_tag" {
        return None;
    }
    let mut cursor = fun.walk();
    let mut body = fun
        .named_children(&mut cursor)
        .filter(|n| n.kind() != "cf_attribute");
    let arg = body.next()?;
    if arg.kind() != "cf_selfclose_tag" || body.next()? != tag || body.next().is_some() {
        return None;
    }
    let open = text(arg, src).split_ascii_whitespace().next()?;
    if !open.eq_ignore_ascii_case("<cfargument") {
        return None;
    }
    let name = attr(arg, src, "name")?;
    let ty = attr(arg, src, "type")?;
    (identifier(name) && path_name(ty)).then_some((name, ty))
}
