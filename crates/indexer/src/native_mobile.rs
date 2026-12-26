//! Static React Native and Expo bindings. A platform alternative is not a function call.
mod events;
mod expo;
mod js;
mod kotlin_legacy;
mod legacy;
mod manifest;
mod sites;
pub(crate) mod standalone;
use super::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Node as Row, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum Family {
    Expo,
    Legacy,
}
#[derive(Clone)]
struct Def {
    owner: String,
    module: String,
    method: String,
    platform: &'static str,
    family: Family,
    row: Row,
    existing: bool,
}
struct Call {
    owner: String,
    module: String,
    method: String,
    family: Family,
    line: u32,
    col: u32,
}
struct Render {
    owner: String,
    reference: Reference,
}
#[derive(Default)]
struct Unit {
    events: events::Facts,
    defs: Vec<Def>,
    sites: Vec<sites::Site>,
    prefix_modules: BTreeSet<String>,
    owners: BTreeSet<(Family, String, &'static str, String)>,
    specs: Vec<Row>,
    native_views: Vec<Row>,
    calls: Vec<Call>,
    renders: Vec<Render>,
    kotlin_legacy: BTreeMap<String, String>,
    kotlin_defs: Vec<Def>,
    kotlin_literal_modules: Vec<String>,
    kotlin_factory_refs: Vec<(String, bool)>,
    kotlin_qualified_providers: Vec<(String, String)>,
    kotlin_opaque: bool,
}
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn f<'a>(n: Node<'a>, key: &str) -> Option<Node<'a>> {
    n.child_by_field_name(key)
}
fn t<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn find<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    kids(n).find(|c| c.kind() == k)
}
fn ident(s: &str) -> bool {
    crate::resolution::ident(s)
}
fn string(n: Node<'_>, src: &str) -> Option<String> {
    let s = t(n, src);
    let rest = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .or_else(|| s.strip_prefix('\'')?.strip_suffix('\''))?;
    ident(rest).then(|| rest.into())
}
fn at(n: Node<'_>, src: &str) -> (u32, u32) {
    let p = n.start_position();
    (
        p.row as u32 + 1,
        src[n.start_byte() - p.column..n.start_byte()]
            .encode_utf16()
            .count() as u32,
    )
}
fn at_byte(s: &str, b: usize) -> (u32, u32) {
    let p = &s[..b];
    (
        p.bytes().filter(|v| *v == b'\n').count() as u32 + 1,
        p.rsplit('\n').next().unwrap_or("").encode_utf16().count() as u32,
    )
}
fn parse<'s>(lang: &str, s: &'s str) -> Option<tree_sitter::Tree> {
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
    p.parse(s, None)
}
/// Fragment inspection keeps its historical syntax-only identity. Never use
/// this constructor for a graph-published generated declaration.
fn syntax_node(g: &GraphFile, kind: &str, name: &str, l: u32, c: u32, qual: &str, tag: &str) -> Row {
    let id = crate::route_candidates::identity::mobile(&g.path, tag, kind, qual, name, l, c);
    node_row(g, kind, name, (l, c), qual, tag, id)
}

#[derive(Clone, Copy)]
enum PublishedMobile {
    ExpoModule,
    RnExport,
    FabricComponent,
}
fn published_node(
    g: &GraphFile,
    name: &str,
    l: u32,
    c: u32,
    qual: &str,
    category: PublishedMobile,
) -> Row {
    let (namespace, tag, kind) = match category {
        PublishedMobile::ExpoModule => ("expo-module", "expo-module", "method"),
        PublishedMobile::RnExport => ("rn-export", "rn-export", "method"),
        PublishedMobile::FabricComponent => ("fabric-component", "fabric-spec", "component"),
    };
    let line = l.to_string();
    let column = c.to_string();
    let id = crate::route_candidates::bounded_framework_id(
        namespace,
        &[kind, &g.path, tag, qual, name, &line, &column],
    )
    .expect("fixed mobile graph identity namespace");
    node_row(g, kind, name, (l, c), qual, tag, id)
}

