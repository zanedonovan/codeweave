//! Module-local Java source relations. Package names and explicit annotations
//! are evidence of declarations, not confirmation of runtime framework wiring.
mod dispatch;
mod fragments;
mod ibatis;
mod imported_callbacks;
mod java;
mod local_fields;
mod scopes;
mod static_reads;
mod typed_fields;
use super::spring_events::Unit;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Parser};
#[derive(Default)]
pub(super) struct Bridge {
    declared: dispatch::Declarations,
    callbacks: imported_callbacks::Callbacks,
    typed: typed_fields::Fields,
    static_reads: static_reads::Reads,
    local: BTreeMap<String, Vec<Edge>>,
    unmarked: BTreeSet<String>,
    paths: BTreeSet<String>,
    units: BTreeMap<String, Java>,
    mapper: BTreeMap<String, String>,
    unproven_mapper: BTreeSet<String>,
    ibatis: ibatis::Catalog,
    scope: BTreeMap<String, String>,
}
#[derive(Default)]
struct Java {
    types: Vec<Type>,
    imports: Vec<(String, String, u32, u32)>, // namespace-node, FQN
    fields: Vec<(String, String, u32, u32)>,  // field-node, declared FQN
    calls: Vec<(String, String, String, u32, u32)>, // caller-node, resolved field type, method
    config: Vec<Config>,
}
struct Type {
    fq: String,
    id: String,
    kind: String,
    exposed: bool,
    methods: BTreeMap<String, Vec<Member>>,
    implements: Vec<String>,
}
struct Member {
    id: String,
    line: u32,
    col: u32,
    public: bool,
    noargs: bool,
    abstract_: bool,
    sql_override: bool,
    returns: Option<String>,
}
struct Config {
    node: Node,
    keys: BTreeSet<String>,
    prefix: bool,
}
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn point(n: Ast<'_>, s: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        s[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn edge(src: &str, dst: &str, kind: &str, line: u32, col: u32, basis: &str) -> Edge {
    Edge {
        source: src.into(),
        target: dst.into(),
        kind: kind.into(),
        line: Some(line),
        column: Some(col),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"basis":basis,"runtimeVerified":false}),
    }
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str) {
        match f.language.as_str() {
            "java" => {
                self.callbacks.preflight(f, src);
                let mut p = Parser::new();
                let Some(tree) = cg_kernel::grammar_for("java")
                    .and_then(|g| p.set_language(&g).ok())
                    .and_then(|_| p.parse(src, None))
                else {
                    self.callbacks.invalidate();
                    return;
                };
                if tree.root_node().has_error() {
                    self.callbacks.invalidate();
                    return;
                }
                let local = local_fields::edges(f, src, tree.root_node());
                if !local.is_empty() {
                    self.local.insert(f.path.clone(), local);
                }
                self.callbacks.scan(f, tree.root_node(), src);
                let symbols = java::Symbols::new(f);
                self.declared.scan(f, tree.root_node(), src, &symbols);
                self.typed.scan(f, tree.root_node(), src, &symbols);
                self.static_reads.scan(f, tree.root_node(), src);
                let unit = java::scan(f, src, tree.root_node(), &symbols);
                self.units.insert(f.path.clone(), unit);
            }
            "xml" => {
                self.ibatis.scan(f, src);
                match cg_extract::mybatis_mapper_authority(src) {
                    Ok(Some(ns)) => {
                        self.mapper.insert(f.path.clone(), ns.into());
                    }
                    Err(_) => {
                        self.unproven_mapper.insert(f.path.clone());
                    }
                    Ok(None) => return,
                }
            }
            "yaml" | "properties" if f.nodes.iter().any(|n| n.kind == "constant") => (),
            _ => return,
        }
        self.paths.insert(f.path.clone());
    }
    pub fn managed_static_refs(&self, path: &str) -> impl Iterator<Item = usize> + '_ {
        self.static_reads.managed(path)
    }
    pub fn scopes(
        &mut self,
        dir: &cap_std::fs::Dir,
    ) -> anyhow::Result<(&BTreeMap<String, String>, &BTreeSet<String>)> {
        self.scope = scopes::discover(dir, &self.paths, &mut self.unmarked)?;
        Ok((&self.scope, &self.unmarked))
    }
    pub fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        values_enabled: bool,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = self.declared.apply(&self.scope, covered);
        if values_enabled {
            for (path, edges) in self.callbacks.apply(files, covered, &self.scope, &self.unmarked) {
                out.entry(path).or_default().extend(edges);
            }
        }
        for (path, rows) in self.ibatis.apply(covered) {
            out.entry(path).or_default().extend(rows);
        }
        for (p, es) in self
            .static_reads
            .apply(files, &self.scope, &self.unmarked, covered)
        {
            out.entry(p).or_default().extend(es);
        }

        for (path, rows) in self.local {
            if !covered.contains(path.as_str()) {
                out.entry(path).or_default().extend(rows);
            }
        }
        for (p, es) in self
            .typed
            .apply(files, &self.scope, &self.unmarked, covered)
        {
            out.entry(p).or_default().extend(es)
        }
        let mut types = BTreeMap::<(&str, &str), Vec<(&str, &Type)>>::new();
        for (p, u) in &self.units {
            if let Some(sc) = self.scope.get(p) {
                for ty in &u.types {
                    types.entry((sc, &ty.fq)).or_default().push((p, ty))
                }
            }
        }
        // Unsupported import or annotation syntax in a second definition is
        // still conflicting evidence; never infer uniqueness from eligible rows alone.
        let mut counts = BTreeMap::<(String, String), usize>::new();
        for f in files.iter().filter(|f| f.language == "java") {
            let Some(sc) = self.scope.get(&f.path) else {
                continue;
            };
            for n in f
                .nodes
                .iter()
                .filter(|n| matches!(n.kind.as_str(), "class" | "interface" | "enum" | "struct"))
            {
                if let Some((pkg, name)) = n.qualified_name.split_once("::") {
                    if crate::resolution::ident(name) {
                        *counts
                            .entry((sc.clone(), format!("{pkg}.{name}")))
                            .or_default() += 1;
                    }
                }
            }
        }
        let mut xml = BTreeMap::<(String, String), Vec<(String, String, bool)>>::new();
        let mut fragments = fragments::Catalog::default();
        let unproven_scopes: BTreeSet<_> = self
            .unproven_mapper
            .iter()
            .filter_map(|path| self.scope.get(path).map(String::as_str))
            .collect();
        let mut config = BTreeMap::<(String, String), Vec<(String, String, String)>>::new();
        for f in files.iter() {
            let Some(sc) = self.scope.get(&f.path) else {
                continue;
            };
            if let Some(ns) = self
                .mapper
                .get(&f.path)
                .filter(|_| !unproven_scopes.contains(sc.as_str()))
            {
                for n in f.nodes.iter().filter(|n| n.kind == "method") {
                    fragments.record(sc, ns, n);
                    if n.signature.as_deref() != Some("<sql>") {
                        let Some(id) = n.qualified_name.strip_prefix(&format!("{ns}::")) else {
                            continue;
                        };
                        if !crate::resolution::ident(id) {
                            continue;
                        }
                        let key = (sc.clone(), format!("{ns}::{id}"));
                        let ordinary = n
                            .signature
                            .as_deref()
                            .is_some_and(|s| !s.contains("databaseId="));
                        xml.entry(key)
                            .or_default()
                            .push((f.path.clone(), n.id.clone(), ordinary));
                    }
                }
            } else if matches!(f.language.as_str(), "properties" | "yaml") {
                for n in f
                    .nodes
                    .iter()
                    .filter(|n| n.kind == "constant" && java::key(&n.qualified_name))
                {
                    config
                        .entry((sc.clone(), java::normalized(&n.qualified_name)))
                        .or_default()
                        .push((f.path.clone(), n.id.clone(), n.qualified_name.clone()));
                }
            }
        }
        for f in files
            .iter_mut()
            .filter(|f| !covered.contains(f.path.as_str()))
        {
            let Some(sc) = self.scope.get(&f.path) else {
                continue;
            };
            let mut add = |e: Edge| {
                out.entry(f.path.clone()).or_default().push(e);
            };
            if let Some(ns) = self
                .mapper
                .get(&f.path)
                .filter(|_| !unproven_scopes.contains(sc.as_str()))
            {
                let owners: BTreeMap<&str, &Node> =
                    f.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
                for r in &f.references {
                    if r.reference_kind != "references" {
                        continue;
                    }
                    // Keep the mapper's local fragment syntax, or visibly qualified FQN, but no interpolated identifier.
                    let Some((namespace, id)) = r.reference_name.rsplit_once("::") else {
                        continue;
                    };
                    let namespace = namespace.replace("::", ".");
                    if !crate::resolution::ident(id) {
                        continue;
                    }
                    let Some(&owner) = owners.get(r.from_node_id.as_str()) else {
                        continue;
                    };
                    if let Some(target) = fragments.target(sc, ns, &namespace, id, owner) {
                        if !covered.contains(target.path.as_str()) && target.id != owner.id {
                            let mut e = edge(
                                &owner.id,
                                &target.id,
                                "references",
                                r.line,
                                r.column,
                                "mybatis:include",
                            );
                            if let Some(db) = owner.metadata.get("mybatisDatabaseId") {
                                e.metadata["sourceDatabaseId"] = db.clone();
                            }
                            add(e);
                        }
                    }
                }
            }
            let Some(u) = self.units.get(&f.path) else {
                continue;
            };
            let find = |fq: &str| {
                if counts.get(&(sc.clone(), fq.to_string())) != Some(&1) {
                    return None;
                }
                types
                    .get(&(sc.as_str(), fq))
                    .and_then(|v| match v.as_slice() {
                        [(p, t)] if t.exposed && !covered.contains(*p) => Some(*t),
                        _ => None,
                    })
            };
            for (id, ty, l, c) in &u.imports {
                if let Some(t) = find(ty) {
                    add(edge(id, &t.id, "imports", *l, *c, "java:explicit-import"))
                }
            }
            for (id, ty, l, c) in &u.fields {
                if let Some(t) = find(ty) {
                    add(edge(
                        id,
                        &t.id,
                        "references",
                        *l,
                        *c,
                        "java:declared-field-type",
                    ))
                }
            }
            for (id, fq, name, l, c) in &u.calls {
                if let Some([m]) = find(fq)
                    .and_then(|t| t.methods.get(name))
                    .map(Vec::as_slice)
                {
                    if m.public && m.noargs {
                        add(edge(id, &m.id, "calls", *l, *c, "java:declared-receiver"))
                    }
                }
            }
            for t in &u.types {
                if find(&t.fq).is_none() {
                    continue;
                }
                for interface in &t.implements {
                    if let Some(i) = find(interface).filter(|i| i.kind == "interface") {
                        add(edge(
                            &t.id,
                            &i.id,
                            "implements",
                            f.nodes
                                .iter()
                                .find(|n| n.id == t.id)
                                .map_or(1, |n| n.start_line),
                            0,
                            "java:implements-clause",
                        ));
                        for (n, ms) in &t.methods {
                            if let ([m], Some([base])) =
                                (ms.as_slice(), i.methods.get(n).map(Vec::as_slice))
                            {
                                if m.public
                                    && m.noargs
                                    && !m.abstract_
                                    && base.public
                                    && base.noargs
                                    && base.abstract_
                                    && m.returns.is_some()
                                    && m.returns == base.returns
                                {
                                    add(edge(
                                        &m.id,
                                        &base.id,
                                        "overrides",
                                        m.line,
                                        m.col,
                                        "java:declared-interface-method",
                                    ))
                                }
                            }
                        }
                    }
                }
                if t.kind != "interface" {
                    continue;
                }
                for (n, ms) in &t.methods {
                    let [m] = ms.as_slice() else { continue };
                    if !m.public || !m.abstract_ || m.sql_override {
                        continue;
                    }
                    let Some([(dst, id, true)]) = xml
                        .get(&(sc.clone(), format!("{}::{n}", t.fq)))
                        .map(Vec::as_slice)
                    else {
                        continue;
                    };
                    if !covered.contains(dst.as_str()) {
                        add(edge(
                            &m.id,
                            id,
                            "calls",
                            m.line,
                            m.col,
                            "mybatis:statement-candidate",
                        ))
                    }
                }
            }
            for c in &u.config {
                for k in &c.keys {
                    let Some(matches) = config.get(&(sc.clone(), java::normalized(k))) else {
                        continue;
                    };
                    let mut eligible = matches
                        .iter()
                        .filter(|(_, _, name)| name == k || c.prefix || java::canonical(k));
                    let Some((p, id, _)) = eligible.next() else {
                        continue;
                    };
                    if eligible.next().is_none() && !covered.contains(p.as_str()) {
                        add(edge(
                            &c.node.id,
                            id,
                            "references",
                            c.node.start_line,
                            c.node.start_column,
                            "spring:property-declaration",
                        ))
                    }
                }
                f.nodes.push(c.node.clone());
            }
        }
        out
    }
}
