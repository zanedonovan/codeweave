//! Source-only C# instance/extension declaration navigation for one exact property receiver.
//! A small closed admitted namespace census, not assembly or runtime resolution.
use super::{f, kids, position, scopes, t, N};
use super::type_slots::qualified::Rows;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SOURCE: usize = 256 * 1024;
const MAX_AST: usize = 32_768;
const MAX_ADMITTED: usize = 4096;
const MAX_SCOPE_FILES: usize = 256;
const MAX_SCOPE_FACTS: usize = 8192;
const MAX_ACTIVE_SCOPES: usize = 32;
pub(super) const MAX_TOTAL_FACTS: usize = 32768;

fn word(s: &str) -> bool {
    let mut chars = s.bytes();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && s.len() <= 128
}
fn ident<'s>(n: N<'_>, s: &'s str) -> Option<&'s str> {
    (n.kind() == "identifier" && word(t(n, s))).then(|| t(n, s))
}
fn name<'s>(n: N<'_>, s: &'s str) -> Option<&'s str> {
    ident(f(n, "name")?, s)
}
fn modifiers<'s>(n: N<'_>, s: &'s str) -> Vec<&'s str> {
    kids(n).filter(|n| n.kind() == "modifier").map(|n| t(n, s)).collect()
}
fn plain_fields(n: N<'_>, expected: &[N<'_>]) -> bool {
    kids(n).filter(|n| n.kind() != "modifier").eq(expected.iter().copied())
}
fn only<T>(mut xs: impl Iterator<Item = T>) -> Option<T> {
    let first = xs.next()?;
    xs.next().is_none().then_some(first)
}
fn qualified(n: N<'_>, s: &str) -> Option<String> {
    if n.kind() != "qualified_name" {
        return None;
    }
    let ns = ident(f(n, "qualifier")?, s)?;
    let ty = name(n, s)?;
    let spelling = format!("{ns}.{ty}");
    (t(n, s) == spelling).then_some(spelling)
}
fn leaf(fq: &str) -> Option<&str> {
    fq.split_once('.').map(|(_, leaf)| leaf)
}

