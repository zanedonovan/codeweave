//! Evidence-limited C++ method binding. Direct local includes define a
//! translation unit's visible class identities; an unrelated duplicate class
//! in another project is never a fallback for an unresolved receiver name.
//! Only the qualified_static module handles a restricted namespace/static
//! aggregate shape. Templates, implicit conversions and overload ranking
//! remain outside these proofs; use compiler SCIP data for those.
mod inline_sites;
mod objc;
mod parameter_call;
mod qualified_static;
mod scan;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
struct Signature {
    name: String,
    params: Vec<String>,
    result: String,
    suffix: Vec<String>,
}
#[derive(Clone, Debug)]
struct Declaration {
    public: bool,
    sig: Signature,
    overridable: bool,
    override_: bool,
}
#[derive(Clone, Debug)]
struct Class {
    name: String,
    base: Option<String>,
    has_base_clause: bool,
    final_: bool,
    fields: Vec<(String, String)>,
    unknown_overloads: BTreeSet<String>,
    members: Vec<Declaration>,
}
#[derive(Clone, Debug)]
struct Definition {
    id: String,
    class: String,
    sig: Signature,
    line: u32,
    col: u32,
}
struct Call {
    from: String,
    owner: String,
    field: String,
    method: String,
    arity: usize,
    line: u32,
    col: u32,
}
struct ParameterCall {
    from: String,
    class: String,
    method: String,
    is_const: bool,
    args: Vec<String>,
    line: u32,
    col: u32,
}
#[derive(Default)]
struct Unit {
    qualified: qualified_static::Facts,
    inline_sites: Vec<Edge>,
    parameter_calls: Vec<ParameterCall>,
    file_id: String,
    contains_unmodelled_directives: bool,
    includes: Vec<(String, u32, u32)>,
    classes: Vec<Class>,
    definitions: Vec<Definition>,
    calls: Vec<Call>,
}
#[derive(Default)]
pub(crate) struct Bridge {
    units: BTreeMap<String, Unit>,
    objc: objc::Messages,
    method_definitions: BTreeMap<String, usize>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, g: &GraphFile, src: &str) {
        if g.language == "objc" {
            self.objc.scan(g, src);
            return;
        }
        if g.language != "cpp" {
            return;
        }
        for n in &g.nodes {
            if n.kind == "method" && n.qualified_name.matches("::").count() >= 2 {
                *self
                    .method_definitions
                    .entry(n.qualified_name.clone())
                    .or_default() += 1;
            }
        }
        if let Some(unit) = scan::unit(g, src) {
            self.units.insert(g.path.clone(), unit);
        }
    }
    pub(crate) fn apply(
        self,
        covered: &BTreeSet<&str>,
        headers: &BTreeSet<(String, String)>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = self.objc.apply(covered);
        qualified_static::apply(
            &self.units,
            &self.method_definitions,
            covered,
            headers,
            &mut out,
        );
        // Precompute visibility once; local lexical proofs never consult the filesystem.
        let mut scopes = BTreeMap::new();
        for (path, u) in self
            .units
            .iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
        {
            let mut visible = BTreeSet::from([path.as_str()]);
            for (p, line, col) in &u.includes {
                let Some(t) = self.units.get(p).filter(|_| !covered.contains(p.as_str())) else {
                    continue;
                };
                visible.insert(p);
                if p != path {
                    emit(
                        &mut out,
                        path,
                        &u.file_id,
                        &t.file_id,
                        ("imports", *line, *col),
                        serde_json::json!({"evidence":"quoted-header"}),
                    );
                }
            }
            scopes.insert(path.as_str(), visible);
        }
        let class = |path: &str, name: &str| {
            let mut it = scopes
                .get(path)?
                .iter()
                .flat_map(|p| self.units[*p].classes.iter().map(move |c| (*p, c)))
                .filter(|(_, c)| c.name == name);
            let one = it.next()?;
            it.next().is_none().then_some(one)
        };
        // Map each accepted method body back to its one visible class declaration.
        // Overlapping builds or multiple bodies for one declaration cause abstention.
        let mut bodies: BTreeMap<(&str, &str, &str), Vec<(&str, &Definition)>> = BTreeMap::new();
        for (p, u) in &self.units {
            for d in &u.definitions {
                let Some((decl, _)) = class(p, &d.class) else {
                    continue;
                };
                bodies
                    .entry((decl, &d.class, &d.sig.name))
                    .or_default()
                    .push((p, d));
            }
        }
        let binding = |decl: &str, owner: &str, sig: &Signature| {
            let mut it = bodies
                .get(&(decl, owner, sig.name.as_str()))?
                .iter()
                .filter(|(_, d)| &d.sig == sig);
            let first = it.next()?;
            it.next().is_none().then_some(*first)
        };
        for (p, u) in &self.units {
            if covered.contains(p.as_str()) {
                continue;
            }
            if !u.inline_sites.is_empty() {
                out.entry(p.clone())
                    .or_default()
                    .extend(u.inline_sites.iter().cloned());
            }
            for c in &u.parameter_calls {
                let Some((decl, class)) = class(p, &c.class) else {
                    continue;
                };
                if class.has_base_clause
                    || scopes.get(p.as_str()).is_none_or(|visible| {
                        visible
                            .iter()
                            .any(|q| self.units[*q].contains_unmodelled_directives)
                    })
                    || class.unknown_overloads.contains(&c.method)
                {
                    continue;
                }
                let mut candidates = class.members.iter().filter(|m| m.sig.name == c.method);
                let Some(m) = candidates.next() else { continue };
                if candidates.next().is_some()
                    || !m.public
                    || m.overridable
                    || m.sig.params != c.args
                    || m.sig.suffix.iter().any(|q| q != "const" && q != "noexcept")
                    || (c.is_const && !m.sig.suffix.iter().any(|q| q == "const"))
                {
                    continue;
                }
                let Some((_, to)) = binding(decl, &c.class, &m.sig) else {
                    continue;
                };
                emit(
                    &mut out,
                    p,
                    &c.from,
                    &to.id,
                    ("calls", c.line, c.col),
                    serde_json::json!({"evidence":"cpp-declared-parameter-member","receiverType":c.class,"dispatch":"static-target"}),
                );
            }
            for c in &u.calls {
                let Some((_, owner)) = class(p, &c.owner) else {
                    continue;
                };
                let mut fs = owner.fields.iter().filter(|(f, _)| f == &c.field);
                let Some((_, ty)) = fs.next() else { continue };
                if fs.next().is_some() {
                    continue;
                }
                let Some((decl, target)) = class(p, ty) else {
                    continue;
                };
                if target.unknown_overloads.contains(&c.method) {
                    continue;
                }
                let mut methods = target
                    .members
                    .iter()
                    .filter(|m| m.sig.name == c.method && m.sig.params.len() == c.arity);
                let Some(m) = methods.next() else { continue };
                if methods.next().is_some() {
                    continue;
                }
                let Some((_, to)) = binding(decl, ty, &m.sig) else {
                    continue;
                };
                emit(
                    &mut out,
                    p,
                    &c.from,
                    &to.id,
                    ("calls", c.line, c.col),
                    serde_json::json!({"evidence":"cpp-typed-member","receiverType":ty,"receiverField":c.field}),
                );
            }
            for child in &u.classes {
                let Some(base_name) = &child.base else {
                    continue;
                };
                let Some((base_path, base)) = class(p, base_name) else {
                    continue;
                };
                // Skip ambiguous class identities even when inline bodies happen to share a name.
                if base.final_ || !class(p, &child.name).is_some_and(|(path, _)| path == p) {
                    continue;
                }
                // C++ does not require the override specifier. A visible virtual
                // base member and matching complete non-static signatures are the proof.
                for d in &child.members {
                    let mut bp = base
                        .members
                        .iter()
                        .filter(|m| m.overridable && m.sig == d.sig);
                    if bp.next().is_none() || bp.next().is_some() {
                        continue;
                    }
                    let (Some((from_path, from)), Some((target_path, to))) = (
                        binding(base_path, base_name, &d.sig),
                        binding(p, &child.name, &d.sig),
                    ) else {
                        continue;
                    };
                    emit(
                        &mut out,
                        from_path,
                        &from.id,
                        &to.id,
                        ("calls", from.line, from.col),
                        serde_json::json!({"synthesizedBy":"cpp-override","dispatch":"possible-virtual","explicitOverride":d.override_,"via":d.sig.name,"registeredAt":format!("{target_path}:{}",to.line)}),
                    );
                }
            }
        }
        out
    }
}
fn emit(
    out: &mut BTreeMap<String, Vec<Edge>>,
    p: &str,
    src: &str,
    dst: &str,
    site: (&str, u32, u32),
    metadata: serde_json::Value,
) {
    let (kind, line, col) = site;
    if src == dst {
        return;
    }
    out.entry(p.into()).or_default().push(Edge {
        source: src.into(),
        target: dst.into(),
        kind: kind.into(),
        line: Some(line),
        column: Some(col),
        provenance: "heuristic".into(),
        metadata,
    });
}
