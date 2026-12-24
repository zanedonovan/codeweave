//! An explicit Java nominal contract is navigation evidence, not execution.
//! Work from the full current declaration census on every sync: a stable method
//! name after its class drops `implements` is no longer an implementation.
use super::java::Symbols;
use super::{kids, point, text, Ast};
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

// The extended profile is deliberately small. A complete contract (including
// competing methods in its implementation) must fit, not a selected prefix.
const MAX_EXACT_METHODS: usize = 32;
const STEREOTYPES: &[&str] = &[
    "org.springframework.stereotype.Component",
    "org.springframework.stereotype.Service",
    "org.springframework.stereotype.Repository",
    "org.springframework.stereotype.Controller",
];

#[derive(Default)]
pub(super) struct Declarations {
    units: BTreeMap<String, Unit>,
}

#[derive(Default)]
struct Unit {
    // Includes unsupported declarations, otherwise a duplicate may look unique.
    names: Vec<String>,
    package: String,
    imports: BTreeMap<String, String>,
    nominal: Option<Nominal>,
    decl: Option<Decl>,
    opaque: bool,
}
struct Nominal {
    public: bool,
}
struct Decl {
    name: String,
    is_interface: bool,
    base: Option<TypeUse>,
    stereotype: Option<TypeUse>,
    exact: bool,
    members: BTreeMap<String, Vec<Option<Member>>>,
}
struct Member {
    node: String,
    exact: bool,
    returns: TypeUse,
    parameters: Vec<TypeUse>,
    override_use: OverrideUse,
    line: u32,
    col: u32,
}
#[derive(Clone, Copy)]
enum OverrideUse {
    Absent,
    Bare,
    Qualified,
    Duplicate,
}
#[derive(Debug, Clone)]
enum TypeUse {
    Primitive(String),
    Nominal { spelling: String, qualified: String },
}
impl TypeUse {
    fn name(&self) -> &str {
        match self {
            Self::Primitive(s) => s,
            Self::Nominal { qualified, .. } => qualified,
        }
    }
}

