//! File-local *declared* receiver types. This is not a dynamic call graph or
//! a language type checker. An ambiguous declaration is a veto, not a tie.
mod csharp;
mod dart;
mod dart_imports;
mod ruby;
mod swift;
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn deep(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut q = vec![n];
    std::iter::from_fn(move || {
        let n = q.pop()?;
        q.extend(kids(n));
        Some(n)
    })
}
fn txt<'a>(n: Node, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn f<'a>(n: Node<'a>, key: &str) -> Option<Node<'a>> {
    n.child_by_field_name(key)
}
fn child<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    kids(n).find(|p| p.kind() == k)
}
fn name<'s>(n: Node, key: &str, s: &'s str) -> Option<&'s str> {
    let n = f(n, key)?;
    matches!(
        n.kind(),
        "type_identifier" | "simple_identifier" | "identifier"
    )
    .then(|| txt(n, s))
}
fn token(n: Node, k: &str) -> bool {
    (0..n.child_count()).any(|i| n.child(i).is_some_and(|c| c.kind() == k))
}
fn single<T>(xs: &[T]) -> Option<&T> {
    if let [x] = xs {
        Some(x)
    } else {
        None
    }
}
#[derive(PartialEq, Eq, Clone, Debug)]
struct Arg {
    label: String,
    ty: String,
    constructed: bool,
}
fn arg(label: &str, ty: &str, constructed: bool) -> Arg {
    Arg {
        label: label.into(),
        ty: ty.into(),
        constructed,
    }
}
#[derive(Clone, Debug)]
struct Signature {
    args: Vec<Arg>,
    private: bool,
}
#[derive(Clone, Debug)]
struct Fun {
    at: usize,
    sig: Signature,
    factory: bool,
    result: Option<String>,
}
#[derive(Clone)]
struct Class {
    at: usize,
    parent: Option<String>,
    construct: Option<Signature>,
    methods: BTreeMap<String, Vec<Option<Fun>>>,
}
impl Class {
    fn new(n: Node) -> Self {
        Self {
            at: n.start_byte(),
            parent: None,
            construct: None,
            methods: BTreeMap::new(),
        }
    }
    fn add(&mut self, n: &str, f: Option<Fun>) {
        self.methods.entry(n.into()).or_default().push(f)
    }
}
#[derive(Default)]
struct File {
    types: BTreeMap<String, Vec<Option<Class>>>,
    shadows: BTreeSet<String>,
    external: bool,
    csharp_namespace: Option<csharp::BlockNamespace>,
}
impl File {
    fn add(&mut self, n: &str, c: Option<Class>) {
        self.types.entry(n.into()).or_default().push(c)
    }
}
struct Site {
    at: usize,
    first: String,
    factory: Option<String>,
    args: Vec<Arg>,
    member: Option<String>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    count: BTreeMap<(String, String), u32>,
    csharp_var_opaque: bool,
    csharp_namespace_opaque: bool,
    ruby_opaque: bool,
    swift_local: swift::local::Bridge,
    dart_imports: dart_imports::Bridge,
    proposed: BTreeMap<String, Vec<(Edge, Vec<(String, String)>)>>,
}
type Anchors<'s> = BTreeMap<(usize, &'s str), Vec<&'s cg_core::Node>>;
type ConstructorObservations<'s> = BTreeMap<(usize, &'s str), Vec<&'s Reference>>;
fn exact_local_constructor(
    observed: &ConstructorObservations,
    at: usize,
    site: &Site,
    call: &Reference,
    path: &str,
) -> bool {
    let natural = |r: &Reference| {
        r.scip_symbol.is_none()
            && r.candidates.is_empty()
            && r.source_file_path.as_deref().is_none_or(|p| p == path)
    };
    observed
        .get(&(at, site.first.as_str()))
        .and_then(|v| single(v))
        .is_some_and(|ctor| {
            ctor.from_node_id == call.from_node_id && natural(ctor) && natural(call)
        })
}
fn resolve<'a>(u: &'a File, name: &str, must: &mut BTreeSet<String>) -> Option<&'a Class> {
    if u.shadows.contains(name) {
        return None;
    }
    must.insert(name.into());
    single(u.types.get(name)?)?.as_ref()
}
fn visible(sig: &Signature, owner: &str, caller: &str) -> bool {
    !sig.private || caller == owner
}
fn constructor(
    u: &File,
    base: &str,
    owner: &str,
    args: &[Arg],
    must: &mut BTreeSet<String>,
) -> Option<()> {
    let mut k = base;
    let mut seen = BTreeSet::new();
    for depth in 0..24 {
        if !seen.insert(k) {
            return None;
        }
        let c = resolve(u, k, must)?;
        let sig = c.construct.as_ref()?;
        if !visible(sig, k, owner) || sig.args != if depth == 0 { args } else { &[] } {
            return None;
        }
        if let Some(p) = &c.parent {
            k = p
        } else {
            return Some(());
        }
    }
    None
}
fn factory_result<'a>(c: &'a Class, s: &Site, caller_owner: &str) -> Option<&'a str> {
    let factory = single(c.methods.get(s.factory.as_ref()?)?)?.as_ref()?;
    if !factory.factory
        || !visible(&factory.sig, &s.first, caller_owner)
        || factory.sig.args != s.args
    {
        return None;
    }
    factory.result.as_deref()
}
enum Member<'a> {
    Local { at: usize, owner: &'a str },
    Missing(&'a str),
}
fn member<'a>(
    u: &'a File,
    mut result: &'a str,
    member: &str,
    caller_owner: &str,
    need: &mut BTreeSet<String>,
) -> Option<Member<'a>> {
    let mut seen = BTreeSet::new();
    loop {
        if !seen.insert(result) || seen.len() > 24 || u.shadows.contains(result) {
            return None;
        }
        if !u.types.contains_key(result) {
            return Some(Member::Missing(result));
        }
        let c = resolve(u, result, need)?;
        if let Some(candidates) = c.methods.get(member) {
            let m = single(candidates)?.as_ref()?;
            if m.factory || !visible(&m.sig, result, caller_owner) || !m.sig.args.is_empty() {
                return None;
            }
            return Some(Member::Local {
                at: m.at,
                owner: result,
            });
        }
        result = c.parent.as_deref()?;
    }
}
fn anchors_for<'a>(g: &'a GraphFile, src: &str) -> Anchors<'a> {
    let mut anchors = Anchors::new();
    for (i, off) in crate::lexical::positioned_offsets(
        src,
        g.nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &g.nodes[i];
        anchors.entry((off, &n.name)).or_default().push(n);
    }
    anchors
}
fn decide(
    s: &Site,
    r: &Reference,
    caller: &cg_core::Node,
    u: &File,
    anchors: &Anchors,
    lang: &str,
    declared_parameter: bool,
) -> Option<(Edge, Vec<(String, String)>)> {
    let mut need = BTreeSet::new();
    let c = resolve(u, &s.first, &mut need)?;
    let caller_qn = if let Some(namespace) = &u.csharp_namespace {
        namespace.method_owner(caller)?
    } else {
        caller.qualified_name.as_str()
    };
    let caller_owner = caller_qn.rsplit_once("::").map(|(o, _)| o).unwrap_or("");
    // A caller whose enclosing type/inheritance is not understood can have
    // inherited values that hide an apparent type spelling in the expression.
    if !caller_owner.is_empty() && lang != "dart" {
        resolve(u, caller_owner, &mut need)?;
    }
    let mut result = s.first.as_str();
    for a in &s.args {
        if lang == "dart"
            && a.ty == "int"
            && (u.types.contains_key("int") || u.shadows.contains("int"))
        {
            return None;
        }
        if a.constructed {
            constructor(u, &a.ty, caller_owner, &[], &mut need)?;
        }
    }
    if s.factory.is_some() {
        result = factory_result(c, s, caller_owner)?;
    } else if !declared_parameter {
        constructor(u, &s.first, caller_owner, &s.args, &mut need)?;
    }
    let (at, target, kind) = if let Some(name) = &s.member {
        let Member::Local { at, .. } = member(u, result, name, caller_owner, &mut need)? else {
            return None;
        };
        (at, name.as_str(), "calls")
    } else {
        if lang != "dart" || s.factory.is_some() {
            return None;
        }
        (c.at, s.first.as_str(), "instantiates")
    };
    let target = single(anchors.get(&(at, target))?)?;
    if (kind == "calls" && target.kind != "method")
        || (kind == "instantiates" && target.kind != "class")
    {
        return None;
    }
    Some((
        Edge {
            source: r.from_node_id.clone(),
            target: target.id.clone(),
            kind: kind.into(),
            line: Some(r.line),
            column: Some(r.column),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":"local-nominal-declaration","language":lang,"runtimeVerified":false}),
        },
        need.into_iter()
            .map(|n| {
                (
                    if u.csharp_namespace.is_some() {
                        csharp::NAMESPACE_CENSUS
                    } else {
                        lang
                    }
                    .into(),
                    n,
                )
            })
            .collect(),
    ))
}
impl Bridge {
    pub fn scan(&mut self, g: &GraphFile, src: &str) {
        let lang = g.language.as_str();
        if !matches!(lang, "csharp" | "swift" | "dart" | "ruby") {
            return;
        }
        if lang == "dart" {
            self.dart_imports.observe_path(&g.path);
        }
        let mut p = tree_sitter::Parser::new();
        let Some(tree) = cg_kernel::grammar_for(lang)
            .and_then(|l| p.set_language(&l).ok())
            .and_then(|_| p.parse(src, None))
        else {
            self.ruby_opaque |= lang == "ruby";
            self.csharp_namespace_opaque |= lang == "csharp";
            if lang == "swift" {
                self.swift_local.invalidate();
            }
            return;
        };
        let root = tree.root_node();
        if root.has_error() {
            self.ruby_opaque |= lang == "ruby";
            self.csharp_namespace_opaque |= lang == "csharp";
            if lang == "swift" {
                self.swift_local.invalidate();
            }
            return;
        }
        if lang == "ruby" {
            let ruby = ruby::scan(g, root, src);
            self.ruby_opaque |= ruby.opaque;
            for (name, count) in ruby.counts {
                *self.count.entry((lang.into(), name)).or_default() += count;
            }
            self.proposed
                .entry(g.path.clone())
                .or_default()
                .extend(ruby.edges);
            return;
        }
        if lang == "csharp" {
            self.csharp_var_opaque |= csharp::opaque_var_spelling(root, src);
            if let Some(names) = csharp::namespace_census(root, src) {
                for name in names {
                    let count = self
                        .count
                        .entry((csharp::NAMESPACE_CENSUS.into(), name))
                        .or_default();
                    *count = count.saturating_add(1);
                }
            } else {
                self.csharp_namespace_opaque = true;
            }
        }
        let mut file = File::default();
        let mut sites = vec![];
        match lang {
            "csharp" => csharp::scan(root, src, &mut file, &mut sites),
            "swift" => swift::scan(root, src, &mut file, &mut sites),
            _ => dart::scan(root, src, &mut file, &mut sites),
        }
        if lang == "swift" {
            self.swift_local.scan(g, root, src, file.external);
        }
        if lang == "dart" {
            self.dart_imports.scan(g, root, src, &file);
        }
        if file.csharp_namespace.is_none() {
            for (k, v) in &file.types {
                *self.count.entry((lang.into(), k.clone())).or_default() += v.len() as u32;
            }
        }
        let mut local = if lang == "csharp" {
            csharp::locals(root, src, file.csharp_namespace.as_mut())
        } else {
            Vec::new()
        };
        let dart_locals = if lang == "dart" {
            dart::locals(root, src)
        } else {
            Vec::new()
        };
        if (sites.is_empty() && local.is_empty() && dart_locals.is_empty()) || file.external {
            return;
        }
        let anchors = anchors_for(g, src);
        let node_map: BTreeMap<_, _> = g.nodes.iter().map(|n| (&n.id, n)).collect();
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
        let mut constructors = ConstructorObservations::new();
        if file.csharp_namespace.is_some() && !local.is_empty() {
            for (i, off) in crate::lexical::reference_positions(
                src,
                g.references
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.reference_kind == "instantiates"),
            ) {
                let r = &g.references[i];
                constructors
                    .entry((off, &r.reference_name))
                    .or_default()
                    .push(r);
            }
        }
        let local_count = local.len();
        for s in sites {
            let expected = match (&s.factory, &s.member) {
                (Some(f), Some(m)) => format!("{}.{f}().{m}", s.first),
                (None, Some(m)) => format!("{}().{m}", s.first),
                (None, None) => s.first.clone(),
                _ => continue,
            };
            local.push((s, expected, None));
        }
        for (ix, (s, expected, construction)) in local.into_iter().enumerate() {
            let Some(r) = refs.get(&(s.at, &expected)).and_then(|v| single(v)) else {
                continue;
            };
            let Some(caller) = node_map.get(&r.from_node_id) else {
                continue;
            };
            if construction
                .is_some_and(|at| !exact_local_constructor(&constructors, at, &s, r, &g.path))
            {
                continue;
            }
            if let Some((mut e, need)) = decide(&s, r, caller, &file, &anchors, lang, false) {
                if let Some(namespace) = &file.csharp_namespace {
                    let Some(target) = node_map.get(&e.target) else {
                        continue;
                    };
                    if !namespace.owns_site(&s, caller, target, &file, &anchors, g) {
                        continue;
                    }
                    e.metadata["basis"] = csharp::NAMESPACE_BASIS.into();
                    e.metadata["namespace"] = namespace.name.clone().into();
                }
                if ix < local_count {
                    e.metadata["receiverBinding"] = "implicit-local".into();
                }
                self.proposed
                    .entry(g.path.clone())
                    .or_default()
                    .push((e, need))
            }
        }
        for local in dart_locals {
            let s = &local.site;
            let Some(r) = refs
                .get(&(s.at, local.expected.as_str()))
                .and_then(|v| single(v))
            else {
                continue;
            };
            let Some(caller) = node_map.get(&r.from_node_id) else {
                continue;
            };
            let Some(declared_caller) = anchors
                .get(&(local.caller_at, local.caller.as_str()))
                .and_then(|v| single(v))
            else {
                continue;
            };
            if caller.id != declared_caller.id
                || caller.kind != "function"
                || caller.qualified_name != local.caller
            {
                continue;
            }
            if let Some((at, ty)) = &local.construction {
                let Some(ctor) = refs.get(&(*at, ty.as_str())).and_then(|v| single(v)) else {
                    continue;
                };
                if ctor.from_node_id != caller.id {
                    continue;
                }
            }
            let declared_parameter = local.construction.is_none();
            if let Some((mut e, need)) =
                decide(s, r, caller, &file, &anchors, lang, declared_parameter)
            {
                let expected_target = format!("{}::{}", s.first, s.member.as_deref().unwrap_or(""));
                if e.kind != "calls"
                    || !node_map
                        .get(&e.target)
                        .is_some_and(|n| n.qualified_name == expected_target)
                    || [&e.source, &e.target]
                        .iter()
                        .any(|id| g.nodes.iter().filter(|n| &n.id == *id).count() != 1)
                {
                    continue;
                }
                e.metadata["basis"] = "dart-local-declared-receiver".into();
                e.metadata["receiverBinding"] = if declared_parameter {
                    "typed-parameter"
                } else {
                    "implicit-local"
                }
                .into();
                e.metadata["dispatch"] = "possible-virtual".into();
                self.proposed
                    .entry(g.path.clone())
                    .or_default()
                    .push((e, need));
            }
        }
    }
    pub fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let namespace_var_opaque = self
            .count
            .contains_key(&(csharp::NAMESPACE_CENSUS.into(), "var".into()));
        let local = self.swift_local.apply(covered);
        let imported = self.dart_imports.apply(covered, &self.count);
        let mut result: BTreeMap<String, Vec<Edge>> = self
            .proposed
            .into_iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
            .map(|(p, v)| {
                (
                    p,
                    v.into_iter()
                        .filter(|(e, need)| {
                            !(self.csharp_var_opaque
                                && e.metadata["language"] == "csharp"
                                && e.metadata["receiverBinding"] == "implicit-local")
                                && !(self.ruby_opaque && e.metadata["language"] == "ruby")
                                && !(e.metadata["basis"] == csharp::NAMESPACE_BASIS
                                    && (self.csharp_namespace_opaque
                                        || (namespace_var_opaque
                                            && e.metadata["receiverBinding"] == "implicit-local")))
                                && need.iter().all(|n| self.count.get(n) == Some(&1))
                        })
                        .map(|(e, _)| e)
                        .collect(),
                )
            })
            .collect();
        for (path, edges) in local {
            result.entry(path).or_default().extend(edges);
        }
        for (path, edges) in imported {
            result.entry(path).or_default().extend(edges);
        }
        result
    }
}