fn node_row(
    g: &GraphFile,
    kind: &str,
    name: &str,
    position: (u32, u32),
    qual: &str,
    tag: &str,
    id: String,
) -> Row {
    let (l, c) = position;
    Row {
        id,
        name: name.into(),
        kind: kind.into(),
        qualified_name: format!("{}::{qual}", g.path),
        file_path: g.path.clone(),
        language: g.language.clone(),
        start_line: l,
        end_line: l,
        start_column: c,
        end_column: c + name.encode_utf16().count() as u32,
        metadata: serde_json::json!({"synthesizedBy":tag,"isExported":true}),
        ..Default::default()
    }
}
fn symbol<'a>(g: &'a GraphFile, k: &str, n: &str, line: u32, end: u32) -> Option<&'a Row> {
    let mut m = g
        .nodes
        .iter()
        .filter(|r| r.kind == k && r.name == n && r.start_line == line && r.end_line == end);
    let id = m.next()?;
    m.next().is_none().then_some(id)
}
fn edge(src: &str, dst: &str, kind: &str, site: (u32, u32), tag: &str, key: &str) -> Edge {
    Edge {
        source: src.into(),
        target: dst.into(),
        kind: kind.into(),
        line: Some(site.0),
        column: Some(site.1),
        provenance: "heuristic".into(),
        metadata: serde_json::json!({"synthesizedBy":tag,"binding":key}),
        ..Default::default()
    }
}
#[derive(Default)]
pub(crate) struct Bridge {
    units: BTreeMap<String, Unit>,
    contexts: BTreeMap<String, manifest::Package>,
    jvm: BTreeMap<String, kotlin_legacy::JvmCensus>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, g: &GraphFile, s: &str) {
        let mut u = Unit::default();
        if matches!(g.language.as_str(), "java" | "kotlin") {
            self.jvm
                .insert(g.path.clone(), kotlin_legacy::JvmCensus::inspect(g, s));
        }
        match g.language.as_str() {
            "kotlin" => {
                if s.contains("Module") {
                    expo::scan(&mut u, g, s);
                }
                if s.contains("getName") {
                    kotlin_legacy::scan(&mut u, g, s);
                }
                u.kotlin_opaque |= kotlin_legacy::uncertain_kotlin_provider(s);
            }
            "swift" if s.contains("Module") => expo::scan(&mut u, g, s),
            "java" if s.contains("ReactContextBaseJavaModule") || s.contains("ReactPackage") => {
                legacy::java(&mut u, g, s);
            }
            "objc" if s.contains("RCT") => legacy::objc(&mut u, g, s),
            "javascript" | "typescript" | "jsx" | "tsx" => js::scan(&mut u, g, s),
            _ => return,
        }
        if !(u.defs.is_empty()
            && u.owners.is_empty()
            && u.specs.is_empty()
            && u.calls.is_empty()
            && u.renders.is_empty()
            && u.native_views.is_empty()
            && u.events.is_empty()
            && u.sites.is_empty()
            && u.kotlin_literal_modules.is_empty()
            && u.kotlin_factory_refs.is_empty()
            && !u.kotlin_opaque)
        {
            self.units.insert(g.path.clone(), u);
        }
    }
    pub(crate) fn project_scopes(&mut self, dir: &Dir) -> anyhow::Result<BTreeMap<String, String>> {
        let kotlin = self.units.values().any(|u| !u.kotlin_legacy.is_empty());
        let keys = self
            .units
            .iter()
            .filter(|(_, u)| {
                kotlin
                    || !u.defs.is_empty()
                    || !u.owners.is_empty()
                    || !u.specs.is_empty()
                    || !u.calls.is_empty()
                    || !u.renders.is_empty()
                    || !u.native_views.is_empty()
                    || !u.events.is_empty()
                    || !u.sites.is_empty()
            })
            .map(|(p, _)| p)
            .chain(self.jvm.keys().filter(|_| kotlin))
            .collect::<BTreeSet<_>>();
        self.contexts = manifest::project_scopes(dir, keys.into_iter())?;
        self.contexts
            .iter()
            .map(|(p, d)| Ok((p.clone(), serde_json::to_string(d)?)))
            .collect()
    }
    pub(crate) fn apply(
        self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        es: &Modules,
        paths: &Paths,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = events::join(&self.units, &self.contexts, covered);
        let mut owners = BTreeMap::<(&str, Family, &str, &str), BTreeSet<(&str, &str)>>::new();
        let mut definitions =
            BTreeMap::<(&str, Family, &str, &str, &str), Vec<(&str, &Def)>>::new();
        let mut specs = BTreeMap::<&str, &Row>::new();
        let mut views = BTreeMap::<(&str, &str), Vec<(&str, &Row)>>::new();
        for (path, u) in &self.units {
            let Some(cx) = self.contexts.get(path) else {
                continue;
            };
            for (fam, module, plat, owner) in &u.owners {
                if cx.allowed(*fam) {
                    owners
                        .entry((&cx.root, *fam, module, *plat))
                        .or_default()
                        .insert((path, owner));
                }
            }
            for d in &u.defs {
                if cx.allowed(d.family) {
                    definitions
                        .entry((&cx.root, d.family, &d.module, &d.method, d.platform))
                        .or_default()
                        .push((path, d));
                }
            }
            if cx.rn {
                if let [spec] = u.specs.as_slice() {
                    specs.insert(path, spec);
                }
                for r in &u.native_views {
                    views
                        .entry((&cx.root, &r.name))
                        .or_default()
                        .push((path, r));
                }
            }
        }
        // Keep ambiguities in the census even when a candidate is compiler-owned:
        // SCIP covering one duplicate must not make another same-name declaration unique.
        let kotlin = kotlin_legacy::Authority::new(&self.jvm, &self.units, &self.contexts);
        let mut active = BTreeMap::<(&str, Family, &str, &str), Vec<(&str, &Def)>>::new();
        for ((root, fam, modu, method, plat), ds) in definitions {
            let [(path, d)] = ds.as_slice() else { continue };
            if plat == "ios"
                && d.family == Family::Legacy
                && self.units[*path].prefix_modules.contains(modu)
                && !self.contexts[*path].prefix_073
            {
                continue;
            }
            if owners
                .get(&(root, fam, modu, plat))
                .is_none_or(|v| v.len() != 1)
                || covered.contains(*path)
            {
                continue;
            }
            active
                .entry((root, fam, modu, method))
                .or_default()
                .push((*path, *d));
        }
        // A newly supported Kotlin witness cannot change legacy Java/ObjC or
        // Expo admission. Qualify it independently after the old owner census.
        for (path, u) in &self.units {
            let Some(cx) = self.contexts.get(path) else {
                continue;
            };
            for d in &u.kotlin_defs {
                let Some(fqn) = u.kotlin_legacy.get(&d.owner) else {
                    continue;
                };
                if owners.contains_key(&(
                    cx.root.as_str(),
                    Family::Legacy,
                    d.module.as_str(),
                    "android",
                )) || !kotlin.permits(path, cx, d, fqn, covered)
                {
                    continue;
                }
                active
                    .entry((&cx.root, Family::Legacy, &d.module, &d.method))
                    .or_default()
                    .push((path, d));
            }
        }
        let mut native_by_path: BTreeMap<&str, Vec<&Def>> = BTreeMap::new();
        for defs in active.values() {
            for (path, d) in defs {
                native_by_path.entry(path).or_default().push(d);
            }
            if let [(left, a), (right, b)] = defs.as_slice() {
                if a.platform != b.platform {
                    for (p, from, to) in [(left, a, b), (right, b, a)] {
                        out.entry((*p).into()).or_default().push(edge(
                            &from.row.id,
                            &to.row.id,
                            "platform_alternative",
                            (from.row.start_line, from.row.start_column),
                            "mobile-platform-alternative",
                            &format!("{}.{}", from.module, from.method),
                        ));
                    }
                }
            }
        }
        let mut provider_counts = BTreeMap::new();
        for (p, spec) in &specs {
            if let Some(cx) = self.contexts.get(*p) {
                if cx
                    .spec_dir
                    .as_ref()
                    .is_some_and(|d| std::path::Path::new(p).starts_with(d))
                {
                    *provider_counts
                        .entry((cx.root.as_str(), spec.name.as_str()))
                        .or_insert(0usize) += 1;
                }
            }
        }
        for g in files {
            let Some(cx) = self.contexts.get(&g.path) else {
                continue;
            };
            if covered.contains(g.path.as_str()) {
                continue;
            }
            let Some(u) = self.units.get(&g.path) else {
                continue;
            };
            let path = g.path.clone();
            let result = out.entry(path.clone()).or_default();
            for site in u.sites.iter().filter(|s| cx.allowed(s.family)) {
                site.publish(g, result);
            }
            if let Some(defs) = native_by_path.get(path.as_str()) {
                for d in defs {
                    if !d.existing {
                        if !g.nodes.iter().any(|r| r.id == d.row.id) {
                            g.nodes.push(d.row.clone());
                            result.push(edge(
                                &d.owner,
                                &d.row.id,
                                "contains",
                                (d.row.start_line, d.row.start_column),
                                "mobile-native-export",
                                &d.module,
                            ));
                        }
                    }
                }
            }
            if let Some(spec) = specs.get(path.as_str()) {
                if let Some(file) = g.nodes.iter().find(|r| r.kind == "file") {
                    result.push(edge(
                        &file.id,
                        &spec.id,
                        "contains",
                        (spec.start_line, spec.start_column),
                        "fabric-spec",
                        &spec.name,
                    ));
                }
                g.nodes.push((*spec).clone());
                if let Some(class) = cx.providers.get(&spec.name).filter(|_| {
                    cx.spec_dir
                        .as_ref()
                        .is_some_and(|d| std::path::Path::new(&path).starts_with(d))
                        && provider_counts.get(&(cx.root.as_str(), spec.name.as_str())) == Some(&1)
                }) {
                    if let Some([(p, target)]) = views.get(&(&cx.root, class)).map(Vec::as_slice) {
                        if !covered.contains(*p) {
                            result.push(edge(
                                &spec.id,
                                &target.id,
                                "implements_native_view",
                                (spec.start_line, spec.start_column),
                                "fabric-component-provider",
                                &spec.name,
                            ));
                        }
                    }
                }
            }
            let mut seen = BTreeSet::new();
            for c in &u.calls {
                if !cx.allowed(c.family) {
                    continue;
                }
                if let Some(defs) = active.get(&(
                    cx.root.as_str(),
                    c.family,
                    c.module.as_str(),
                    c.method.as_str(),
                )) {
                    for (target_path, d) in defs {
                        if seen.insert((&c.owner, &d.row.id, c.line, c.col)) {
                            let mut edge = edge(
                                &c.owner,
                                &d.row.id,
                                "calls",
                                (c.line, c.col),
                                "mobile-native-call",
                                &format!("{}.{}", c.module, c.method),
                            );
                            if self.units[*target_path]
                                .kotlin_legacy
                                .contains_key(&d.owner)
                            {
                                edge.metadata["basis"] =
                                    serde_json::json!("kotlin-explicit-legacy-factory");
                                edge.metadata["runtimeVerified"] = serde_json::json!(false);
                                edge.metadata["hostActivationVerified"] = serde_json::json!(false);
                            }
                            result.push(edge)
                        }
                    }
                }
            }
            for r in &u.renders {
                let Some((p, name)) =
                    es.target_with_default(paths, &path, &r.reference, true, |p| {
                        specs.contains_key(p)
                    })
                else {
                    continue;
                };
                if name != "default"
                    || covered.contains(p.as_str())
                    || self
                        .contexts
                        .get(&p)
                        .is_none_or(|other| other.root != cx.root)
                {
                    continue;
                }
                if let Some(target) = specs.get(p.as_str()) {
                    result.push(edge(
                        &r.owner,
                        &target.id,
                        "calls",
                        (r.reference.line, r.reference.column),
                        "jsx-render",
                        &target.name,
                    ));
                }
            }
        }
        out
    }
}
