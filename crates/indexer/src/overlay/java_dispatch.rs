//! Possible implementation navigation derived from complete admitted Java
//! compiler relationships, corroborated by ordinary source signatures.
//! Never a source invocation or a substitute for compiler ownership.
mod source;
use super::{byte_column, descriptor, scip_header, Docs};
use crate::wire::{Occurrence, Symbol};
use cg_core::{Edge, GraphFile, Node as GraphNode};
use source::{Anchor, Decl, Family, Kind, Method, Ty, Unit, FAMILY_LIMIT};
use std::collections::{BTreeMap, BTreeSet};

type Map<K, V> = BTreeMap<K, V>;
type Set<T> = BTreeSet<T>;
const MAX_UNITS: usize = 4096;
const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MAX_FILE_BYTES: usize = 512 * 1024;
const MAX_ROWS: usize = 262144;

#[derive(Default)]
pub(crate) struct Catalog {
    units: Map<String, Unit>,
    bytes: usize,
    refused: bool,
}
impl Catalog {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str) {
        if self.refused || f.language != "java" {
            return;
        }
        if self.units.len() >= MAX_UNITS || self.bytes.saturating_add(src.len()) > MAX_SOURCE_BYTES
        {
            self.refused = true;
            self.units.clear();
            return;
        }
        self.bytes += src.len();
        let unit = if src.len() > MAX_FILE_BYTES {
            Unit {
                opaque: true,
                ..Default::default()
            }
        } else {
            source::inspect(f, src)
        };
        self.units.insert(f.path.clone(), unit);
    }

    pub(crate) fn links(
        &self,
        files: &[GraphFile],
        docs: &Docs,
        scopes: &Map<String, String>,
        unmarked: &Set<String>,
    ) -> Map<String, Vec<Edge>> {
        if self.refused || self.units.is_empty() || docs.is_empty() {
            return Map::new();
        }
        let Some(authority) = Authority::new(files, docs) else {
            return Map::new();
        };
        let scope_keys: Map<_, _> = self
            .units
            .iter()
            .filter_map(|(path, u)| scope(path, u, scopes, unmarked).map(|sc| (path.as_str(), sc)))
            .collect();
        let Some(census) = Census::new(&self.units, &scope_keys) else {
            return Map::new();
        };
        let mut families = Map::<(String, String, String), Candidates>::new();
        for implementation in census.all() {
            if implementation.decl.bases.is_empty() && !implementation.decl.opaque_bases {
                continue;
            }
            if implementation.decl.opaque_bases {
                // Incomplete possible-base census in this exact scope cannot
                // certify a supposedly complete candidate family.
                for contract in census.interfaces(implementation.scope) {
                    block(&mut families, contract);
                }
                continue;
            }
            for spelling in &implementation.decl.bases {
                let Some(contract) = census
                    .resolve(implementation, spelling)
                    .filter(|x| x.decl.kind == Kind::Interface)
                else {
                    for contract in census.possible_interfaces(implementation, spelling) {
                        block(&mut families, contract);
                    }
                    continue;
                };
                for (name, base_family) in &contract.decl.families {
                    let state = families.entry(key(contract, name)).or_default();
                    if state.blocked {
                        continue;
                    }
                    let Some(rows) = certify_family(
                        &authority,
                        &census,
                        implementation,
                        contract,
                        name,
                        base_family,
                    ) else {
                        state.withhold();
                        continue;
                    };
                    state.extend(rows);
                }
            }
        }
        let mut out = Map::<String, Vec<Edge>>::new();
        for (_, state) in families {
            if !state.blocked {
                for (path, e) in state.edges {
                    out.entry(path).or_default().push(e);
                }
            }
        }
        out
    }
}

fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |x| x.0)
}
fn scope(
    path: &str,
    u: &Unit,
    scopes: &Map<String, String>,
    unmarked: &Set<String>,
) -> Option<String> {
    // Default-package declarations are never joined across directories.
    if let Some(p) = scopes.get(path) {
        return Some(format!("project:{p}"));
    }
    (u.package.is_empty() && unmarked.contains(path)).then(|| format!("dir:{}", directory(path)))
}
#[derive(Clone, Copy)]
struct Located<'a> {
    path: &'a str,
    scope: &'a str,
    unit: &'a Unit,
    decl: &'a Decl,
}
struct Census<'a> {
    locations: Map<(String, String), Vec<Located<'a>>>,
    names: Map<(String, String), Vec<Located<'a>>>,
    opaque_scopes: Set<String>,
}
impl<'a> Census<'a> {
    fn new(units: &'a Map<String, Unit>, keys: &'a Map<&str, String>) -> Option<Self> {
        let mut out = Self {
            locations: Map::new(),
            names: Map::new(),
            opaque_scopes: Set::new(),
        };
        let mut count = 0usize;
        for (path, u) in units {
            let Some(sc) = keys.get(path.as_str()) else {
                // A failed source parse omitted from an existing marker census
                // must not silently become proof of project uniqueness.
                if u.opaque {
                    return None;
                }
                continue;
            };
            if u.opaque {
                out.opaque_scopes.insert(sc.clone());
                continue;
            }
            for d in &u.types {
                count += 1;
                if count > MAX_ROWS {
                    return None;
                }
                let loc = Located {
                    path,
                    scope: sc,
                    unit: u,
                    decl: d,
                };
                out.locations
                    .entry((sc.clone(), d.fq.clone()))
                    .or_default()
                    .push(loc);
                out.names
                    .entry((sc.clone(), d.name.clone()))
                    .or_default()
                    .push(loc);
            }
        }
        Some(out)
    }
    fn all(&self) -> impl Iterator<Item = Located<'a>> + '_ {
        self.locations.values().flat_map(|v| v.iter().copied())
    }
    fn unique(&self, sc: &str, fq: &str) -> Option<Located<'a>> {
        if self.opaque_scopes.contains(sc) {
            return None;
        }
        match self.locations.get(&(sc.into(), fq.into()))?.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }
    fn is_unique(&self, l: Located) -> bool {
        self.unique(l.scope, &l.decl.fq)
            .is_some_and(|x| x.path == l.path)
    }
    fn interfaces<'b>(&'b self, sc: &'b str) -> impl Iterator<Item = Located<'a>> + 'b {
        self.all()
            .filter(move |x| x.scope == sc && x.decl.kind == Kind::Interface)
    }
    fn possible_interfaces(&self, l: Located, spelling: &str) -> Vec<Located<'a>> {
        if spelling.contains('.') {
            return self
                .locations
                .get(&(l.scope.into(), spelling.into()))
                .into_iter()
                .flatten()
                .copied()
                .filter(|x| x.decl.kind == Kind::Interface)
                .collect();
        }
        if let Some(full) = l.unit.imports.as_ref().and_then(|m| m.get(spelling)) {
            // Include both explicit import and same-package contender if
            // source authority cannot choose a unique declaration.
            let local = source::fq(&l.unit.package, spelling);
            return [full.as_str(), local.as_str()]
                .into_iter()
                .collect::<Set<_>>()
                .into_iter()
                .flat_map(|f| {
                    self.locations
                        .get(&(l.scope.into(), f.into()))
                        .into_iter()
                        .flatten()
                        .copied()
                })
                .filter(|x| x.decl.kind == Kind::Interface)
                .collect();
        }
        self.names
            .get(&(l.scope.into(), spelling.into()))
            .into_iter()
            .flatten()
            .copied()
            .filter(|x| x.decl.kind == Kind::Interface)
            .collect()
    }
    fn resolve(&self, l: Located, spelling: &str) -> Option<Located<'a>> {
        let imports = l.unit.imports.as_ref()?;
        let fq = if let Some((head, _)) = spelling.split_once('.') {
            if imports.contains_key(head)
                || l.unit.types.iter().any(|d| d.name == head)
                || self
                    .locations
                    .contains_key(&(l.scope.into(), source::fq(&l.unit.package, head)))
            {
                return None;
            }
            spelling.to_owned()
        } else {
            let local = source::fq(&l.unit.package, spelling);
            if let Some(full) = imports.get(spelling) {
                if full != &local
                    && self
                        .locations
                        .contains_key(&(l.scope.into(), local.clone()))
                {
                    return None;
                }
                full.clone()
            } else {
                local
            }
        };
        let target = self.unique(l.scope, &fq)?;
        (target.decl.nominal && (target.decl.public || target.unit.package == l.unit.package))
            .then_some(target)
    }
    // A compatible signature uses exact declaration identity, not bare names
    // or an overload digit from the compiler symbol.
    fn type_key(&self, l: Located, ty: &Ty) -> Option<Ty> {
        match ty {
            Ty::Primitive(v) => Some(Ty::Primitive(v.clone())),
            Ty::Nominal(s) => Some(Ty::Nominal(self.resolve(l, s)?.decl.fq.clone())),
        }
    }
}

