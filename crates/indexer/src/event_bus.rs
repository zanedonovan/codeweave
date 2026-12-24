//! Bounded source evidence for a local singleton registry. A registration is
//! not proof that its module executes, so the resulting edge is never a call.
use crate::es_modules::{Binding, Module, Modules};
use crate::project_paths::Paths;
use cg_core::{Edge, GraphFile, Node as Symbol};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

const MAX_ALIASES: usize = 8192;
const MAX_SITES: usize = 4096;
const PER_ALIAS: usize = 16;
const MAX_TOKENS: usize = 100_000;

fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn txt<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn ident<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    (n.kind() == "identifier" && n.end_byte() - n.start_byte() <= 256).then(|| txt(n, s))
}
fn property<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    matches!(
        n.kind(),
        "property_identifier" | "private_property_identifier"
    )
    .then(|| txt(n, s))
}
fn decl(n: Node<'_>) -> Option<Node<'_>> {
    if n.kind() == "export_statement" {
        field(n, "declaration")
    } else {
        Some(n)
    }
}
fn walk(root: Node<'_>) -> Option<Vec<Node<'_>>> {
    let mut stack = vec![root];
    let mut out = Vec::new();
    while let Some(n) = stack.pop() {
        if n.is_extra() {
            continue;
        }
        if out.len() >= MAX_TOKENS {
            return None;
        }
        out.push(n);
        for i in (0..n.named_child_count()).rev() {
            if let Some(c) = n.named_child(i) {
                stack.push(c);
            }
        }
    }
    Some(out)
}
fn leaves<'s>(n: Node<'_>, s: &'s str) -> Option<Vec<&'s str>> {
    let mut work = vec![n];
    let mut out = Vec::new();
    let mut count = 0;
    while let Some(n) = work.pop() {
        if n.is_extra() {
            continue;
        }
        count += 1;
        if count > 256 {
            return None;
        }
        if n.child_count() == 0 {
            out.push(txt(n, s));
        } else {
            for i in (0..n.child_count()).rev() {
                work.push(n.child(i)?);
            }
        }
    }
    Some(out)
}
fn exact_body(mut actual: Vec<&str>, expected: &[&str]) -> bool {
    // ASI is harmless only at the terminal expression statement / closing block.
    if actual.len() >= 2 && actual[actual.len() - 2] == ";" && actual.last() == Some(&"}") {
        let ix = actual.len() - 2;
        actual.remove(ix);
    }
    actual == expected
}
fn parameters<'s>(method: Node<'_>, s: &'s str) -> Option<[&'s str; 2]> {
    let p = field(method, "parameters")?;
    let items: Vec<_> = kids(p).collect();
    let [a, b] = items.as_slice() else {
        return None;
    };
    let one = |n: Node<'_>| {
        if n.kind() == "identifier" {
            return ident(n, s);
        }
        if n.kind() != "required_parameter" || field(n, "value").is_some() {
            return None;
        }
        let local = field(n, "pattern").or_else(|| kids(n).find(|c| c.kind() == "identifier"))?;
        if kids(n).any(|c| c != local && c.kind() != "type_annotation") {
            return None;
        }
        ident(local, s)
    };
    let (a, b) = (one(*a)?, one(*b)?);
    (a != b).then_some([a, b])
}
fn method_shape(n: Node<'_>, s: &str, map: &str, key: &str) -> bool {
    let Some(name) = field(n, "name") else {
        return false;
    };
    if n.kind() != "method_definition"
        || property(name, s) != Some(key)
        || !s[n.start_byte()..name.start_byte()].trim().is_empty()
    {
        return false;
    }
    let Some([a, b]) = parameters(n, s) else {
        return false;
    };
    let Some(body) = field(n, "body").and_then(|b| leaves(b, s)) else {
        return false;
    };
    if key == "on" {
        return exact_body(
            body,
            &[
                "{", "(", "this", ".", map, "[", a, "]", "??=", "[", "]", ")", ".", "push", "(", b,
                ")", "}",
            ],
        );
    }
    let Some(&callback) = body.get(4) else {
        return false;
    };
    if !crate::resolution::ident(callback) || callback == a || callback == b {
        return false;
    }
    let prefix = [
        "{", "for", "(", "const", callback, "of", "this", ".", map, "[", a, "]", "??", "[", "]",
        ")",
    ];
    if !body.starts_with(&prefix) {
        return false;
    }
    let tail = &body[prefix.len()..];
    matches!(tail, [f,"(",p,")","}"]|[f,"(",p,")",";","}"]|["{",f,"(",p,")","}","}"]|["{",f,"(",p,")",";","}","}"] if *f==callback && *p==b)
}
fn class_shape(n: Node<'_>, s: &str) -> bool {
    if n.kind() != "class_declaration" {
        return false;
    }
    let (Some(name), Some(body)) = (field(n, "name"), field(n, "body")) else {
        return false;
    };
    if kids(n).any(|c| c != name && c != body) {
        return false;
    }
    let members: Vec<_> = kids(body).collect();
    if members.len() != 3 {
        return false;
    }
    let fields: Vec<_> = members
        .iter()
        .copied()
        .filter(|n| matches!(n.kind(), "public_field_definition" | "field_definition"))
        .collect();
    let [map] = fields.as_slice() else {
        return false;
    };
    let (Some(name), Some(value)) = (
        field(*map, "name").or_else(|| field(*map, "property")),
        field(*map, "value"),
    ) else {
        return false;
    };
    let Some(key) = property(name, s) else {
        return false;
    };
    let prefix = s[map.start_byte()..name.start_byte()].trim();
    if !(prefix == "private" || prefix.is_empty() && key.starts_with('#'))
        || value.kind() != "object"
        || kids(value).next().is_some()
    {
        return false;
    }
    let methods: Vec<_> = members
        .into_iter()
        .filter(|n| n.kind() == "method_definition")
        .collect();
    methods.len() == 2
        && ["on", "emit"].iter().all(|key| {
            methods
                .iter()
                .filter(|n| method_shape(**n, s, map_key(name, s), key))
                .count()
                == 1
        })
}
fn map_key<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    txt(n, s)
}
fn root_item(n: Node<'_>, root: Node<'_>) -> bool {
    n.parent()
        .is_some_and(|p| p == root || p.kind() == "export_statement" && p.parent() == Some(root))
}
fn ordinary_function(n: Node<'_>, root: Node<'_>) -> bool {
    n.kind() == "function_declaration"
        && root_item(n, root)
        && field(n, "name").is_some_and(|x| x.kind() == "identifier")
        && !n.child(0).is_some_and(|c| c.kind() == "async")
}
fn row<'a>(file: &'a GraphFile, n: Node<'_>, s: &str) -> Option<&'a Symbol> {
    let name = ident(field(n, "name")?, s)?;
    let start = coord(n, s);
    let p = n.end_position();
    let end = (
        p.row as u32 + 1,
        s[n.end_byte() - p.column..n.end_byte()]
            .encode_utf16()
            .count() as u32,
    );
    let mut found = file.nodes.iter().filter(|r| {
        r.kind == "function"
            && r.name == name
            && (r.start_line, r.start_column) == start
            && (r.end_line, r.end_column) == end
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}
fn coord(n: Node<'_>, s: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        s[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn literal(n: Node<'_>, s: &str) -> Option<String> {
    if n.kind() != "string" {
        return None;
    }
    let raw = txt(n, s);
    let v = raw
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .or_else(|| raw.strip_prefix('"')?.strip_suffix('"'))?;
    if v.is_empty()
        || v.len() > 128
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b':' | b'-'))
        || v.starts_with("__")
        || [
            "constructor",
            "prototype",
            "toString",
            "toLocaleString",
            "valueOf",
            "hasOwnProperty",
            "isPrototypeOf",
            "propertyIsEnumerable",
        ]
        .contains(&v)
    {
        return None;
    }
    Some(v.into())
}
fn receiver_call<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(Node<'a>, &'s str)> {
    let member = n
        .parent()
        .filter(|p| p.kind() == "member_expression" && field(*p, "object") == Some(n))?;
    let prop = property(field(member, "property")?, s)?;
    let call = member
        .parent()
        .filter(|c| c.kind() == "call_expression" && field(*c, "function") == Some(member))?;
    // Optional chaining or type arguments have different source semantics.
    if kids(member).count() != 2
        || kids(call).count() != 2
        || s[n.end_byte()..field(member, "property")?.start_byte()].trim() != "."
        || !s[member.end_byte()..field(call, "arguments")?.start_byte()]
            .trim()
            .is_empty()
    {
        return None;
    }
    Some((call, prop))
}
fn args(call: Node<'_>) -> Option<[Node<'_>; 2]> {
    let v: Vec<_> = kids(field(call, "arguments")?).collect();
    let [a, b] = v.as_slice() else { return None };
    Some([*a, *b])
}
fn top_call(n: Node<'_>, root: Node<'_>) -> bool {
    n.parent()
        .is_some_and(|p| p.kind() == "expression_statement" && p.parent() == Some(root))
}
fn enclosing<'a>(n: Node<'a>, root: Node<'a>) -> Option<Node<'a>> {
    let mut p = n.parent();
    while let Some(v) = p {
        if ordinary_function(v, root) {
            return Some(v);
        }
        if matches!(
            v.kind(),
            "method_definition"
                | "function_declaration"
                | "function_expression"
                | "arrow_function"
                | "generator_function"
                | "generator_function_declaration"
                | "class_declaration"
        ) {
            return None;
        }
        p = v.parent();
    }
    None
}
fn import_occurrence(mut n: Node<'_>) -> bool {
    while let Some(p) = n.parent() {
        if p.kind() == "import_statement" {
            return true;
        }
        if matches!(
            p.kind(),
            "program" | "statement_block" | "function_declaration"
        ) {
            return false;
        }
        n = p;
    }
    false
}
type Occurrences<'t, 's> = BTreeMap<&'s str, Vec<Node<'t>>>;
fn occurrence_index<'t, 's>(nodes: &[Node<'t>], s: &'s str) -> Occurrences<'t, 's> {
    let mut found = Occurrences::new();
    for &n in nodes {
        if matches!(
            n.kind(),
            "identifier"
                | "type_identifier"
                | "shorthand_property_identifier"
                | "shorthand_property_identifier_pattern"
        ) {
            found.entry(txt(n, s)).or_default().push(n);
        }
    }
    found
}
fn name_occurrences<'a, 't>(
    index: &'a Occurrences<'t, '_>,
    name: &str,
) -> impl Iterator<Item = Node<'t>> + 'a
where
    't: 'a,
{
    index
        .get(name)
        .into_iter()
        .flatten()
        .copied()
        .filter(|n| n.kind() != "type_identifier")
}
fn callback_unchanged(
    occurrences: &Occurrences<'_, '_>,
    s: &str,
    root: Node<'_>,
    def: Node<'_>,
    name: &str,
) -> bool {
    let Some(declared) = field(def, "name") else {
        return false;
    };
    name_occurrences(occurrences, name).all(|n| {
        if n == declared {
            return true;
        }
        if n.parent()
            .is_some_and(|p| p.kind() == "call_expression" && field(p, "function") == Some(n))
        {
            return true;
        }
        let Some(arguments) = n.parent().filter(|p| p.kind() == "arguments") else {
            return false;
        };
        let Some(call) = arguments
            .parent()
            .filter(|c| c.kind() == "call_expression" && top_call(*c, root))
        else {
            return false;
        };
        let Some([_, cb]) = args(call) else {
            return false;
        };
        cb == n
            && field(call, "function")
                .and_then(|m| field(m, "property"))
                .and_then(|p| property(p, s))
                == Some("on")
    })
}
#[derive(Clone)]
struct Site {
    key: String,
    id: String,
    line: u32,
    col: u32,
    registration: bool,
}
struct Imported {
    file: String,
    binding: Binding,
    sites: Option<Vec<Site>>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    providers: BTreeSet<(String, String)>,
    imports: Vec<Imported>,
    count: usize,
    overflow: bool,
}
impl Bridge {
    pub(crate) fn scan(&mut self, file: &GraphFile, s: &str, module: &Module) {
        if self.overflow
            || !matches!(
                file.language.as_str(),
                "typescript" | "javascript" | "tsx" | "jsx"
            )
        {
            return;
        }
        let imports: Vec<_> = module
            .declared_imports()
            .filter(|(_, b)| {
                !b.type_only && (b.module.starts_with("./") || b.module.starts_with("../"))
            })
            .take(MAX_ALIASES + 1)
            .collect();
        for binding in module
            .forwarded_values()
            .filter(|b| b.module.starts_with("./") || b.module.starts_with("../"))
        {
            if self.imports.len() >= MAX_ALIASES {
                self.overflow = true;
                return;
            }
            self.imports.push(Imported {
                file: file.path.clone(),
                binding,
                sites: None,
            });
        }
        if imports.is_empty() && !(s.contains("emit") && s.contains("on") && s.contains("new")) {
            return;
        }
        if self.imports.len().saturating_add(imports.len()) > MAX_ALIASES {
            self.overflow = true;
            return;
        }
        let mut parser = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&file.language)
            .and_then(|g| parser.set_language(&g).ok())
            .and_then(|_| parser.parse(s, None))
            .filter(|t| !t.root_node().has_error())
        else {
            self.imports
                .extend(imports.into_iter().map(|(_, b)| Imported {
                    file: file.path.clone(),
                    binding: b.clone(),
                    sites: None,
                }));
            return;
        };
        let root = tree.root_node();
        let Some(nodes) = walk(root) else {
            self.overflow = true;
            return;
        };
        let occurrences = occurrence_index(&nodes, s);
        let declarations: Vec<_> = kids(root).filter_map(decl).collect();
        for d in &declarations {
            if d.kind() != "lexical_declaration" || !d.child(0).is_some_and(|c| c.kind() == "const")
            {
                continue;
            }
            for v in kids(*d).filter(|v| v.kind() == "variable_declarator") {
                let (Some(name), Some(new)) = (
                    field(v, "name").and_then(|n| ident(n, s)),
                    field(v, "value").filter(|n| n.kind() == "new_expression"),
                ) else {
                    continue;
                };
                if !module.exports_own_name(name)
                    || !field(new, "arguments").is_some_and(|a| kids(a).next().is_none())
                {
                    continue;
                }
                let Some(class) = field(new, "constructor").and_then(|n| ident(n, s)) else {
                    continue;
                };
                let matching: Vec<_> = declarations
                    .iter()
                    .copied()
                    .filter(|d| {
                        d.kind() == "class_declaration"
                            && field(*d, "name").is_some_and(|n| {
                                matches!(n.kind(), "identifier" | "type_identifier")
                                    && txt(n, s) == class
                            })
                    })
                    .collect();
                let [class_node] = matching.as_slice() else {
                    continue;
                };
                if class_shape(*class_node, s)
                    && name_occurrences(&occurrences, name).count() == 1
                    && occurrences.get(class).map(Vec::len) == Some(2)
                {
                    self.providers.insert((file.path.clone(), name.into()));
                }
            }
        }
        for (alias, binding) in imports {
            if matches!(binding.name.as_str(), "*" | "default") {
                self.imports.push(Imported {
                    file: file.path.clone(),
                    binding: binding.clone(),
                    sites: None,
                });
                continue;
            }
            let single = module.binding(alias, true).as_ref() == Some(binding);
            let mut sites = Vec::new();
            let mut ok = single;
            for n in name_occurrences(&occurrences, alias) {
                if import_occurrence(n) {
                    continue;
                }
                let found = (|| {
                    let (call, method) = receiver_call(n, s)?;
                    let [event, value] = args(call)?;
                    let key = literal(event, s)?;
                    let (line, col) = coord(call, s);
                    let (function, registration) = match method {
                        "on" if top_call(call, root) => {
                            let name = ident(value, s)?;
                            let mut defs = declarations.iter().copied().filter(|d| {
                                ordinary_function(*d, root)
                                    && field(*d, "name").and_then(|v| ident(v, s)) == Some(name)
                            });
                            let def = defs.next()?;
                            if defs.next().is_some()
                                || !callback_unchanged(&occurrences, s, root, def, name)
                            {
                                return None;
                            }
                            (def, true)
                        }
                        "emit" => (enclosing(call, root)?, false),
                        _ => return None,
                    };
                    Some(Site {
                        key,
                        id: row(file, function, s)?.id.clone(),
                        line,
                        col,
                        registration,
                    })
                })();
                let Some(site) = found else {
                    ok = false;
                    break;
                };
                if sites.len() >= PER_ALIAS {
                    ok = false;
                    break;
                }
                sites.push(site);
            }
            self.count = self.count.saturating_add(sites.len());
            if self.count > MAX_SITES {
                self.overflow = true;
                return;
            }
            self.imports.push(Imported {
                file: file.path.clone(),
                binding: binding.clone(),
                sites: ok.then_some(sites),
            });
        }
    }
    pub(crate) fn apply(
        self,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        modules: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        if self.overflow {
            return BTreeMap::new();
        }
        let known: BTreeMap<_, _> = files.iter().map(|f| (f.path.as_str(), f)).collect();
        let mut grouped: BTreeMap<(String, String), Vec<(&str, Site)>> = BTreeMap::new();
        let mut veto = BTreeSet::new();
        for imported in &self.imports {
            let Some(provider) =
                direct_module(&known, paths, &imported.file, &imported.binding.module)
            else {
                continue;
            };
            if imported.binding.name == "*" {
                veto.extend(
                    self.providers
                        .iter()
                        .filter(|(p, _)| p == &provider)
                        .cloned(),
                );
                continue;
            }
            let owner = (provider, imported.binding.name.clone());
            if !self.providers.contains(&owner)
                || !modules
                    .0
                    .get(&owner.0)
                    .is_some_and(|m| m.exports_own_name(&owner.1))
            {
                continue;
            }
            if covered.contains(owner.0.as_str()) || covered.contains(imported.file.as_str()) {
                veto.insert(owner);
                continue;
            }
            match &imported.sites {
                Some(sites) => grouped
                    .entry(owner)
                    .or_default()
                    .extend(sites.iter().cloned().map(|s| (imported.file.as_str(), s))),
                None => {
                    veto.insert(owner);
                }
            }
        }
        let mut out: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        for (owner, sites) in grouped {
            if veto.contains(&owner) || sites.len() > PER_ALIAS * 2 {
                continue;
            }
            for (file, emission) in sites.iter().filter(|(_, s)| !s.registration) {
                let mut registrations: BTreeMap<&str, Vec<(&str, &Site)>> = BTreeMap::new();
                for (p, s) in sites
                    .iter()
                    .filter(|(_, s)| s.registration && s.key == emission.key)
                {
                    registrations.entry(&s.id).or_default().push((*p, s));
                }
                for rows in registrations.into_values() {
                    let [(registered, registration)] = rows.as_slice() else {
                        continue;
                    };
                    let (Some(f), Some(r)) = (known.get(file), known.get(registered)) else {
                        continue;
                    };
                    if !f.nodes.iter().any(|n| n.id == emission.id)
                        || !r.nodes.iter().any(|n| n.id == registration.id)
                    {
                        continue;
                    }
                    let mut metadata = json!({"synthesizedBy":"ts-singleton-event","registrationExecutionVerified":false,"registrationLine":registration.line,"registrationColumn":registration.col});
                    if f.source.is_some()
                        && r.source.is_some()
                        && cg_core::display_source_allowed(file, &f.language)
                        && cg_core::display_source_allowed(registered, &r.language)
                    {
                        metadata["eventKey"] = json!(emission.key);
                    }
                    out.entry((*file).into()).or_default().push(Edge {
                        source: emission.id.clone(),
                        target: registration.id.clone(),
                        kind: "possible_event_callback".into(),
                        line: Some(emission.line),
                        column: Some(emission.col),
                        provenance: "heuristic".into(),
                        metadata,
                    });
                }
            }
        }
        out
    }
}
fn direct_module(
    known: &BTreeMap<&str, &GraphFile>,
    paths: &Paths,
    from: &str,
    spec: &str,
) -> Option<String> {
    if !(spec.starts_with("./") || spec.starts_with("../")) || spec.contains(['\\', '\0', ':']) {
        return None;
    }
    let base = crate::resolution::norm(&Path::new(from).parent()?.join(spec))?;
    let selected = paths.module(from, spec)?;
    let mut possible = BTreeSet::new();
    if known.contains_key(base.as_str()) {
        possible.insert(base.clone());
    }
    for ext in ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs", "ets"] {
        for candidate in [format!("{base}.{ext}"), format!("{base}/index.{ext}")] {
            if known.contains_key(candidate.as_str()) {
                possible.insert(candidate);
            }
        }
    }
    for (from, to) in [
        (".js", &[".ts", ".tsx"][..]),
        (".jsx", &[".tsx"][..]),
        (".mjs", &[".mts"][..]),
        (".cjs", &[".cts"][..]),
    ] {
        if let Some(stem) = base.strip_suffix(from) {
            for suffix in to {
                let candidate = format!("{stem}{suffix}");
                if known.contains_key(candidate.as_str()) {
                    possible.insert(candidate);
                }
            }
        }
    }
    (possible.len() == 1 && possible.contains(&selected)).then_some(selected)
}
/// Candidate edits (including addition/removal of the first matching relation)
/// must leave the small ordinary source-free replay path.
pub(crate) fn requires_full(root: Node<'_>, s: &str) -> bool {
    let Some(nodes) = walk(root) else {
        return true;
    };
    nodes.iter().copied().any(|n| {
        matches!(n.kind(), "member_expression" | "method_definition")
            && field(
                n,
                if n.kind() == "member_expression" {
                    "property"
                } else {
                    "name"
                },
            )
            .is_some_and(|v| matches!(txt(v, s), "on" | "emit"))
    })
}
