//! Source-qualified Java imported static method-reference values. This proves
//! an ordinary declaration in the admitted conventional source set, not actual
//! JVM classpath, overload dispatch, callback invocation, or runtime behavior.
use super::{kids, point, text, Ast, Edge, GraphFile, Unit};
use cg_core::{Node, Reference};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const MAX_FILES: usize = 4096;
const MAX_TYPES: usize = 32_768;
const MAX_SOURCE: usize = 128 * 1024;
const MAX_MEMBERS: usize = 128;

#[derive(Default)]
pub(super) struct Callbacks {
    files: usize,
    opaque: bool,
    census: BTreeMap<String, usize>,
    paths: BTreeMap<String, usize>,
    units: BTreeMap<String, Proof>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    IntConsumer,
    Runnable,
}
impl Context {
    fn jdk(self) -> &'static str {
        match self {
            Self::IntConsumer => "java.util.function.IntConsumer",
            Self::Runnable => "java.lang.Runnable",
        }
    }
    fn short(self) -> &'static str {
        match self {
            Self::IntConsumer => "IntConsumer",
            Self::Runnable => "Runnable",
        }
    }
}
struct Proof {
    root: String,
    package: String,
    fq: String,
    methods: BTreeMap<String, (Context, String)>,
    sites: Vec<Site>,
}
struct Site {
    raw: Reference,
    provider: String,
    member: String,
    context: Context,
}