struct Authority<'a> {
    nodes: Map<&'a str, Option<(&'a GraphFile, &'a GraphNode)>>,
    pins: Map<&'a str, usize>,
    definitions: Map<&'a str, Option<(&'a str, &'a Occurrence)>>,
    parents: Map<&'a str, Option<&'a str>>,
    refs: Map<(&'a str, &'a str, &'a str, u32, u32), usize>,
    infos: Map<&'a str, Option<(&'a str, &'a Symbol)>>,
    docs: &'a Docs,
}
#[derive(Clone, Copy)]
struct Pin<'a> {
    file: &'a GraphFile,
    node: &'a GraphNode,
    symbol: &'a str,
}
impl<'a> Authority<'a> {
    fn new(files: &'a [GraphFile], docs: &'a Docs) -> Option<Self> {
        let mut a = Self {
            nodes: Map::new(),
            pins: Map::new(),
            definitions: Map::new(),
            parents: Map::new(),
            refs: Map::new(),
            infos: Map::new(),
            docs,
        };
        let mut seen = 0usize;
        for f in files {
            for n in &f.nodes {
                seen += 1;
                if seen > MAX_ROWS {
                    return None;
                }
                a.nodes
                    .entry(n.id.as_str())
                    .and_modify(|v| *v = None)
                    .or_insert(Some((f, n)));
                if let Some(s) = n.scip_symbol.as_deref() {
                    *a.pins.entry(s).or_default() += 1;
                }
            }
            for e in f.edges.iter().filter(|e| e.kind == "contains") {
                seen += 1;
                if seen > MAX_ROWS {
                    return None;
                }
                a.parents
                    .entry(&e.target)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(&e.source));
            }
            for r in &f.references {
                if let Some(target) = r.scip_symbol.as_deref() {
                    seen += 1;
                    if seen > MAX_ROWS {
                        return None;
                    }
                    *a.refs
                        .entry((&r.from_node_id, &r.reference_kind, target, r.line, r.column))
                        .or_default() += 1;
                }
            }
        }
        for (p, d) in docs {
            for o in &d.occurrences {
                seen += 1;
                if seen > MAX_ROWS {
                    return None;
                }
                if o.roles & 1 != 0 {
                    a.definitions
                        .entry(o.symbol.as_str())
                        .and_modify(|v| *v = None)
                        .or_insert(Some((p.as_str(), o)));
                }
            }
            for info in &d.symbols {
                seen = seen.saturating_add(1 + info.relations.len());
                if seen > MAX_ROWS {
                    return None;
                }
                a.infos
                    .entry(info.symbol.as_str())
                    .and_modify(|v| *v = None)
                    .or_insert(Some((p.as_str(), info)));
            }
        }
        Some(a)
    }
    fn pin(&self, l: Located, a: &Anchor, shape: &str, kind: &str) -> Option<Pin<'a>> {
        let (file, node) = self.nodes.get(a.id.as_str())?.as_ref().copied()?;
        if file.path != l.path
            || node.file_path != l.path
            || node.language != "java"
            || node.kind != kind
            || node.name != a.name
        {
            return None;
        }
        let d = self.docs.get(l.path)?;
        let symbol = node.scip_symbol.as_deref()?;
        if self.pins.get(symbol) != Some(&1) {
            return None;
        }
        let header = scip_header(symbol)?;
        let (display, actual_shape) = descriptor::full(symbol)?;
        if header.scheme != "scip-java" || actual_shape != shape || display.as_ref() != a.name {
            return None;
        }
        let line = file.source.as_deref()?.split('\n').nth(a.line)?;
        let line = line.strip_suffix('\r').unwrap_or(line);
        let (definition_path, o) = self.definitions.get(symbol)?.as_ref().copied()?;
        let (r, c, er, ec) = o.span()?;
        if definition_path != l.path
            || r != er
            || r as usize != a.line
            || byte_column(line, c, d.encoding).ok().flatten() != Some(a.byte_start)
            || byte_column(line, ec, d.encoding).ok().flatten() != Some(a.byte_end)
            || line.get(a.byte_start..a.byte_end) != Some(a.name.as_str())
        {
            return None;
        }
        Some(Pin { file, node, symbol })
    }
    fn type_pin(&self, l: Located) -> Option<Pin<'a>> {
        let a = l.decl.anchor.as_ref()?;
        let kind = match l.decl.kind {
            Kind::Class => "class",
            Kind::Interface => "interface",
            Kind::Other => return None,
        };
        let pin = self.pin(l, a, "type", kind)?;
        (scip_header(pin.symbol)?.descriptor == format!("{}#", l.decl.fq.replace('.', "/")))
            .then_some(pin)
    }
    fn method_pin(&self, l: Located, m: &Method, owner: Pin<'a>) -> Option<Pin<'a>> {
        let pin = self.pin(l, &m.anchor, "method", "method")?;
        let tail = pin.symbol.strip_prefix(owner.symbol)?;
        let suffix = tail.strip_prefix(m.anchor.name.as_str())?;
        // Full opaque overload identity is the join key; do not infer a
        // parameter count or signature from the disambiguator.
        if !suffix.starts_with('(') || !suffix.ends_with(").") {
            return None;
        }
        // Actual source ownership in the extracted graph must agree as well.
        (*self.parents.get(pin.node.id.as_str())? == Some(owner.node.id.as_str())).then_some(pin)
    }
    fn info(&self, p: Pin) -> Option<&'a Symbol> {
        let (path, info) = self.infos.get(p.symbol)?.as_ref().copied()?;
        (path == p.file.path).then_some(info)
    }
    fn relation(&self, from: Pin, to: Pin, kind: &str) -> bool {
        self.info(from).is_some_and(|i| {
            i.relations
                .iter()
                .filter(|r| r.implementation && r.symbol == to.symbol)
                .count()
                == 1
        }) && self.refs.get(&(
            from.node.id.as_str(),
            kind,
            to.symbol,
            from.node.start_line,
            from.node.start_column,
        )) == Some(&1)
    }
}
#[derive(Clone)]
struct Member<'a, 'p> {
    source: &'a Method,
    pin: Pin<'p>,
    result: Ty,
}
fn resolved_family<'a, 'p>(
    authority: &Authority<'p>,
    census: &Census,
    l: Located<'a>,
    owner: Pin<'p>,
    family: &'a Family,
) -> Option<Map<Vec<Ty>, Member<'a, 'p>>> {
    if family.overflow || l.decl.opaque_members || family.members.is_empty() {
        return None;
    }
    let mut out = Map::new();
    for m in &family.members {
        let m = m.as_ref()?;
        let key = m
            .params
            .iter()
            .map(|t| census.type_key(l, t))
            .collect::<Option<Vec<_>>>()?;
        let result = census.type_key(l, &m.result)?;
        let pin = authority.method_pin(l, m, owner)?;
        if out
            .insert(
                key,
                Member {
                    source: m,
                    pin,
                    result,
                },
            )
            .is_some()
        {
            return None;
        }
    }
    Some(out)
}
fn certify_family(
    authority: &Authority,
    census: &Census,
    implement: Located,
    contract: Located,
    name: &str,
    base_family: &Family,
) -> Option<Vec<(String, Edge)>> {
    if implement.decl.kind != Kind::Class
        || !implement.decl.eligible
        || !contract.decl.eligible
        || !census.is_unique(implement)
        || !census.is_unique(contract)
        || implement.scope != contract.scope
        || (contract.unit.package.is_empty()
            && directory(implement.path) != directory(contract.path))
    {
        return None;
    }
    let iowner = authority.type_pin(implement)?;
    let cowner = authority.type_pin(contract)?;
    if !authority.relation(iowner, cowner, "implements") {
        return None;
    }
    let base = resolved_family(authority, census, contract, cowner, base_family)?;
    let actual = resolved_family(
        authority,
        census,
        implement,
        iowner,
        implement.decl.families.get(name)?,
    )?;
    let base_symbols: Set<_> = base.values().map(|m| m.pin.symbol).collect();
    let mut out = Vec::new();
    for (signature, required) in &base {
        let body = actual.get(signature)?;
        if required.result != body.result
            || !authority.relation(body.pin, required.pin, "overrides")
        {
            return None;
        }
        // An altered artifact can link valid anchored overloads incorrectly.
        // Require only the matching forward relation within this whole family.
        let mut related = authority
            .info(body.pin)?
            .relations
            .iter()
            .filter(|r| r.implementation && base_symbols.contains(r.symbol.as_str()));
        if related.next()?.symbol != required.pin.symbol || related.next().is_some() {
            return None;
        }
        let a = &required.source.anchor;
        out.push((contract.path.into(),Edge{
            source:required.pin.node.id.clone(), target:body.pin.node.id.clone(),
            kind:"calls".into(), line:Some(a.line.try_into().ok().and_then(|n:u32|n.checked_add(1))?), column:Some(a.utf16_column),
            provenance:"heuristic".into(),
            metadata:serde_json::json!({"basis":"java:scip-implementation-candidate","synthesizedBy":"interface-impl","derivedFrom":"scip","dispatch":"possible-virtual","runtimeVerified":false}),
        }));
    }
    Some(out)
}
type FamilyKey = (String, String, String);
fn key(contract: Located, name: &str) -> FamilyKey {
    (contract.scope.into(), contract.decl.fq.clone(), name.into())
}
fn block(states: &mut Map<FamilyKey, Candidates>, contract: Located) {
    for name in contract.decl.families.keys() {
        states.entry(key(contract, name)).or_default().withhold();
    }
}
#[derive(Default)]
struct Candidates {
    blocked: bool,
    edges: Vec<(String, Edge)>,
    targets: Map<String, Set<String>>,
}
impl Candidates {
    fn withhold(&mut self) {
        self.blocked = true;
        self.edges.clear();
        self.targets.clear();
    }
    fn extend(&mut self, rows: Vec<(String, Edge)>) {
        if self.blocked {
            return;
        }
        for (path, e) in rows {
            let set = self.targets.entry(e.source.clone()).or_default();
            if !set.insert(e.target.clone()) || set.len() > FAMILY_LIMIT {
                self.withhold();
                return;
            }
            self.edges.push((path, e));
        }
    }
}

#[cfg(test)]
mod tests;