struct Evidence<'a> {
    graph: &'a GraphFile,
    rows: Rows<'a>,
}
impl<'a> Evidence<'a> {
    fn row(&self, n: N<'_>, s: &str, kind: &str, qn: &str, parent: &str) -> Option<&'a Node> {
        only(self.graph.nodes.iter().filter(|r| {
            r.kind == kind
                && r.qualified_name == qn
                && self.rows.exact(&r.id, n, s)
                && self.rows.parent(&r.id).is_some_and(|p| p.id == parent)
        })).filter(|r| self.rows.node(&r.id).is_some())
    }
    fn reference(&self, from: &str, kind: &str, spelling: &str, n: N<'_>, s: &str) -> bool {
        let (line, col) = position(n, s);
        only(self.graph.references.iter().filter(|r| {
            r.from_node_id == from
                && r.reference_kind == kind
                && r.reference_name == spelling
                && (r.line, r.column) == (line, col)
        })).is_some_and(|r| self.rows.reference(r))
    }
}

struct Property {
    name: String,
    receiver: String,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgShape {
    Niladic,
    Int32Literal,
}
impl ArgShape {
    fn annotate(self, mut metadata: serde_json::Value) -> serde_json::Value {
        // The established niladic certificate and its metadata remain exact.
        if self == Self::Int32Literal {
            metadata["argumentShape"] = serde_json::json!("int32-literal-decimal");
        }
        metadata
    }
}
struct Extension {
    receiver: String,
    arguments: ArgShape,
}
struct Method {
    name: String,
    id: String,
    extension: Option<Extension>,
    instance: Option<ArgShape>,
}
struct Class {
    fq: String,
    sealed: bool,
    static_class: bool,
    member_names: Vec<String>,
    properties: Vec<Property>,
    methods: Vec<Method>,
}
struct Site {
    owner: String,
    class_type: String,
    property: String,
    member: String,
    arguments: ArgShape,
    line: u32,
    column: u32,
}
pub(super) struct Unit {
    namespace: String,
    import: Option<String>,
    classes: Vec<Class>,
    sites: Vec<Site>,
}
impl Unit {
    pub(super) fn from(g: &GraphFile, s: &str, root: N<'_>) -> Option<Self> {
        if s.len() > MAX_SOURCE || s.contains("\\u") || s.contains("\\U")
            || s.contains('\u{feff}')
        {
            return None;
        }
        let mut todo = vec![root];
        let mut visited = 0usize;
        while let Some(n) = todo.pop() {
            visited += 1;
            if visited > MAX_AST || n.kind().starts_with("preproc_")
                || n.kind() == "extern_alias_directive"
                || (n.kind() == "using_directive" && n.parent() != Some(root))
            {
                return None;
            }
            todo.extend(kids(n));
        }

        // Initial profile: one plain block namespace, optionally one explicit
        // single-name compilation-unit import. No global/file/nested scopes.
        let top: Vec<_> = kids(root).collect();
        let (import_node, ns) = match top.as_slice() {
            [ns] => (None, *ns),
            [u, ns] if u.kind() == "using_directive" => (Some(*u), *ns),
            _ => return None,
        };
        if ns.kind() != "namespace_declaration" {
            return None;
        }
        let namespace = name(ns, s)?;
        let body = f(ns, "body")?;
        if body.kind() != "declaration_list" || !plain_fields(ns, &[f(ns, "name")?, body]) {
            return None;
        }
        let evidence = Evidence { graph: g, rows: Rows::from(g)? };
        let file = only(g.nodes.iter().filter(|n| n.kind == "file"))?;
        let ns_row = evidence.row(ns, s, "namespace", namespace, &file.id)?;
        let import = if let Some(u) = import_node {
            let leaf = only(kids(u))?;
            let imported = ident(leaf, s)?;
            // Exact source shape; excludes aliases, static/global/unsafe and
            // comments, while the actual raw namespace ownership is retained.
            if t(u, s) != format!("using {imported};")
                || imported == namespace
                || !evidence.reference(&ns_row.id, "imports", imported, u, s)
                || evidence.row(u, s, "import", &format!("{namespace}::{imported}"), &ns_row.id)?
                    .signature.as_deref() != Some(t(u, s))
            {
                return None;
            }
            Some(imported.to_owned())
        } else {
            None
        };
        let mut unit = Self { namespace: namespace.into(), import, classes: Vec::new(), sites: Vec::new() };
        for decl in kids(body) {
            // Complete simple-type census for participating files only.
            // Unsupported declarations make the file opaque, never invisible.
            if decl.kind() != "class_declaration" {
                return None;
            }
            let class_name = name(decl, s)?;
            let members = f(decl, "body")?;
            if !plain_fields(decl, &[f(decl, "name")?, members]) {
                return None;
            }
            let mods = modifiers(decl, s);
            let (sealed, static_class) = match mods.as_slice() {
                ["public", "sealed"] | ["sealed", "public"] => (true, false),
                ["public", "static"] | ["static", "public"] => (false, true),
                ["public"] => (false, false),
                _ => return None,
            };
            let fq = format!("{namespace}.{class_name}");
            let qn = format!("{namespace}::{class_name}");
            let class_row = evidence.row(decl, s, "class", &qn, &ns_row.id)?;
            if class_row.metadata["visibility"] != "public" {
                return None;
            }
            let mut class = Class { fq, sealed, static_class, member_names: Vec::new(), properties: Vec::new(), methods: Vec::new() };
            for m in kids(members) {
                let member = name(m, s)?;
                class.member_names.push(member.to_owned());
                match m.kind() {
                    "property_declaration" => {
                        if sealed && unit.import.is_none() {
                            if let Some(p) = property(&evidence, namespace, &qn, &class_row.id, m, s) {
                                class.properties.push(p);
                            }
                        }
                    }
                    "method_declaration" => {
                        let row = evidence.row(m, s, "method", &format!("{qn}::{member}"), &class_row.id)?;
                        let extension = if static_class && unit.import.is_none() {
                            extension_method(&evidence, &row.id, m, s)
                        } else {
                            None
                        };
                        let instance = if sealed && unit.import.is_none() {
                            direct_instance_method(m, s, row)
                        } else {
                            None
                        };
                        class.methods.push(Method {
                            name: member.into(), id: row.id.clone(),
                            extension, instance,
                        });
                        if sealed {
                            // Explicitly qualified parameter types need no import
                            // for an ordinary direct instance declaration.
                            collect_calls(&evidence, m, s, &row.id, &mut unit.sites);
                        }
                    }
                    // Ordinary constructors are not extension candidates.
                    "constructor_declaration" => {}
                    // Unknown/nested members can introduce a competing name.
                    _ => return None,
                }
            }
            unit.classes.push(class);
        }
        (unit.facts() <= MAX_SCOPE_FACTS).then_some(unit)
    }