fn one<T>(mut it: impl Iterator<Item = T>) -> Option<T> {
    let v = it.next()?;
    it.next().is_none().then_some(v)
}
fn ident(s: &str) -> bool {
    let mut bytes = s.bytes();
    bytes
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn path_name(s: &str) -> bool {
    !s.is_empty() && s.split('.').all(ident)
}
fn field<'s>(n: Ast<'_>, k: &str, s: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(k)?, s))
}
fn modifiers(n: Ast<'_>, allowed: &[&str], required: &[&str]) -> bool {
    let Some(m) = kids(n).find(|c| c.kind() == "modifiers") else {
        return required.is_empty();
    };
    let actual: Vec<_> = (0..m.child_count())
        .filter_map(|i| m.child(i))
        .filter(|n| !n.is_extra())
        .map(|n| n.kind())
        .collect();
    actual.iter().all(|k| allowed.contains(k)) && required.iter().all(|k| actual.contains(k))
}
fn conventional_root(path: &str, pkg: &str, name: &str) -> Option<String> {
    let tail = format!("src/main/java/{}/{}.java", pkg.replace('.', "/"), name);
    if path == tail {
        return Some(String::new());
    }
    let root = path.strip_suffix(&tail)?.strip_suffix('/')?;
    (!root.is_empty()
        && root
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != ".."))
    .then(|| root.to_owned())
}
fn owned(graph: &GraphFile, n: &Node, parent: &str) -> bool {
    graph.nodes.iter().filter(|x| x.id == n.id).count() == 1
        && graph
            .edges
            .iter()
            .filter(|e| e.kind == "contains" && e.target == n.id)
            .count()
            == 1
        && graph
            .edges
            .iter()
            .any(|e| e.kind == "contains" && e.source == parent && e.target == n.id)
}
fn anchor<'a>(
    graph: &'a GraphFile,
    n: Ast<'_>,
    src: &str,
    kind: &str,
    q: &str,
    parent: &str,
) -> Option<&'a Node> {
    let name = field(n, "name", src)?;
    let (line, col) = point(n, src);
    let symbol = one(graph.nodes.iter().filter(|v| {
        v.kind == kind
            && v.name == name
            && v.qualified_name == q
            && v.file_path == graph.path
            && v.language == "java"
            && (v.start_line, v.start_column) == (line, col)
            && v.end_line == n.end_position().row as u32 + 1
    }))?;
    owned(graph, symbol, parent).then_some(symbol)
}
fn void_method(m: Ast<'_>, s: &str) -> bool {
    m.kind() == "method_declaration"
        && m.child_by_field_name("type")
            .is_some_and(|n| n.kind() == "void_type" && text(n, s) == "void")
        && m.child_by_field_name("body").is_some()
        && ["type_parameters", "dimensions"]
            .iter()
            .all(|k| m.child_by_field_name(k).is_none())
        && !kids(m).any(|n| matches!(n.kind(), "throws" | "annotation" | "marker_annotation"))
}
fn single_parameter(m: Ast<'_>) -> Option<Ast<'_>> {
    let p = one(kids(m.child_by_field_name("parameters")?))?;
    (p.kind() == "formal_parameter"
        && p.child_by_field_name("dimensions").is_none()
        && !kids(p).any(|n| n.kind() == "modifiers")
        && p.child_by_field_name("name")?.kind() == "identifier")
        .then_some(p)
}
fn niladic(m: Ast<'_>) -> bool {
    m.child_by_field_name("parameters")
        .is_some_and(|n| kids(n).next().is_none())
}
fn provider_signature(m: Ast<'_>, s: &str) -> Option<Context> {
    if !void_method(m, s) || !modifiers(m, &["public", "static"], &["public", "static"]) {
        return None;
    }
    if niladic(m) {
        return Some(Context::Runnable);
    }
    let p = single_parameter(m)?;
    let ty = p.child_by_field_name("type")?;
    (ty.kind() == "integral_type" && text(ty, s) == "int").then_some(Context::IntConsumer)
}
fn register_signature(m: Ast<'_>, u: &Unit<'_>) -> bool {
    void_method(m, u.src)
        && modifiers(
            m,
            &["public", "private", "protected", "static"],
            &["static"],
        )
        && single_parameter(m)
            .and_then(|p| p.child_by_field_name("type"))
            .is_some_and(|ty| ty.kind() == "type_identifier" && text(ty, u.src) == "IntConsumer")
        && u.imports.get("IntConsumer") == Some(&Context::IntConsumer.jdk())
}
fn shadows<'s>(body: Ast<'_>, s: &'s str) -> Option<BTreeSet<&'s str>> {
    let mut names = BTreeSet::new();
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        // Unproved nested scopes, patterns and generic declarations can hide
        // or alter a type name even when the candidate statement looks simple.
        if matches!(
            n.kind(),
            "class_declaration"
                | "interface_declaration"
                | "record_declaration"
                | "enum_declaration"
                | "annotation_type_declaration"
                | "type_parameter"
                | "lambda_expression"
                | "record_pattern"
                | "record_pattern_component"
        ) {
            return None;
        }
        if matches!(
            n.kind(),
            "method_declaration"
                | "constructor_declaration"
                | "formal_parameter"
                | "spread_parameter"
                | "catch_formal_parameter"
                | "variable_declarator"
                | "enhanced_for_statement"
                | "resource"
                | "type_pattern"
        ) {
            names.insert(field(n, "name", s)?);
        }
        stack.extend(kids(n));
    }
    Some(names)
}
fn method_reference<'s, 'tree>(
    source: Ast<'tree>,
    u: &Unit<'s>,
    shadows: &BTreeSet<&str>,
) -> Option<(&'s str, &'s str, Ast<'tree>)> {
    if source.kind() != "method_reference" {
        return None;
    }
    let pair: Vec<_> = kids(source).collect();
    let [base, member] = pair.as_slice() else {
        return None;
    };
    if !matches!(base.kind(), "identifier" | "type_identifier") || member.kind() != "identifier" {
        return None;
    }
    let name = text(*base, u.src);
    let action = text(*member, u.src);
    if !ident(name)
        || !ident(action)
        || shadows.contains(name)
        || text(source, u.src) != format!("{name}::{action}")
    {
        return None;
    }
    Some((name, action, *member))
}
fn site<'s>(
    graph: &GraphFile,
    owner: &Node,
    m: Ast<'_>,
    u: &Unit<'s>,
    shadows: &BTreeSet<&str>,
    methods: &BTreeMap<&str, Vec<Ast<'_>>>,
) -> Option<Site> {
    if !void_method(m, u.src)
        || !niladic(m)
        || !modifiers(m, &["public", "private", "protected", "static"], &[])
    {
        return None;
    }
    let stmt = one(kids(m.child_by_field_name("body")?))?;
    let (reference, context) = match stmt.kind() {
        "expression_statement" => {
            let call = one(kids(stmt))?;
            if call.kind() != "method_invocation"
                || call.child_by_field_name("object").is_some()
                || call.child_by_field_name("type_arguments").is_some()
            {
                return None;
            }
            let [register] = methods.get(field(call, "name", u.src)?)?.as_slice() else {
                return None;
            };
            if !register_signature(*register, u) {
                return None;
            }
            (
                one(kids(call.child_by_field_name("arguments")?))?,
                Context::IntConsumer,
            )
        }
        "local_variable_declaration" => {
            let ty = stmt.child_by_field_name("type")?;
            if ty.kind() != "type_identifier"
                || text(ty, u.src) != "Runnable"
                || u.imports
                    .get("Runnable")
                    .is_some_and(|p| *p != Context::Runnable.jdk())
                || kids(stmt).any(|n| n.kind() == "modifiers")
            {
                return None;
            }
            let d = one(kids(stmt).filter(|n| n.kind() == "variable_declarator"))?;
            if d.child_by_field_name("dimensions").is_some() {
                return None;
            }
            (d.child_by_field_name("value")?, Context::Runnable)
        }
        _ => return None,
    };
    if shadows.contains(context.short()) {
        return None;
    }
    let (base, member, token) = method_reference(reference, u, shadows)?;
    let imported = *u.imports.get(base)?;
    let (pkg, _) = imported.rsplit_once('.')?;
    if pkg == u.package {
        return None;
    }
    let (line, column) = point(token, u.src);
    let spelling = format!("{base}::{member}");
    let r = one(graph.references.iter().filter(|r| {
        r.reference_kind == "function_ref"
            && r.reference_name == spelling
            && r.from_node_id == owner.id
            && (r.line, r.column) == (line, column)
    }))?;
    if r.scip_symbol.is_some()
        || !r.candidates.is_empty()
        || r.source_file_path
            .as_deref()
            .is_some_and(|p| p != graph.path)
    {
        return None;
    }
    Some(Site {
        raw: r.clone(),
        provider: imported.into(),
        member: member.into(),
        context,
    })
}
fn proof(graph: &GraphFile, root: Ast<'_>, src: &str) -> Option<Proof> {
    if !graph.diagnostics.is_empty() || src.len() > MAX_SOURCE {
        return None;
    }
    let u = Unit::new(root, src)?;
    if !path_name(u.package)
        || u.imports.values().any(|p| !path_name(p))
        || kids(root)
            .filter(|n| n.kind() == "package_declaration")
            .count()
            != 1
        || kids(root)
            .filter(|n| n.kind() == "import_declaration")
            .count()
            != u.imports.len()
    {
        return None;
    }
    let class =
        one(kids(root)
            .filter(|n| !matches!(n.kind(), "package_declaration" | "import_declaration")))?;
    if class.kind() != "class_declaration"
        || !modifiers(class, &["public", "final"], &["public"])
        || ["superclass", "interfaces", "type_parameters", "permits"]
            .iter()
            .any(|k| class.child_by_field_name(k).is_some())
    {
        return None;
    }
    let name = field(class, "name", src)?;
    if !ident(name) || u.imports.contains_key(name) {
        return None;
    }
    let root_path = conventional_root(&graph.path, u.package, name)?;
    let file = one(graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == graph.path))?;
    let ns = one(graph.nodes.iter().filter(|n| {
        n.kind == "namespace"
            && n.name == u.package
            && n.qualified_name == u.package
            && n.file_path == graph.path
    }))?;
    if !owned(graph, ns, &file.id) {
        return None;
    }
    let q = format!("{}::{name}", u.package);
    let class_symbol = anchor(graph, class, src, "class", &q, &ns.id)?;
    let body = class.child_by_field_name("body")?;
    let shadowed = shadows(body, src)?;
    let mut methods = BTreeMap::<&str, Vec<Ast<'_>>>::new();
    if kids(body).count() > MAX_MEMBERS {
        return None;
    }
    for m in kids(body).filter(|n| n.kind() == "method_declaration") {
        methods.entry(field(m, "name", src)?).or_default().push(m);
    }
    let mut out = Proof {
        root: root_path,
        package: u.package.into(),
        fq: format!("{}.{name}", u.package),
        methods: BTreeMap::new(),
        sites: Vec::new(),
    };
    for (name, group) in &methods {
        let [m] = group.as_slice() else {
            continue;
        };
        let Some(symbol) = anchor(
            graph,
            *m,
            src,
            "method",
            &format!("{q}::{name}"),
            &class_symbol.id,
        ) else {
            continue;
        };
        if let Some(context) = provider_signature(*m, src) {
            out.methods
                .insert((*name).into(), (context, symbol.id.clone()));
        }
        if let Some(site) = site(graph, symbol, *m, &u, &shadowed, &methods) {
            out.sites.push(site);
        }
    }
    Some(out)
}
fn scoped(
    path: &str,
    root: &str,
    scopes: &BTreeMap<String, String>,
    unmarked: &BTreeSet<String>,
) -> bool {
    match scopes.get(path) {
        Some(scope) => scope == &format!("{root}\0main"),
        None => root.is_empty() && unmarked.contains(path),
    }
}
impl Callbacks {
    pub(super) fn invalidate(&mut self) {
        self.opaque = true;
    }
    pub(super) fn preflight(&mut self, graph: &GraphFile, src: &str) {
        if self.opaque {
            return;
        }
        // Java translates Unicode escapes before lexical analysis, including
        // inside apparent comments. Raw CST cannot certify absence here.
        if !graph.diagnostics.is_empty() || src.len() > MAX_SOURCE || src.contains("\\u") {
            self.invalidate();
            return;
        }
        self.files += 1;
        if self.files > MAX_FILES {
            self.invalidate();
            return;
        }
        *self
            .paths
            .entry(graph.path.to_ascii_lowercase())
            .or_default() += 1;
    }
    fn census(&mut self, root: Ast<'_>, src: &str) -> Option<()> {
        // Count actual top-level CST declarations, including record/annotation
        // forms that the ordinary graph extractor may deliberately omit.
        let mut packages = kids(root).filter(|n| n.kind() == "package_declaration");
        let pkg = if let Some(p) = packages.next() {
            if packages.next().is_some() {
                return None;
            }
            let n =
                one(kids(p).filter(|n| matches!(n.kind(), "identifier" | "scoped_identifier")))?;
            let name = text(n, src);
            if !path_name(name) {
                return None;
            }
            Some(name)
        } else {
            None
        };
        for n in kids(root) {
            match n.kind() {
                "package_declaration" | "import_declaration" => continue,
                "class_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
                | "annotation_type_declaration" => {}
                // Unknown or modular declaration authority is outside this
                // conventional, non-classpath profile.
                _ => return None,
            }
            let name = field(n, "name", src)?;
            if !ident(name) {
                return None;
            }
            // Default-package types cannot compete for a qualified import or
            // named package's implicit SAM binding.
            let Some(pkg) = pkg else {
                continue;
            };
            let key = format!("{pkg}.{name}");
            if self.census.len() >= MAX_TYPES && !self.census.contains_key(&key) {
                return None;
            }
            *self.census.entry(key).or_default() += 1;
        }
        Some(())
    }
    pub(super) fn scan(&mut self, graph: &GraphFile, root: Ast<'_>, src: &str) {
        if self.opaque {
            return;
        }
        if self.census(root, src).is_none() {
            self.invalidate();
            return;
        }
        if let Some(u) = proof(graph, root, src) {
            if self.units.insert(graph.path.clone(), u).is_some() {
                self.invalidate();
            }
        }
    }
    pub(super) fn apply(
        self,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        scopes: &BTreeMap<String, String>,
        unmarked: &BTreeSet<String>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        if self.opaque {
            return out;
        }
        let graphs: BTreeMap<_, _> = files
            .iter()
            .filter(|f| f.language == "java")
            .map(|f| (f.path.as_str(), f))
            .collect();
        let unique = |fq: &str| self.census.get(fq) == Some(&1);
        let admitted = |path: &str, u: &Proof| {
            self.paths.get(&path.to_ascii_lowercase()) == Some(&1)
                && !covered.contains(path)
                && unique(&u.fq)
                && scoped(path, &u.root, scopes, unmarked)
        };
        let definitions = self
            .units
            .iter()
            .map(|(p, u)| (u.fq.as_str(), (p, u)))
            .collect::<BTreeMap<_, _>>();
        for (src, u) in &self.units {
            if !admitted(src, u) {
                continue;
            }
            let Some(source) = graphs.get(src.as_str()) else {
                continue;
            };
            for site in &u.sites {
                let Some((dst, provider)) = definitions.get(site.provider.as_str()) else {
                    continue;
                };
                if src.as_str() == dst.as_str()
                    || u.root != provider.root
                    || !admitted(dst, provider)
                    || self.census.contains_key(&format!(
                        "{}.{}",
                        u.package,
                        site.provider.rsplit('.').next().unwrap_or("")
                    ))
                    || self
                        .census
                        .contains_key(&format!("{}.{}", u.package, site.context.short()))
                    || self.census.contains_key(site.context.jdk())
                    || source.references.iter().filter(|r| **r == site.raw).count() != 1
                    || source
                        .nodes
                        .iter()
                        .filter(|n| n.id == site.raw.from_node_id && n.kind == "method")
                        .count()
                        != 1
                {
                    continue;
                }
                let Some((context, target)) = provider.methods.get(&site.member) else {
                    continue;
                };
                if *context != site.context
                    || graphs.get(dst.as_str()).is_none_or(|f| {
                        f.nodes
                            .iter()
                            .filter(|n| {
                                n.id == *target && n.kind == "method" && n.file_path == dst.as_str()
                            })
                            .count()
                            != 1
                    })
                {
                    continue;
                }
                out.entry(src.clone()).or_default().push(Edge {
                    source:site.raw.from_node_id.clone(),target:target.clone(),kind:"references".into(),
                    line:Some(site.raw.line),column:Some(site.raw.column),provenance:"heuristic".into(),
                    metadata:json!({"basis":"java-imported-static-callback","fnRef":true,"refKey":crate::resolution::callback_key(&site.raw),"runtimeVerified":false,"classpathVerified":false}),
                });
            }
        }
        out
    }
}