fn nominal(k: &str) -> bool {
    matches!(
        k,
        "interface_declaration"
            | "class_declaration"
            | "record_declaration"
            | "enum_declaration"
            | "annotation_type_declaration"
    )
}
fn dotted(s: &str) -> bool {
    s.split('.').all(crate::resolution::ident)
}
fn fq(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.to_owned()
    } else {
        format!("{pkg}.{name}")
    }
}
/// Census by actual identifier components, including names with Java trivia
/// between a package's components. Such source need not itself be eligible.
fn qualified_identifier(n: Ast<'_>, src: &str) -> Option<String> {
    let mut stack = vec![n];
    let mut parts = Vec::new();
    while let Some(c) = stack.pop() {
        match c.kind() {
            "identifier" => {
                let s = text(c, src);
                if !crate::resolution::ident(s) {
                    return None;
                }
                parts.push(s);
            }
            "scoped_identifier" => {
                let children: Vec<_> = kids(c).collect();
                let [a, b] = children.as_slice() else {
                    return None;
                };
                stack.push(*b);
                stack.push(*a);
            }
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("."))
}
fn modifiers(n: Ast<'_>, src: &str, allowed: &[&str]) -> Option<BTreeSet<String>> {
    let Some(m) = kids(n).find(|c| c.kind() == "modifiers") else {
        return Some(BTreeSet::new());
    };
    let mut flags = BTreeSet::new();
    for i in 0..m.child_count() {
        let c = m.child(i)?;
        if c.is_extra() {
            continue;
        }
        let flag = text(c, src);
        if !allowed.contains(&flag) || !flags.insert(flag.to_string()) {
            return None;
        }
    }
    Some(flags)
}
fn scoped_spelling(s: &str, u: &Unit) -> Option<TypeUse> {
    if !dotted(s) {
        return None;
    }
    let qualified = if s.contains('.') {
        s.into()
    } else if let Some(full) = u.imports.get(s) {
        full.clone()
    } else {
        fq(&u.package, s)
    };
    Some(TypeUse::Nominal {
        spelling: s.into(),
        qualified,
    })
}
fn scoped(n: Ast<'_>, src: &str, u: &Unit) -> Option<TypeUse> {
    matches!(n.kind(), "type_identifier" | "scoped_type_identifier")
        .then(|| scoped_spelling(text(n, src), u))?
}
fn result(n: Ast<'_>, src: &str, u: &Unit) -> Option<TypeUse> {
    match n.kind() {
        "void_type" | "integral_type" | "floating_point_type" | "boolean_type" => {
            Some(TypeUse::Primitive(text(n, src).into()))
        }
        // Old niladic-only pairs use identical source spellings. New pairs
        // must independently certify every nominal type below.
        _ => scoped(n, src, u),
    }
}
fn imports(root: Ast<'_>, src: &str, names: &[String]) -> Option<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for st in kids(root).filter(|x| x.kind() == "import_declaration") {
        let cs: Vec<_> = kids(st).collect();
        if !matches!(cs.as_slice(), [name] if name.kind()=="scoped_identifier")
            || (0..st.child_count())
                .filter_map(|i| st.child(i))
                .any(|x| x.kind() == "static")
        {
            return None;
        }
        let full = text(cs[0], src);
        let (_, name) = full.rsplit_once('.')?;
        if !dotted(full)
            || names.iter().any(|n| n == name)
            || out.insert(name.into(), full.into()).is_some()
        {
            return None;
        }
    }
    Some(out)
}
fn ordinary_literal(n: Ast<'_>, src: &str) -> bool {
    n.kind() == "string_literal"
        && text(n, src)
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .is_some_and(|s| !s.contains(['\\', '"', '\0', '\r', '\n']))
}
fn stereotype(a: Ast<'_>, src: &str, u: &Unit) -> Option<TypeUse> {
    let name = a.child_by_field_name("name")?;
    if !matches!(name.kind(), "identifier" | "scoped_identifier") {
        return None;
    }
    let ty = scoped_spelling(text(name, src), u)?;
    if !STEREOTYPES.contains(&ty.name()) {
        return None;
    }
    if let Some(args) = a.child_by_field_name("arguments") {
        let mut xs = kids(args);
        if let Some(mut arg) = xs.next() {
            if xs.next().is_some() {
                return None;
            }
            if arg.kind() == "element_value_pair" {
                if text(arg.child_by_field_name("key")?, src) != "value" {
                    return None;
                }
                arg = arg.child_by_field_name("value")?;
            }
            if !ordinary_literal(arg, src) {
                return None;
            }
        }
    } else if a.kind() != "marker_annotation" {
        return None;
    }
    Some(ty)
}
fn implementation_flags(top: Ast<'_>, src: &str, u: &Unit) -> Option<Option<TypeUse>> {
    let m = kids(top).find(|c| c.kind() == "modifiers")?;
    let mut flags = BTreeSet::new();
    let mut annotation = None;
    for i in 0..m.child_count() {
        let c = m.child(i)?;
        if c.is_extra() {
            continue;
        }
        if matches!(c.kind(), "marker_annotation" | "annotation") {
            if annotation.is_some() {
                return None;
            }
            annotation = Some(stereotype(c, src, u)?);
        } else if !matches!(text(c, src), "public" | "final") || !flags.insert(c.kind()) {
            return None;
        }
    }
    flags.contains("public").then_some(annotation)
}
fn qualified_name(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.into()
    } else {
        format!("{pkg}::{name}")
    }
}