    pub(super) fn facts(&self) -> usize {
        self.classes.len() + self.sites.len() + self.classes.iter().map(|c| c.member_names.len()).sum::<usize>()
    }
}

fn property(e: &Evidence<'_>, ns: &str, qn: &str, owner: &str, n: N<'_>, s: &str) -> Option<Property> {
    let prop = name(n, s)?;
    let ty = f(n, "type")?;
    let receiver = ident(ty, s)?;
    let accessors = f(n, "accessors")?;
    if modifiers(n, s) != ["public"] || f(n, "value").is_some()
        || !plain_fields(n, &[ty, f(n, "name")?, accessors])
    {
        return None;
    }
    let access: Vec<_> = kids(accessors).collect();
    if access.len() != 2 || !access.iter().all(|n| n.kind() == "accessor_declaration"
        && f(*n, "body").is_none() && kids(*n).next().is_none())
        || access.iter().filter_map(|n| f(*n, "name").map(|n| t(n, s))).collect::<Vec<_>>() != ["get", "set"]
    {
        return None;
    }
    let row = e.row(n, s, "property", &format!("{qn}::{prop}"), owner)?;
    if row.metadata["isStatic"] != false || row.metadata["visibility"] != "public"
        || !e.reference(&row.id, "references", receiver, ty, s)
    {
        return None;
    }
    Some(Property { name: prop.into(), receiver: format!("{ns}.{receiver}") })
}

fn method_parameters<'t>(n: N<'t>, s: &str, expected_modifiers: &[&str]) -> Option<N<'t>> {
    let returns = f(n, "returns")?;
    let params = f(n, "parameters")?;
    let body = f(n, "body")?;
    if t(returns, s) != "void" || body.kind() != "block"
        || !plain_fields(n, &[returns, f(n, "name")?, params, body])
        || modifiers(n, s) != expected_modifiers
    {
        return None;
    }
    Some(params)
}

fn plain_parameter<'t>(param: N<'t>, s: &str, expected_modifiers: &[&str]) -> Option<(N<'t>, N<'t>)> {
    let ty = f(param, "type")?;
    let name = f(param, "name")?;
    if param.kind() != "parameter" || !plain_fields(param, &[ty, name])
        || modifiers(param, s) != expected_modifiers
    {
        return None;
    }
    ident(name, s)?;
    Some((ty, name))
}

fn int32_parameter<'t>(param: N<'t>, s: &str) -> Option<N<'t>> {
    let (ty, name) = plain_parameter(param, s, &[])?;
    // The reserved primitive keyword is source-proven. The raw extractor
    // deliberately does not emit a reference for predefined types.
    (ty.kind() == "predefined_type" && t(ty, s) == "int").then_some(name)
}

/// Narrow declaration profile, independent of extension eligibility.
fn direct_instance_method(n: N<'_>, s: &str, row: &Node) -> Option<ArgShape> {
    let params = method_parameters(n, s, &["public"])?;
    if row.metadata["visibility"] != "public" || row.metadata["isStatic"] != false {
        return None;
    }
    let parameters: Vec<_> = kids(params).collect();
    match parameters.as_slice() {
        [] => Some(ArgShape::Niladic),
        [arg] => int32_parameter(*arg, s).map(|_| ArgShape::Int32Literal),
        _ => None,
    }
}

