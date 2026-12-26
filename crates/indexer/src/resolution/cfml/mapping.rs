//! Exact pinned CFScript syntax, never a text-regex or runtime evaluator.
use super::spelling::ident;
use cg_core::{GraphFile, Node as GraphNode, Reference};
use cg_kernel::ts::{Node, Parser, Tree};
use std::collections::BTreeSet;

fn parse(text: &str, language: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&cg_kernel::grammar_for(language)?)
        .ok()?;
    let tree = parser.parse(text, None)?;
    (!tree.root_node().has_error()).then_some(tree)
}
fn shape(n: Node<'_>, names: &[&str]) -> bool {
    n.child_count() == names.len()
        && names.iter().enumerate().all(|(i, k)| {
            n.child(i)
                .is_some_and(|c| c.kind() == *k && !c.is_missing())
        })
}
fn at<'s>(n: Node<'_>, text: &'s str) -> &'s str {
    &text[n.byte_range()]
}
fn field<'t>(n: Node<'t>, name: &str) -> Option<Node<'t>> {
    n.child_by_field_name(name)
}
fn component(tree: &Tree) -> Option<Node<'_>> {
    let root = tree.root_node();
    if root.kind() != "program" || !shape(root, &["component"]) {
        return None;
    }
    root.child(0)
}
fn block<'t>(n: Node<'t>, k: &str) -> Option<Vec<Node<'t>>> {
    if n.kind() != k
        || n.child_count() < 2
        || n.child(0)?.kind() != "{"
        || n.child(n.child_count() - 1)?.kind() != "}"
    {
        return None;
    }
    (1..n.child_count() - 1)
        .map(|i| n.child(i).filter(|c| c.is_named()))
        .collect()
}
fn literal<'s>(n: Node<'_>, text: &'s str) -> Option<&'s str> {
    if n.kind() != "string" || !shape(n, &["\"", "string_fragment", "\""]) {
        return None;
    }
    let raw = at(n, text);
    let value = at(n.child(1)?, text);
    (raw.strip_prefix('"')?.strip_suffix('"')? == value
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'/')))
    .then_some(value)
}
fn assign<'t>(n: Node<'t>, text: &str, name: &str) -> Option<Node<'t>> {
    if n.kind() != "expression_statement" || !shape(n, &["assignment_expression", ";"]) {
        return None;
    }
    let a = n.child(0)?;
    if !shape(a, &["member_expression", "=", "string"])
        && !shape(a, &["member_expression", "=", "object"])
    {
        return None;
    }
    let l = field(a, "left")?;
    if !shape(l, &["this", ".", "property_identifier"])
        || at(field(l, "object")?, text) != "this"
        || at(field(l, "property")?, text) != name
    {
        return None;
    }
    field(a, "right")
}
fn args<'t>(n: Node<'t>, text: &str, name: &str) -> Option<Node<'t>> {
    if n.kind() != "call_expression"
        || !shape(n, &["identifier", "arguments"])
        || at(field(n, "function")?, text) != name
    {
        return None;
    }
    field(n, "arguments")
}
pub(super) struct Mapping<'a> {
    pub alias: &'a str,
    pub directory: &'a str,
}
pub(super) fn mapping(text: &str) -> Option<Mapping<'_>> {
    let tree = parse(text, "cfscript")?;
    let comp = component(&tree)?;
    if !shape(comp, &["component", "component_body"]) {
        return None;
    }
    let ss = block(field(comp, "body")?, "component_body")?;
    let stmt = match ss.as_slice() {
        [one] => *one,
        [name, one] => {
            if !ident(literal(assign(*name, text, "name")?, text)?) {
                return None;
            }
            *one
        }
        _ => return None,
    };
    let object = assign(stmt, text, "mappings")?;
    if object.kind() != "object" || !shape(object, &["{", "pair", "}"]) {
        return None;
    }
    let pair = object.child(1)?;
    if !shape(pair, &["string", ":", "binary_expression"]) {
        return None;
    }
    let alias = literal(field(pair, "key")?, text)?.strip_prefix('/')?;
    let value = field(pair, "value")?;
    if !shape(value, &["call_expression", "&", "string"])
        || at(field(value, "operator")?, text) != "&"
    {
        return None;
    }
    let outer = args(field(value, "left")?, text, "getDirectoryFromPath")?;
    if !shape(outer, &["(", "call_expression", ")"]) {
        return None;
    }
    let inner = args(outer.child(1)?, text, "getCurrentTemplatePath")?;
    if !shape(inner, &["(", ")"]) {
        return None;
    }
    let directory = literal(field(value, "right")?, text)?;
    (ident(alias)
        && alias.len() <= 64
        && directory.len() <= 256
        && directory.split('/').count() <= 8
        && directory.split('/').all(ident))
    .then_some(Mapping { alias, directory })
}
fn coordinate(n: Node<'_>, text: &str, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        text[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn method<'a>(f: &'a GraphFile, m: Node<'_>, text: &str) -> Option<&'a GraphNode> {
    let name = at(field(m, "name")?, text);
    let start = coordinate(m, text, false);
    let end = coordinate(m, text, true);
    let mut candidates = f.nodes.iter().filter(|n| {
        n.kind == "method"
            && n.name == name
            && n.file_path == f.path
            && (n.start_line, n.start_column) == start
            && (n.end_line, n.end_column) == end
    });
    let found = candidates.next()?;
    candidates.next().is_none().then_some(found)
}
#[derive(Clone, Debug)]
pub(super) struct Site {
    pub owner: String,
    pub ty: String,
    pub name: String,
    pub line: u32,
    pub column: u32,
}
fn method_sites(m: Node<'_>, f: &GraphFile, text: &str) -> Option<Vec<Site>> {
    if !ordinary_method(m) {
        return None;
    }
    let owner = method(f, m, text)?;
    let formal = field(m, "parameters")?;
    // The pinned CST represents a single required typed parameter as flat
    // children. Do not equate any other declared-receiver hint to this binding.
    if !shape(
        formal,
        &["(", "required", "parameter_type", "identifier", ")"],
    ) {
        return None;
    }
    let ty = formal.child(2)?;
    if !shape(ty, &["path"]) {
        return None;
    }
    let path = at(ty, text);
    let recv = at(formal.child(3)?, text);
    if !ident(recv) || path.len() > 512 || !path.contains('.') || !path.split('.').all(ident) {
        return None;
    }
    let statements = block(field(m, "body")?, "statement_block")?;
    if statements.is_empty() || statements.len() > 32 {
        return None;
    }
    let mut result = Vec::new();
    for (i, s) in statements.iter().enumerate() {
        let c = if s.kind() == "return_statement"
            && i + 1 == statements.len()
            && shape(*s, &["return", "call_expression", ";"])
        {
            s.child(1)?
        } else if s.kind() == "expression_statement" && shape(*s, &["call_expression", ";"]) {
            s.child(0)?
        } else {
            return None;
        };
        let member = field(c, "function")?;
        if member.kind() != "member_expression"
            || !shape(c, &["member_expression", "arguments"])
            || !shape(member, &["identifier", ".", "property_identifier"])
            || !at(field(member, "object")?, text).eq_ignore_ascii_case(recv)
            || !shape(field(c, "arguments")?, &["(", ")"])
        {
            return None;
        }
        let name = at(field(member, "property")?, text);
        if !ident(name) {
            return None;
        }
        let (line, column) = coordinate(c, text, false);
        result.push(Site {
            owner: owner.id.clone(),
            ty: path.into(),
            name: format!("{}.{}", at(field(member, "object")?, text), name),
            line,
            column,
        });
    }
    Some(result)
}