/// The kernel identifies Java rows by spelling and start line. An extended
/// certificate also requires the exact AST range and one unique raw identity
/// and containment owner (not a projected same-name method).
struct Anchors<'a> {
    path: &'a str,
    ids: BTreeMap<&'a str, Vec<&'a Node>>,
    parents: BTreeMap<&'a str, Vec<&'a str>>,
}
impl<'a> Anchors<'a> {
    fn new(f: &'a GraphFile) -> Self {
        let mut ids = BTreeMap::<_, Vec<_>>::new();
        let mut parents = BTreeMap::<_, Vec<_>>::new();
        for n in &f.nodes {
            ids.entry(n.id.as_str()).or_default().push(n);
        }
        for e in f.edges.iter().filter(|e| e.kind == "contains") {
            parents
                .entry(e.target.as_str())
                .or_default()
                .push(e.source.as_str());
        }
        Self {
            path: &f.path,
            ids,
            parents,
        }
    }
    fn exact(&self, n: &Node, ast: Ast<'_>, src: &str, owner: Option<&str>) -> bool {
        let (line, col) = point(ast, src);
        let end = ast.end_position();
        let end_col = src[ast.end_byte() - end.column..ast.end_byte()]
            .encode_utf16()
            .count() as u32;
        if n.file_path != self.path
            || n.language != "java"
            || n.id != cg_kernel::node_id(self.path, &n.kind, &n.name, line)
            || (n.start_line, n.start_column, n.end_line, n.end_column)
                != (line, col, end.row as u32 + 1, end_col)
            || self.ids.get(n.id.as_str()).map(Vec::len) != Some(1)
        {
            return false;
        }
        let Some([parent]) = self.parents.get(n.id.as_str()).map(Vec::as_slice) else {
            return false;
        };
        if let Some(owner) = owner {
            return *parent == owner;
        }
        matches!(self.ids.get(parent).map(Vec::as_slice),Some([p]) if matches!(p.kind.as_str(),"namespace"|"file") && p.file_path==self.path)
    }
}
fn parameters(n: Ast<'_>, src: &str, u: &Unit) -> Option<Vec<TypeUse>> {
    let mut params = Vec::new();
    for p in kids(n.child_by_field_name("parameters")?) {
        if p.kind() != "formal_parameter"
            || p.child_by_field_name("dimensions").is_some()
            || kids(p).any(|c| c.kind() == "dimensions")
            || modifiers(p, src, &["final"]).is_none()
            || !crate::resolution::ident(text(p.child_by_field_name("name")?, src))
            || params.len() >= MAX_EXACT_METHODS
        {
            return None;
        }
        let ty = result(p.child_by_field_name("type")?, src, u)?;
        if ty.name() == "void" {
            return None;
        }
        params.push(ty);
    }
    Some(params)
}
fn member(
    symbols: &Symbols,
    anchors: &Anchors,
    n: Ast<'_>,
    src: &str,
    is_iface: bool,
    u: &Unit,
    q: &str,
    owner: &Node,
) -> Option<Member> {
    let flags = modifiers(
        n,
        src,
        if is_iface {
            &["public", "abstract"]
        } else {
            &["public", "final", "@Override", "@java.lang.Override"]
        },
    )?;
    if !is_iface && !flags.contains("public") {
        return None;
    }
    if n.child_by_field_name("body").is_none() != is_iface
        || n.child_by_field_name("type_parameters").is_some()
        || kids(n).any(|x| matches!(x.kind(), "dimensions" | "throws"))
    {
        return None;
    }
    let name = n.child_by_field_name("name")?;
    let node = symbols.at("method", &format!("{q}::{}", text(name, src)), n)?;
    let (line, col) = point(name, src);
    Some(Member {
        node: node.id.clone(),
        exact: anchors.exact(node, n, src, Some(&owner.id)),
        returns: result(n.child_by_field_name("type")?, src, u)?,
        parameters: parameters(n, src, u)?,
        override_use: match (
            flags.contains("@Override"),
            flags.contains("@java.lang.Override"),
        ) {
            (false, false) => OverrideUse::Absent,
            (true, false) => OverrideUse::Bare,
            (false, true) => OverrideUse::Qualified,
            (true, true) => OverrideUse::Duplicate,
        },
        line,
        col,
    })
}
fn parse(
    f: &GraphFile,
    src: &str,
    u: &Unit,
    top: Ast<'_>,
    symbols: &Symbols,
    anchors: &Anchors,
) -> Option<Decl> {
    let is_interface = top.kind() == "interface_declaration";
    let stereotype = if is_interface {
        if !modifiers(top, src, &["public"])?.contains("public") {
            return None;
        }
        None
    } else if top.kind() == "class_declaration" {
        implementation_flags(top, src, u)?
    } else {
        return None;
    };
    if kids(top).any(|n| {
        matches!(
            n.kind(),
            "type_parameters" | "superclass" | "extends_interfaces" | "permits"
        )
    }) {
        return None;
    }
    let name = text(top.child_by_field_name("name")?, src);
    if Path::new(&f.path).file_stem()?.to_str()? != name || !crate::resolution::ident(name) {
        return None;
    }
    let q = qualified_name(&u.package, name);
    let owner = symbols.at(if is_interface { "interface" } else { "class" }, &q, top)?;
    let exact = anchors.exact(owner, top, src, None);
    let body = top.child_by_field_name("body")?;
    if kids(body).any(|m| nominal(m.kind())) {
        return None;
    }
    let base = if is_interface {
        None
    } else {
        let list =
            kids(top.child_by_field_name("interfaces")?).find(|x| x.kind() == "type_list")?;
        let mut ts = kids(list);
        let ty = ts.next()?;
        if ts.next().is_some() {
            return None;
        }
        Some(scoped(ty, src, u)?)
    };
    let mut members = BTreeMap::<String, Vec<Option<Member>>>::new();
    for m in kids(body).filter(|x| x.kind() == "method_declaration") {
        let name = text(m.child_by_field_name("name")?, src).to_string();
        members.entry(name).or_default().push(member(
            symbols,
            anchors,
            m,
            src,
            is_interface,
            u,
            &q,
            owner,
        ));
    }
    Some(Decl {
        name: fq(&u.package, name),
        is_interface,
        base,
        stereotype,
        exact,
        members,
    })
}
fn ordinary_nominal(
    f: &GraphFile,
    src: &str,
    u: &Unit,
    top: Ast<'_>,
    symbols: &Symbols,
    anchors: &Anchors,
) -> Option<Nominal> {
    // A type declaration alone is not a complete implementation contract. It
    // must nevertheless identify the accessible ordinary source nominal used
    // in the new parameter or return signature.
    let kind = match top.kind() {
        "class_declaration" => "class",
        "interface_declaration" => "interface",
        _ => return None,
    };
    let name = text(top.child_by_field_name("name")?, src);
    if Path::new(&f.path).file_stem()?.to_str()? != name
        || kids(top).any(|n| {
            matches!(
                n.kind(),
                "type_parameters" | "superclass" | "extends_interfaces" | "permits"
            )
        })
    {
        return None;
    }
    let flags = modifiers(
        top,
        src,
        if kind == "class" {
            &["public", "final", "abstract"]
        } else {
            &["public", "abstract"]
        },
    )?;
    if flags.contains("final") && flags.contains("abstract") {
        return None;
    }
    let node = symbols.at(kind, &qualified_name(&u.package, name), top)?;
    anchors.exact(node, top, src, None).then_some(Nominal {
        public: flags.contains("public"),
    })
}