fn extension_method(e: &Evidence<'_>, id: &str, n: N<'_>, s: &str) -> Option<Extension> {
    let params = method_parameters(n, s, &["public", "static"])?;
    let parameters: Vec<_> = kids(params).collect();
    let (receiver, argument) = match parameters.as_slice() {
        [receiver] => (*receiver, None),
        [receiver, argument] => (*receiver, Some(*argument)),
        _ => return None,
    };
    let (ty, receiver_name) = plain_parameter(receiver, s, &["this"])?;
    let fq = qualified(ty, s)?;
    let arguments = if let Some(argument) = argument {
        let name = int32_parameter(argument, s)?;
        if t(name, s) == t(receiver_name, s) {
            return None;
        }
        ArgShape::Int32Literal
    } else {
        ArgShape::Niladic
    };
    let row = e.rows.node(id)?;
    (row.metadata["isStatic"] == true && row.metadata["visibility"] == "public"
        && e.reference(id, "references", leaf(&fq)?, ty, s)).then_some(Extension { receiver: fq, arguments })
}

fn call_arguments(args: N<'_>, s: &str) -> Option<ArgShape> {
    let mut arguments = kids(args);
    let Some(argument) = arguments.next() else { return Some(ArgShape::Niladic) };
    if arguments.next().is_some() || argument.kind() != "argument" || f(argument, "name").is_some() {
        return None;
    }
    let literal = only(kids(argument))?;
    let spelling = t(literal, s);
    // Anonymous ref/out/in tokens, named arguments, casts, signs, suffixes,
    // separators and other radices are not the reviewed decimal token.
    (literal.kind() == "integer_literal" && t(argument, s) == spelling
        && !spelling.is_empty() && spelling.len() <= 10
        && spelling.bytes().all(|b| b.is_ascii_digit())
        && spelling.parse::<i32>().is_ok()).then_some(ArgShape::Int32Literal)
}

fn call_shape<'t, 's>(stmt: N<'t>, parameter: &str, s: &'s str) -> Option<(N<'t>, &'s str, &'s str, &'s str, ArgShape)> {
    if stmt.kind() != "expression_statement" {
        return None;
    }
    let call = only(kids(stmt))?;
    let select = f(call, "function")?;
    let args = f(call, "arguments")?;
    if call.kind() != "invocation_expression" || select.kind() != "member_access_expression"
        || args.kind() != "argument_list"
    {
        return None;
    }
    let outer = name(select, s)?;
    let inner = f(select, "expression")?;
    if inner.kind() != "member_access_expression" || ident(f(inner, "expression")?, s)? != parameter {
        return None;
    }
    let prop = name(inner, s)?;
    let spelling = t(select, s);
    (spelling == format!("{parameter}.{prop}.{outer}")).then_some((call, prop, outer, spelling, call_arguments(args, s)?))
}
fn collect_calls(e: &Evidence<'_>, method: N<'_>, s: &str, owner: &str, out: &mut Vec<Site>) {
    let Some((ty, parameter)) = method_parameters(method, s, &["public"])
        .and_then(|params| plain_parameter(only(kids(params))?, s, &[])) else { return };
    let Some(class_type) = qualified(ty, s) else { return };
    let Some(spelling) = leaf(&class_type) else { return };
    let Some(row) = e.rows.node(owner) else { return };
    if row.metadata["isStatic"] != false || row.metadata["visibility"] != "public"
        || !e.reference(owner, "references", spelling, ty, s)
    {
        return;
    }
    // Only direct sequential expression statements of the same shaped
    // parameter.property.member() or one exact int token; no locals,
    // assignments or closures. Unsupported statements withhold this body.
    let Some(body) = f(method, "body") else { return };
    let Some(calls) = kids(body).map(|stmt| call_shape(stmt, t(parameter, s), s)).collect::<Option<Vec<_>>>() else { return };
    if calls.len() > 64 || out.len().saturating_add(calls.len()) > MAX_SCOPE_FACTS {
        return;
    }
    for (call, property, member, full, arguments) in calls {
        if !e.reference(owner, "calls", full, call, s) {
            continue;
        }
        let (line, column) = position(call, s);
        out.push(Site { owner: owner.into(), class_type: class_type.clone(), property: property.into(), member: member.into(), arguments, line, column });
    }
}