fn ordinary_method(m: Node<'_>) -> bool {
    m.kind() == "function_declaration"
        && (shape(
            m,
            &[
                "function",
                "identifier",
                "formal_parameters",
                "statement_block",
            ],
        ) || shape(
            m,
            &[
                "access_type",
                "function",
                "identifier",
                "formal_parameters",
                "statement_block",
            ],
        ))
}
fn owner_span(start: Node<'_>, end: Node<'_>, owner: &GraphNode, text: &str) -> bool {
    owner.kind == "class"
        && (owner.start_line, owner.start_column) == coordinate(start, text, false)
        && (owner.end_line, owner.end_column) == coordinate(end, text, true)
}
/// The fixture proves only a complete direct root component. No nested
/// component or method scope may be mistaken for that root. Limit total
/// diagnostic traversal rather than recurse through untrusted AST depth.
fn bodies_are_direct(methods: &[Node<'_>]) -> bool {
    let mut pending = Vec::new();
    for m in methods {
        if pending.len().saturating_add(m.child_count()) > 8192 {
            return false;
        }
        pending.extend((0..m.child_count()).filter_map(|i| m.child(i)));
    }
    let mut visited = 0usize;
    while let Some(n) = pending.pop() {
        visited += 1;
        if visited > 8192
            || matches!(
                n.kind(),
                "component"
                    | "cf_component_open_tag"
                    | "cf_component_close_tag"
                    | "function_declaration"
                    | "method_definition"
                    | "cf_function_tag"
                    | "cf_script_tag"
            )
        {
            return false;
        }
        if pending.len().saturating_add(n.child_count()) > 8192 {
            return false;
        }
        pending.extend((0..n.child_count()).filter_map(|i| n.child(i)));
    }
    true
}
struct Inheritance {
    name: String,
    line: u32,
    column: u32,
}
fn inheritance(value: Node<'_>, fragment: &str, text: &str) -> Option<Inheritance> {
    if !shape(value, &["\"", fragment, "\""]) {
        return None;
    }
    let content = value.child(1)?;
    let name = at(content, text);
    if name.len() > 512 || !name.contains('.') || !name.split('.').all(ident) {
        return None;
    }
    if at(value, text).strip_prefix('"')?.strip_suffix('"')? != name {
        return None;
    }
    let (line, column) = coordinate(content, text, false);
    Some(Inheritance {
        name: name.into(),
        line,
        column,
    })
}
pub(super) struct Profile {
    inheritance: Option<Inheritance>,
    pub sites: Vec<Site>,
    pub zero_arg_methods: BTreeSet<String>,
}
impl Profile {
    pub fn extends_site(&self, r: &Reference) -> bool {
        self.inheritance.as_ref().is_some_and(|s| {
            r.reference_kind == "extends"
                && r.reference_name == s.name
                && (r.line, r.column) == (s.line, s.column)
        })
    }
}
fn script_profile(f: &GraphFile, text: &str, owner: &GraphNode) -> Option<Profile> {
    let tree = parse(text, "cfscript")?;
    let comp = component(&tree)?;
    if !owner_span(comp, comp, owner, text) || at(comp.child(0)?, text) != "component" {
        return None;
    }
    let inheritance = if shape(comp, &["component", "component_body"]) {
        None
    } else if shape(
        comp,
        &["component", "component_attribute", "component_body"],
    ) {
        let attr = comp.child(1)?;
        if !shape(attr, &["identifier", "=", "string"])
            || !at(attr.child(0)?, text).eq_ignore_ascii_case("extends")
        {
            return None;
        }
        Some(inheritance(attr.child(2)?, "string_fragment", text)?)
    } else {
        return None;
    };
    let methods = block(field(comp, "body")?, "component_body")?;
    if !methods.iter().all(|m| m.kind() == "function_declaration") || !bodies_are_direct(&methods) {
        return None;
    }
    let mut zero_arg_methods = BTreeSet::new();
    let mut sites = Vec::new();
    for m in methods {
        if ordinary_method(m) && shape(field(m, "parameters")?, &["(", ")"]) {
            if let Some(node) = method(f, m, text) {
                zero_arg_methods.insert(node.id.clone());
            }
        }
        // An ordinary source receiver's binding is not inherited authority.
        if inheritance.is_none() {
            if let Some(mut found) = method_sites(m, f, text) {
                sites.append(&mut found);
            }
        }
    }
    Some(Profile {
        inheritance,
        sites,
        zero_arg_methods,
    })
}
fn tag_profile(text: &str, owner: &GraphNode) -> Option<Profile> {
    let tree = parse(text, "cfml")?;
    let root = tree.root_node();
    if root.kind() != "program" || root.child_count() < 2 {
        return None;
    }
    let first = root.child(0)?;
    let last = root.child(root.child_count() - 1)?;
    if first.kind() != "cf_component_open_tag"
        || last.kind() != "cf_component_close_tag"
        || !owner_span(first, last, owner, text)
        || !shape(last, &["</cf", ">"])
        || !at(last, text).eq_ignore_ascii_case("</cfcomponent>")
    {
        return None;
    }
    // The pinned tag grammar omits the physical 'component' spelling from
    // anonymous children. Check the actual prefix and the exact nonself-close.
    if !text[first.start_byte()..first.child(1)?.start_byte()]
        .trim_end()
        .eq_ignore_ascii_case("<cfcomponent")
    {
        return None;
    }
    let end = first.child(first.child_count().checked_sub(1)?)?;
    if end.kind() != "cf_selfclose_void_tag_end" || !shape(end, &[">"]) || at(end, text) != ">" {
        return None;
    }
    let inheritance = if shape(first, &["<cf", "cf_selfclose_void_tag_end"]) {
        None
    } else if shape(
        first,
        &["<cf", "cf_tag_attributes", "cf_selfclose_void_tag_end"],
    ) {
        let attrs = first.child(1)?;
        if !shape(attrs, &["cf_attribute"]) {
            return None;
        }
        let attr = attrs.child(0)?;
        if !shape(
            attr,
            &["cf_attribute_name", "=", "quoted_cf_attribute_value"],
        ) || !at(attr.child(0)?, text).eq_ignore_ascii_case("extends")
        {
            return None;
        }
        Some(inheritance(attr.child(2)?, "attribute_value", text)?)
    } else {
        return None;
    };
    let methods: Vec<_> = (1..root.child_count() - 1)
        .map(|i| root.child(i))
        .collect::<Option<_>>()?;
    if !methods.iter().all(|m| {
        m.kind() == "cf_function_tag"
            && at(*m, text).to_ascii_lowercase().starts_with("<cffunction")
            && at(*m, text).to_ascii_lowercase().ends_with("</cffunction>")
    }) || !bodies_are_direct(&methods)
    {
        return None;
    }
    // Initial profile supports tag inheritance and complete tag class
    // declarations. Calls to tag methods need an independent argument proof.
    Some(Profile {
        inheritance,
        sites: vec![],
        zero_arg_methods: BTreeSet::new(),
    })
}
pub(super) fn profile(f: &GraphFile, text: &str, owner: &GraphNode) -> Option<Profile> {
    if text.trim_start().starts_with('<') {
        tag_profile(text, owner)
    } else {
        script_profile(f, text, owner)
    }
}