/// Every current top-level nominal contributes to ambiguity, irrespective of
/// whether it was eligible for a method bridge or owned by SCIP.
type Definitions<'a> = BTreeMap<(String, String), Vec<(&'a str, &'a Unit)>>;
struct Census<'a> {
    defs: Definitions<'a>,
    source_names: BTreeSet<String>,
    opaque_scopes: BTreeSet<String>,
    opaque_namespace: bool,
}
impl Census<'_> {
    fn contains(&self, sc: &str, name: &str) -> bool {
        self.defs.contains_key(&(sc.into(), name.into()))
    }
    fn unshadowed(&self, sc: &str, u: &Unit, spelling: &str, qualified: &str) -> bool {
        if let Some((head, _)) = spelling.split_once('.') {
            // A local/imported nominal can make the first package component
            // a type rather than a package in a qualified source spelling.
            !u.imports.contains_key(head) && !self.contains(sc, &fq(&u.package, head))
        } else if u.imports.contains_key(spelling) {
            !self.contains(sc, &fq(&u.package, spelling)) || fq(&u.package, spelling) == qualified
        } else {
            fq(&u.package, spelling) == qualified
        }
    }
    fn type_identity<'a>(
        &self,
        sc: &str,
        u: &Unit,
        ty: &'a TypeUse,
        covered: &BTreeSet<&str>,
    ) -> Option<&'a str> {
        match ty {
            TypeUse::Primitive(p) => Some(p),
            TypeUse::Nominal {
                spelling,
                qualified,
            } => {
                if !self.unshadowed(sc, u, spelling, qualified)
                    || qualified
                        .match_indices('.')
                        .any(|(i, _)| self.contains(sc, &qualified[..i]))
                {
                    return None;
                }
                let [(path, target)] = self.defs.get(&(sc.into(), qualified.clone()))?.as_slice()
                else {
                    return None;
                };
                let decl = target.nominal.as_ref()?;
                if covered.contains(*path) || (target.package != u.package && !decl.public) {
                    return None;
                }
                Some(qualified)
            }
        }
    }
    fn provider(&self, sc: &str, u: &Unit, ty: &TypeUse) -> bool {
        let TypeUse::Nominal {
            spelling,
            qualified,
        } = ty
        else {
            return false;
        };
        self.external_annotation(qualified)
            && self.unshadowed(sc, u, spelling, qualified)
            && (spelling.contains('.') || u.imports.get(spelling) == Some(qualified))
    }
    fn external_annotation(&self, qualified: &str) -> bool {
        // A checkout-local counterfeit provider can be visible through a
        // build dependency/source-set that we do not evaluate. Abstain globally.
        !self.opaque_namespace
            && !self.source_names.contains(qualified)
            && !qualified
                .match_indices('.')
                .any(|(i, _)| self.source_names.contains(&qualified[..i]))
    }
    fn override_authority(&self, sc: &str, u: &Unit, annotation: OverrideUse) -> bool {
        const BUILTIN: &str = "java.lang.Override";
        match annotation {
            OverrideUse::Absent => true,
            OverrideUse::Duplicate => false,
            // java.lang.Override is the only implicit builtin name admitted
            // by the extended profile, not a general implicit JDK type rule.
            OverrideUse::Bare => {
                self.external_annotation(BUILTIN)
                    && !self.contains(sc, &fq(&u.package, "Override"))
                    && u.imports.get("Override").is_none_or(|name| name == BUILTIN)
            }
            OverrideUse::Qualified => {
                self.external_annotation(BUILTIN) && self.unshadowed(sc, u, BUILTIN, BUILTIN)
            }
        }
    }
}
fn candidate(a: &Member, b: &Member) -> Edge {
    Edge {
        source: a.node.clone(),
        target: b.node.clone(),
        kind: "calls".into(),
        line: Some(a.line),
        column: Some(a.col),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"synthesizedBy":"interface-impl","dispatch":"possible-virtual","evidence":"declared-direct-implements","runtimeVerified":false}),
    }
}
fn old_contract(i: &Decl, d: &Decl) -> Option<Vec<Edge>> {
    // Preserve the existing niladic unannotated ordinary declaration profile.
    i.members
        .iter()
        .map(|(name, group)| {
            let [Some(a)] = group.as_slice() else {
                return None;
            };
            let [Some(b)] = d.members.get(name)?.as_slice() else {
                return None;
            };
            (a.parameters.is_empty()
                && b.parameters.is_empty()
                && a.returns.name() == b.returns.name())
            .then(|| candidate(a, b))
        })
        .collect()
}
type Signature<'a> = (Vec<&'a str>, &'a str);
fn signatures<'a>(
    c: &Census,
    sc: &str,
    u: &Unit,
    group: &'a [Option<Member>],
    covered: &BTreeSet<&str>,
) -> Option<BTreeMap<Vec<&'a str>, (&'a str, &'a Member)>> {
    let mut out = BTreeMap::new();
    let mut ids = BTreeSet::new();
    for member in group {
        let m = member.as_ref()?;
        if !m.exact || !ids.insert(&m.node) || !c.override_authority(sc, u, m.override_use) {
            return None;
        }
        let sig: Signature<'a> = (
            m.parameters
                .iter()
                .map(|x| c.type_identity(sc, u, x, covered))
                .collect::<Option<_>>()?,
            c.type_identity(sc, u, &m.returns, covered)?,
        );
        if out.insert(sig.0, (sig.1, m)).is_some() {
            return None;
        }
    }
    Some(out)
}
fn exact_contract(
    c: &Census,
    sc: &str,
    u: &Unit,
    d: &Decl,
    iface: &Unit,
    i: &Decl,
    covered: &BTreeSet<&str>,
) -> Option<Vec<Edge>> {
    if !d.exact
        || !i.exact
        || c.opaque_scopes.contains(sc)
        || d.members.values().map(Vec::len).sum::<usize>() > MAX_EXACT_METHODS
        || i.members.values().map(Vec::len).sum::<usize>() > MAX_EXACT_METHODS
        || d.stereotype.as_ref().is_some_and(|s| !c.provider(sc, u, s))
        || c.type_identity(sc, u, d.base.as_ref()?, covered)? != i.name
    {
        return None;
    }
    let mut out = Vec::new();
    for (name, group) in &i.members {
        let requirements = signatures(c, sc, iface, group, covered)?;
        let implementations = signatures(c, sc, u, d.members.get(name)?, covered)?;
        for (parameters, (returns, a)) in requirements {
            let (r, b) = implementations.get(&parameters)?;
            if returns != *r {
                return None;
            }
            out.push(candidate(a, b));
        }
    }
    Some(out)
}
impl Declarations {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Ast<'_>, src: &str, symbols: &Symbols) {
        let package_node = kids(root).find(|n| n.kind() == "package_declaration");
        let package = package_node
            .and_then(|n| kids(n).find(|x| matches!(x.kind(), "identifier" | "scoped_identifier")));
        let normalized = package.and_then(|n| qualified_identifier(n, src));
        let tops: Vec<_> = kids(root).filter(|n| nominal(n.kind())).collect();
        let names: Vec<_> = tops
            .iter()
            .filter_map(|n| n.child_by_field_name("name"))
            .map(|n| text(n, src).to_owned())
            .collect();
        let opaque = src.contains("\\u")
            || (package_node.is_some() && normalized.is_none())
            || names.len() != tops.len()
            || names.iter().any(|n| !crate::resolution::ident(n));
        let mut u = Unit {
            package: normalized.unwrap_or_default(),
            names,
            opaque,
            ..Unit::default()
        };
        if let [top] = tops.as_slice() {
            let raw_pkg = package.map_or("", |n| text(n, src));
            if raw_pkg == u.package {
                if let Some(table) = imports(root, src, &u.names) {
                    u.imports = table;
                    let anchors = Anchors::new(f);
                    u.nominal = ordinary_nominal(f, src, &u, *top, symbols, &anchors);
                    u.decl = parse(f, src, &u, *top, symbols, &anchors);
                }
            }
        }
        self.units.insert(f.path.clone(), u);
    }
    pub(super) fn apply(
        &self,
        scopes: &BTreeMap<String, String>,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let scope = |p: &str, u: &Unit| {
            if !u.package.is_empty() {
                if let Some(sc) = scopes.get(p) {
                    return format!("project:{sc}");
                }
            }
            format!("dir:{}", p.rsplit_once('/').map_or("", |(dir, _)| dir))
        };
        let mut census = Census {
            defs: BTreeMap::new(),
            source_names: BTreeSet::new(),
            opaque_scopes: BTreeSet::new(),
            opaque_namespace: false,
        };
        for (p, u) in &self.units {
            let sc = scope(p, u);
            if u.opaque {
                census.opaque_scopes.insert(sc.clone());
                census.opaque_namespace = true;
                if let Some(project) = scopes.get(p) {
                    census.opaque_scopes.insert(format!("project:{project}"));
                }
            }
            for n in &u.names {
                let name = fq(&u.package, n);
                census.source_names.insert(name.clone());
                census
                    .defs
                    .entry((sc.clone(), name))
                    .or_default()
                    .push((p, u));
            }
        }
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (p, u) in &self.units {
            let Some(d) = &u.decl else { continue };
            let Some(base) = &d.base else { continue };
            let sc = scope(p, u);
            if covered.contains(p.as_str())
                || census.defs.get(&(sc.clone(), d.name.clone())).map(Vec::len) != Some(1)
            {
                continue;
            }
            let Some([(path, iface)]) = census
                .defs
                .get(&(sc.clone(), base.name().into()))
                .map(Vec::as_slice)
            else {
                continue;
            };
            let Some(i) = iface
                .decl
                .as_ref()
                .filter(|i| i.is_interface && !covered.contains(*path))
            else {
                continue;
            };
            let extended = d.stereotype.is_some()
                || i.members
                    .values()
                    .flatten()
                    .flatten()
                    .any(|m| !m.parameters.is_empty());
            let candidates = if extended {
                exact_contract(&census, &sc, u, d, iface, i, covered)
            } else {
                old_contract(i, d)
            };
            if let Some(candidates) = candidates.filter(|c| !c.is_empty()) {
                out.entry((*path).into()).or_default().extend(candidates);
            }
        }
        out
    }
}