fn implicit_object_member(name: &str) -> bool {
    // All CLR System.Object method names, including static/protected
    // members. Even a sealed class with no explicit base inherits Object.
    // The local source census cannot qualify overload or accessibility
    // precedence against these implicit framework declarations.
    matches!(
        name,
        "Equals" | "ReferenceEquals" | "GetHashCode" | "GetType"
            | "ToString" | "MemberwiseClone" | "Finalize"
    )
}

/// A complete same-marker admitted census, including noncandidate declarations.
/// Do not infer the meaning of omitted files, project references or assemblies.
fn resolve(
    units: &[(&str, &Unit)],
    source: &Unit,
    site: &Site,
) -> Option<Edge> {
    let classes = || units.iter().flat_map(|(_, u)| u.classes.iter().map(move |c| (*u, c)));
    let exact = |fq: &str| only(classes().filter(|(_, c)| c.fq == fq));
    let (builder_unit, builder) = exact(&site.class_type)?;
    if !builder.sealed || builder_unit.import.is_some()
        || builder.member_names.iter().filter(|n| n.as_str() == site.property.as_str()).count() != 1
    {
        return None;
    }
    let property = only(builder.properties.iter().filter(|p| p.name == site.property))?;
    let (receiver_unit, receiver) = exact(&property.receiver)?;
    if !receiver.sealed || receiver_unit.import.is_some()
        || implicit_object_member(&site.member)
    {
        return None;
    }
    // Instance members take precedence. Require exactly one independently
    // qualified direct declaration. Unsupported/ambiguous same-name
    // members never fall through to extension lookup.
    let same_name = receiver.member_names.iter().filter(|n| n.as_str() == site.member.as_str()).count();
    if same_name != 0 {
        if same_name != 1 {
            return None;
        }
        let method = only(receiver.methods.iter().filter(|m| m.name == site.member))?;
        if method.instance != Some(site.arguments) {
            return None;
        }
        return Some(Edge {
            source: site.owner.clone(), target: method.id.clone(), kind: "calls".into(),
            line: Some(site.line), column: Some(site.column), provenance: "heuristic".into(),
            metadata: site.arguments.annotate(serde_json::json!({"basis":"csharp-declared-instance-receiver","receiverBinding":"typed-parameter-property",
                "receiverType":property.receiver,"runtimeVerified":false,"classpathVerified":false})),
        });
    }
    let imported = source.import.as_deref()?;
    // The global scope is absent in this profile. A closer same-namespace
    // candidate or imported extension collision must not select a suffix.
    let (unit, provider, method) = only(classes().filter(|(u, c)| {
        c.static_class && (u.namespace == source.namespace || u.namespace == imported)
    }).flat_map(|(u, c)| c.methods.iter().filter(move |m| m.name == site.member).map(move |m| (u, c, m))))?;
    let extension = method.extension.as_ref()?;
    if unit.namespace != imported || unit.import.is_some()
        || extension.receiver != property.receiver || extension.arguments != site.arguments
        || provider.member_names.iter().filter(|n| n.as_str() == site.member.as_str()).count() != 1
    {
        return None;
    }
    Some(Edge {
        source: site.owner.clone(), target: method.id.clone(), kind: "calls".into(),
        line: Some(site.line), column: Some(site.column), provenance: "heuristic".into(),
        metadata: site.arguments.annotate(serde_json::json!({"basis":"csharp-declared-extension-receiver","receiverBinding":"typed-parameter-property",
            "receiverType":property.receiver,"extensionNamespace":imported,
            "runtimeVerified":false,"classpathVerified":false})),
    })
}