#[cfg(test)]
mod namespace_local_tests {
    use super::*;

    #[test]
    fn csharp_namespace_implicit_local_requires_exact_raw_constructor_observation() {
        let source = "namespace Product {\nclass Logger { public void Log() { int a = 1; } }\nclass Use { void Run() { var lg = new Logger(); lg.Log(); } }\n}\n";
        let graph = cg_extract::extract("Svc.cs", source, "csharp").unwrap();
        let observe = |g: &GraphFile| {
            let mut bridge = Bridge::default();
            bridge.scan(g, source);
            bridge
                .apply(&BTreeSet::new())
                .into_values()
                .flatten()
                .filter(|e| {
                    e.metadata["basis"] == csharp::NAMESPACE_BASIS
                        && e.metadata["receiverBinding"] == "implicit-local"
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(observe(&graph).len(), 1);
        let ctor = graph
            .references
            .iter()
            .position(|r| r.reference_kind == "instantiates" && r.reference_name == "Logger")
            .unwrap();
        let call = graph
            .references
            .iter()
            .position(|r| r.reference_kind == "calls" && r.reference_name == "lg.Log")
            .unwrap();
        assert_eq!(
            (graph.references[ctor].line, graph.references[ctor].column),
            (3, 34)
        );
        assert_eq!(
            (graph.references[call].line, graph.references[call].column),
            (3, 48)
        );
        for variant in 0..8 {
            let mut g = graph.clone();
            match variant {
                0 => {
                    g.references.remove(ctor);
                }
                1 => {
                    g.references.push(g.references[ctor].clone());
                }
                2 => g.references[ctor].from_node_id = "other-owner".into(),
                3 => g.references[ctor].column += 1,
                4 => g.references[ctor].source_file_path = Some("Other.cs".into()),
                5 => g.references[ctor].scip_symbol = Some("foreign".into()),
                6 => g.references[ctor].candidates.push("Other".into()),
                7 => g.references[call].source_file_path = Some("Other.cs".into()),
                _ => unreachable!(),
            }
            assert!(
                observe(&g).is_empty(),
                "invalid constructor/call authority variant {variant}"
            );
        }
    }
}