pub(super) fn edges(
    all: &BTreeMap<String, super::Unit>,
    scoped: &BTreeMap<String, String>,
    admitted: &BTreeSet<String>,
    omissions: &crate::corpus::CsharpOmissions,
    authority: &crate::corpus::CsharpAuthority,
    covered: &BTreeSet<&str>,
) -> BTreeMap<String, Vec<Edge>> {
    if admitted.len() > MAX_ADMITTED {
        return BTreeMap::new();
    }
    let active: BTreeSet<_> = all.iter()
        .filter(|(_, u)| u.extensions.as_ref().is_some_and(|u| !u.sites.is_empty()))
        .filter_map(|(p, _)| scoped.get(p).map(String::as_str)).collect();
    if active.len() > MAX_ACTIVE_SCOPES {
        return BTreeMap::new();
    }
    let mut result = BTreeMap::<String, Vec<Edge>>::new();
    let mut total = 0usize;
    for scope in active {
        if !scope.starts_with("project:") || !scopes::qualified_scope_name(scope)
            || omissions.affects(scope) || !authority.complete(scope, admitted)
        {
            continue;
        }
        let paths: Vec<_> = admitted.iter().filter(|p| scopes::may_participate(scope, p)).collect();
        if paths.len() > MAX_SCOPE_FILES || paths.iter().any(|p| {
            scoped.get(*p).map(String::as_str) != Some(scope) || covered.contains(p.as_str())
        }) {
            continue;
        }
        let Some(units) = paths.iter().map(|p| Some((p.as_str(), all.get(*p)?.extensions.as_ref()?)))
            .collect::<Option<Vec<_>>>() else { continue };
        let facts: usize = units.iter().map(|(_, u)| u.facts()).sum();
        total = total.saturating_add(facts);
        if total > MAX_TOTAL_FACTS {
            return BTreeMap::new();
        }
        if facts > MAX_SCOPE_FACTS {
            continue;
        }
        let namespaces: BTreeSet<_> = units.iter().map(|(_, u)| u.namespace.as_str()).collect();
        let mut names = BTreeSet::new();
        // Namespace prefix competition and duplicate type declarations make
        // the complete source census unqualified, not candidate tie-breaks.
        if units.iter().flat_map(|(_, u)| &u.classes).any(|c| {
            leaf(&c.fq).is_none_or(|name| namespaces.contains(name)) || !names.insert(&c.fq)
        }) {
            continue;
        }
        for (path, unit) in &units {
            for site in &unit.sites {
                if let Some(edge) = resolve(&units, unit, site) {
                    result.entry((*path).into()).or_default().push(edge);
                }
            }
        }
    }
    result
}

/// Preserve any existing raw or ordinary derived call at the exact source
/// occurrence, including an independently established different target.
pub(crate) fn unclaimed(raw: &[Edge], resolved: &[Edge], links: Vec<Edge>) -> Vec<Edge> {
    let mut selected = Vec::new();
    for link in links {
        if !raw.iter().chain(resolved).chain(&selected).any(|edge| {
            edge.kind == "calls" && edge.source == link.source
                && edge.line == link.line && edge.column == link.column
        }) {
            selected.push(link);
        }
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::*;
    fn call(target: &str, line: u32) -> Edge {
        Edge {
            source: "caller".into(), target: target.into(), kind: "calls".into(),
            line: Some(line), column: Some(12), ..Default::default()
        }
    }
    #[test]
    fn exact_existing_call_site_precedes_extension_candidate() {
        let old = call("old", 5);
        let extension = call("extension", 5);
        let other = call("extension", 6);
        for (raw, resolved) in [(vec![old.clone()], vec![]), (vec![], vec![old.clone()])] {
            assert_eq!(unclaimed(&raw, &resolved, vec![extension.clone(), other.clone(), other.clone()]), vec![other.clone()]);
        }
        let mut reference = old;
        reference.kind = "references".into();
        assert_eq!(unclaimed(&[reference], &[], vec![extension.clone()]), vec![extension]);
    }
}
