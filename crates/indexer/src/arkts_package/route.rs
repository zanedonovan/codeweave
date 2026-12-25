//! Possible page-source navigation from one direct ArkUI router literal.
//! No SDK, configured route table, deployment or runtime assertion.
use super::{arity, at, children, field, one, ordinary_method, state, text, tok, Facts};
use crate::corpus::held_names::{self, Kind, Observation, State};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use tree_sitter::Node;

const MAX_BYTES: usize = 128 * 1024;
const MAX_MEMBERS: usize = 64;
pub(super) const MAX_PAGES: usize = 1024;
const MAX_SITES: usize = 1024;
const MAX_PROBES: usize = 4096;
const PROVIDER: &str = "@ohos.router";
const CONFIGS: &[&str] = &[
    "oh-package.json5",
    "oh-package-lock.json5",
    "package.json",
    "tsconfig.json",
    "jsconfig.json",
    "build-profile.json5",
    "module.json5",
    "app.json5",
    "hvigorfile.ts",
    "hvigorfile.js",
];
const PACKAGE_DIRS: &[&str] = &["oh_modules", "node_modules"];

fn part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}
fn page_url(s: &str) -> bool {
    s.len() <= 512
        && s.starts_with("pages/")
        && s.split('/').count() <= 8
        && s.split('/').all(part)
        && s.rsplit('/').next().is_some_and(crate::resolution::ident)
}
fn source_root(path: &str) -> Option<&str> {
    let (module, rel) = path.split_once("/src/main/ets/")?;
    if !part(module)
        || crate::corpus::hard_scope_dir(Path::new(""), module)
        || !page_url(rel.strip_suffix(".ets")?)
    {
        return None;
    }
    Some(module)
}
pub(super) fn source_path(path: &str) -> bool {
    source_root(path).is_some()
}
#[cfg(target_os = "linux")]
pub(super) fn config_name(name: &str) -> bool {
    CONFIGS.contains(&name)
}

fn quoted<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let raw = text(n, s);
    let q = raw.as_bytes().first().copied()?;
    if !matches!(q, b'\'' | b'"') || raw.as_bytes().last() != Some(&q) || raw.len() < 2 {
        return None;
    }
    let body = &raw[1..raw.len() - 1];
    (!body.contains(['\\', '\'', '"']) && body.bytes().all(|c| c.is_ascii_graphic() || c == b' '))
        .then_some(body)
}
fn direct_import<'a>(n: Node<'a>, s: &str) -> Option<Node<'a>> {
    if n.kind() != "import_statement"
        || tok(n, "type")
        || quoted(n.child_by_field_name("source")?, s)? != PROVIDER
    {
        return None;
    }
    let clause = one(children(n).filter(|v| v.kind() == "import_clause"))?;
    let local = one(children(clause))?;
    (local.kind() == "identifier"
        && text(local, s) == "router"
        && children(n).eq([clause, n.child_by_field_name("source")?]))
    .then_some(local)
}
fn key<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    if n.kind() == "property_identifier" {
        Some(text(n, s))
    } else {
        quoted(n, s)
    }
}
fn decimal(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 10
        && value.bytes().all(|b| b.is_ascii_digit())
        && (value == "0" || !value.starts_with('0'))
        && value.parse::<i32>().is_ok()
}
fn params(n: Node<'_>, s: &str, names: &BTreeSet<&str>) -> Option<()> {
    if n.kind() != "object" || children(n).count() > 16 {
        return None;
    }
    let mut keys = BTreeSet::new();
    for p in children(n) {
        if p.kind() != "pair" {
            return None;
        }
        let k = key(p.child_by_field_name("key")?, s)?;
        let v = p.child_by_field_name("value")?;
        if !crate::resolution::ident(k)
            || !keys.insert(k)
            || !match v.kind() {
                "identifier" => names.contains(text(v, s)),
                "string" => quoted(v, s).is_some_and(|body| body.len() <= 256),
                "number" => decimal(text(v, s)),
                "true" | "false" => true,
                _ => false,
            }
        {
            return None;
        }
    }
    Some(())
}
fn route<'a, 's>(method: Node<'a>, s: &'s str) -> Option<(Node<'a>, Node<'a>, &'s str)> {
    if !state::void_or_inferred(method, s) || arity(method, s).is_none() {
        return None;
    }
    let mut names = BTreeSet::new();
    for p in children(method.child_by_field_name("parameters")?) {
        let name = field(p, "pattern", s)?;
        if !crate::resolution::ident(name)
            || !names.insert(name)
            || children(p).any(|x| matches!(x.kind(), "decorator" | "accessibility_modifier"))
        {
            return None;
        }
    }
    let stmt = one(children(method.child_by_field_name("body")?))?;
    let call = one(children(stmt))?;
    if stmt.kind() != "expression_statement"
        || call.kind() != "call_expression"
        || tok(call, "?.")
        || call.child_by_field_name("type_arguments").is_some()
    {
        return None;
    }
    let fun = call.child_by_field_name("function")?;
    let receiver = fun.child_by_field_name("object")?;
    let member = fun.child_by_field_name("property")?;
    if fun.kind() != "member_expression"
        || tok(fun, "?.")
        || fun.child_by_field_name("optional_chain").is_some()
        || receiver.kind() != "identifier"
        || text(receiver, s) != "router"
        || member.kind() != "property_identifier"
        || text(member, s) != "pushUrl"
        || !children(fun).eq([receiver, member])
    {
        return None;
    }
    let args = call.child_by_field_name("arguments")?;
    if !children(call).eq([fun, args]) {
        return None;
    }
    let obj = one(children(args))?;
    if obj.kind() != "object" {
        return None;
    }
    let mut keys = BTreeSet::new();
    let mut url = None;
    for p in children(obj) {
        if p.kind() != "pair" {
            return None;
        }
        let k = key(p.child_by_field_name("key")?, s)?;
        let v = p.child_by_field_name("value")?;
        if !keys.insert(k) {
            return None;
        }
        match k {
            "url" => url = quoted(v, s).filter(|u| page_url(u)),
            "params" => params(v, s, &names)?,
            _ => return None,
        }
    }
    Some((receiver, call, url?))
}

struct Site {
    caller: String,
    url: String,
    site: (u32, u32),
}
struct Page {
    owner: String,
    sites: Vec<Site>,
}
fn page(graph: &GraphFile, s: &str, root: Node<'_>, facts: &Facts<'_>) -> Option<Page> {
    if graph.language != "arkts" || !source_path(&graph.path) || s.len() > MAX_BYTES {
        return None;
    }
    let component =
        one(children(root).filter(|n| !matches!(n.kind(), "decorator" | "import_statement")))?;
    if component.kind() != "struct_declaration"
        || tok(component, "class_heritage")
        || component.child_by_field_name("type_parameters").is_some()
        || state::decorators(component, s)? != ["Entry", "Component"]
        || children(root).filter(|n| n.kind() == "decorator").count()
            + children(component)
                .filter(|n| n.kind() == "decorator")
                .count()
            != 2
        || children(root)
            .any(|n| n.kind() == "decorator" && n.start_byte() > component.start_byte())
    {
        return None;
    }
    let mut imports = children(root).filter(|n| n.kind() == "import_statement");
    let import = match imports.next() {
        Some(n) => Some(direct_import(n, s)?),
        None => None,
    };
    if imports.next().is_some() {
        return None;
    }
    let name = field(component, "name", s)?;
    if !crate::resolution::ident(name)
        || matches!(name, "router" | "Entry" | "Component")
        || Path::new(&graph.path).file_stem()?.to_str()? != name
    {
        return None;
    }
    let file = one(graph
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == graph.path && n.language == "arkts"))?;
    let owner = state::anchored(graph, facts, component, s, "struct", name, &file.id, name)?;
    if owner.metadata["decorators"] != json!(["Entry", "Component"]) {
        return None;
    }
    let body = component.child_by_field_name("body")?;
    let members = children(body)
        .filter(|n| n.kind() != "decorator")
        .collect::<Vec<_>>();
    if members.len() > MAX_MEMBERS
        || children(body)
            .last()
            .is_some_and(|n| n.kind() == "decorator")
    {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut allowed = BTreeSet::new();
    let mut sites = Vec::new();
    let mut build = false;
    if let Some(i) = import {
        allowed.insert(i.id());
    }
    for m in members {
        let member = field(m, "name", s)?;
        if !crate::resolution::ident(member)
            || !names.insert(member)
            || matches!(member, "router" | "Entry" | "Component" | "constructor")
        {
            return None;
        }
        if m.kind() == "public_field_definition" {
            if !state::ordinary_field(m, s) {
                return None;
            }
            // No interpretation of page field initializers or decorators.
            continue;
        }
        if !ordinary_method(m) || !state::decorators(m, s)?.is_empty() || arity(m, s).is_none() {
            return None;
        }
        let method = state::anchored(
            graph,
            facts,
            m,
            s,
            "method",
            member,
            &owner.id,
            &format!("{name}::{member}"),
        )?;
        if member == "build" {
            if arity(m, s) != Some(0) || !state::void_or_inferred(m, s) {
                return None;
            }
            build = true;
        } else if let Some((receiver, call, url)) = route(m, s).filter(|_| import.is_some()) {
            let (_, raw) = facts.reference(call, s, "calls", "router.pushUrl")?;
            if raw.from_node_id != method.id || raw.scip_symbol.is_some() {
                return None;
            }
            allowed.insert(receiver.id());
            sites.push(Site {
                caller: method.id.clone(),
                url: url.into(),
                site: at(call, s),
            });
        }
    }
    if !build {
        return None;
    }
    // Any other identifier use of the provider, including a parameter,
    // alias, shorthand, escaped binding or assignment, vetoes this page.
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "identifier"
                | "property_identifier"
                | "type_identifier"
                | "shorthand_property_identifier"
                | "shorthand_property_identifier_pattern"
        ) {
            let id = text(n, s);
            if id.contains('\\')
                || id == "router" && !allowed.contains(&n.id())
                || matches!(id, "Entry" | "Component")
                    && !n.parent().is_some_and(|p| p.kind() == "decorator")
            {
                return None;
            }
        }
        stack.extend(children(n));
    }
    Some(Page {
        owner: owner.id.clone(),
        sites,
    })
}

fn escaped_specifier_possible(s: &str) -> bool {
    s.contains('\\')
        && (s.contains("@ohos")
            || ["module", "declare", "import", "export", "require"]
                .iter()
                .any(|word| s.contains(*word)))
}

#[derive(Default)]
pub(super) struct Catalog {
    pages: BTreeMap<String, Page>,
    sites: usize,
    blocked: bool,
}
impl Catalog {
    // A parse/diagnostic refusal is not a certificate that a visible source
    // contains no provider declaration. On uncertainty, block only the new
    // page hint; preserve all existing extraction/diagnostic behavior.
    pub(super) fn census_unparsed(&mut self, s: &str) {
        if s.contains(PROVIDER) || escaped_specifier_possible(s) {
            self.blocked = true;
        }
    }
    pub(super) fn census(&mut self, s: &str, root: Node<'_>) {
        if !s.contains(PROVIDER) && !escaped_specifier_possible(s) {
            return;
        }
        if s.len() > MAX_BYTES {
            self.blocked = true;
            return;
        }
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            if n.kind() == "string" {
                let direct_import = n.parent().is_some_and(|p| {
                    p.kind() == "import_statement" && p.child_by_field_name("source") == Some(n)
                });
                // Do not decode JavaScript escapes into authoritative package
                // names. An escaped import/export/ambient-module specifier is
                // an uncertain alias even when its spelling hides @ohos.router.
                let declaration_specifier = n.parent().is_some_and(|p| {
                    matches!(
                        p.kind(),
                        "import_statement"
                            | "export_statement"
                            | "module"
                            | "internal_module"
                            | "ambient_declaration"
                            | "import_require_clause"
                    ) || p.kind() == "arguments"
                        && p.parent().is_some_and(|call| {
                            call.kind() == "call_expression"
                                && field(call, "function", s)
                                    .is_some_and(|f| matches!(f, "import" | "require"))
                        })
                });
                if quoted(n, s) == Some(PROVIDER) && !direct_import
                    || declaration_specifier && text(n, s).contains('\\')
                {
                    self.blocked = true;
                    return;
                }
            }
            stack.extend(children(n));
        }
    }
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node<'_>, facts: &Facts<'_>) {
        if let Some(p) = page(f, s, root, facts) {
            if self.pages.len() >= MAX_PAGES
                || self.sites + p.sites.len() > MAX_SITES
                || self.pages.contains_key(&f.path)
            {
                self.blocked = true;
                return;
            }
            self.sites += p.sites.len();
            self.pages.insert(f.path.clone(), p);
        }
    }
    pub(super) fn prepare(
        &self,
        dir: &Dir,
        captures: &BTreeMap<String, Observation>,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
    ) -> Publication {
        let mut out = Publication::default();
        if self.blocked || self.sites == 0 {
            return out;
        }
        let mut counts = BTreeMap::<&str, usize>::new();
        for p in self.pages.values() {
            counts.insert(&p.owner, 0);
            for s in &p.sites {
                counts.insert(&s.caller, 0);
            }
        }
        for node in files.iter().flat_map(|f| &f.nodes) {
            if let Some(c) = counts.get_mut(node.id.as_str()) {
                *c += 1;
            }
        }
        let mut probes = BTreeMap::new();
        for (path, p) in &self.pages {
            if covered.contains(path.as_str())
                || !captures.contains_key(path)
                || counts.get(p.owner.as_str()) != Some(&1)
            {
                continue;
            }
            let Some(module) = source_root(path) else {
                continue;
            };
            for s in &p.sites {
                let target = format!("{module}/src/main/ets/{}.ets", s.url);
                let Some(t) = self.pages.get(&target) else {
                    continue;
                };
                if target == *path
                    || covered.contains(target.as_str())
                    || !captures.contains_key(&target)
                    || counts.get(s.caller.as_str()) != Some(&1)
                    || counts.get(t.owner.as_str()) != Some(&1)
                {
                    continue;
                }
                let Some(fence) = absence(dir, [path.as_str(), target.as_str()], &mut probes)
                else {
                    if probes.len() >= MAX_PROBES {
                        return Publication::default();
                    }
                    continue;
                };
                out.markers.extend(fence);
                for key in [path, &target] {
                    out.sources.insert(key.clone(), captures[key].clone());
                }
                out.edges.entry(path.clone()).or_default().push(Edge {
                    source:s.caller.clone(), target:t.owner.clone(), kind:"possible_page_source_target".into(),
                    line:Some(s.site.0), column:Some(s.site.1), provenance:"heuristic".into(),
                    metadata:json!({"synthesizedBy":"arkui-route","runtimeVerified":false,"registrationVerified":false,"routeUrl":s.url,"targetSourcePath":target}),
                });
            }
        }
        out
    }
}
// All names are derived from two already admitted bounded source paths. Probe
// only metadata, no listing, ignored source reads, manifests or package load.
type Probes = BTreeMap<String, (Kind, Observation)>;
fn require_absent(
    dir: &Dir,
    path: String,
    kind: Kind,
    probes: &mut Probes,
    fence: &mut Probes,
) -> Option<()> {
    if probes.len() >= MAX_PROBES && !probes.contains_key(&path) {
        return None;
    }
    let observed = probes
        .entry(path.clone())
        .or_insert_with(|| (kind, held_names::observe(dir, &path, kind)));
    if observed.1.state != State::Missing {
        return None;
    }
    fence.insert(path, observed.clone());
    Some(())
}
fn absence(dir: &Dir, sources: [&str; 2], probes: &mut Probes) -> Option<Probes> {
    let mut fence = Probes::new();
    require_absent(
        dir,
        "AppScope/app.json5".into(),
        Kind::ArkuiConfig,
        probes,
        &mut fence,
    )?;
    for source in sources {
        for parent in Path::new(source).ancestors().skip(1) {
            for (name, kind) in CONFIGS
                .iter()
                .map(|s| (*s, Kind::ArkuiConfig))
                .chain(PACKAGE_DIRS.iter().map(|s| (*s, Kind::Directory)))
                .chain((!parent.as_os_str().is_empty()).then_some((".git", Kind::GitMarker)))
            {
                let path = parent.join(name).to_str()?.to_owned();
                require_absent(dir, path, kind, probes, &mut fence)?;
            }
        }
    }
    Some(fence)
}
#[derive(Default)]
pub(crate) struct Publication {
    pub(crate) edges: BTreeMap<String, Vec<Edge>>,
    sources: BTreeMap<String, Observation>,
    markers: Probes,
}
impl Publication {
    pub(crate) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        for (path, o) in &self.sources {
            anyhow::ensure!(
                held_names::observe(dir, path, Kind::ArkuiSource) == *o,
                "ArkUI page-source capture changed before publication; retry"
            );
        }
        for (path, (kind, o)) in &self.markers {
            anyhow::ensure!(
                held_names::observe(dir, path, *kind) == *o,
                "ArkUI alias-scope evidence changed before publication; retry"
            );
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::fs;
    #[test]
    fn arkui_router_provider_census_rejects_malformed_and_escaped_visible_specifiers() {
        for (source, malformed) in [
            ("declare module '@ohos.router' {", true),
            (
                r"declare module '@ohos.\u0072outer' { const fake: number; export default fake; }",
                false,
            ),
            (r"import other from '\u0040ohos.router';", false),
        ] {
            let mut parser = tree_sitter::Parser::new();
            parser
                .set_language(&cg_kernel::grammar_for("typescript").unwrap())
                .unwrap();
            let tree = parser.parse(source, None).unwrap();
            assert_eq!(tree.root_node().has_error(), malformed, "{source}");
            let f = GraphFile {
                path: "shadow.ts".into(),
                language: "typescript".into(),
                ..Default::default()
            };
            let mut bridge = crate::arkts_package::Bridge::default();
            bridge.scan(&f, source);
            assert!(bridge.routes.blocked, "{source}");
        }
        let f = GraphFile {
            path: "shadow.ts".into(),
            language: "typescript".into(),
            diagnostics: vec!["synthetic existing extractor refusal".into()],
            ..Default::default()
        };
        let mut bridge = crate::arkts_package::Bridge::default();
        bridge.scan(&f, "import router from '@ohos.router';");
        assert!(bridge.routes.blocked);
        assert!(decimal("12") && decimal("0"));
        assert!(!decimal("012") && !decimal("2147483648"));
    }
    #[test]
    fn arkui_route_certificate_vetoes_each_compiler_owned_endpoint_and_missing_capture() {
        let root = tempfile::tempdir().unwrap();
        let from = "entry/src/main/ets/pages/Home.ets";
        let to = "entry/src/main/ets/pages/Detail.ets";
        let sources = [
            (from, "import router from '@ohos.router';\n@Entry\n@Component\nstruct Home {\n  openDetail() { router.pushUrl({url:'pages/Detail'}); }\n  build() { Column() { Text('home') } }\n}\n"),
            (to, "@Entry\n@Component\nstruct Detail {\n  build() { Column() { Text('detail') } }\n}\n"),
        ];
        let mut catalog = Catalog::default();
        let mut captures = BTreeMap::new();
        let mut files = Vec::new();
        for (path, source) in sources {
            let p = root.path().join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, source).unwrap();
            let f = cg_extract::extract(path, source, "arkts").unwrap();
            let mut parser = tree_sitter::Parser::new();
            parser
                .set_language(&cg_kernel::grammar_for("arkts").unwrap())
                .unwrap();
            let tree = parser.parse(source, None).unwrap();
            assert!(!tree.root_node().has_error());
            catalog.census(source, tree.root_node());
            catalog.scan(&f, source, tree.root_node(), &Facts::new(&f));
            files.push(f);
        }
        let dir = Dir::open_ambient_dir(root.path(), ambient_authority()).unwrap();
        for (path, source) in sources {
            let (bytes, stamp) = held_names::read(&dir, path, Kind::ArkuiSource).unwrap();
            assert_eq!(bytes, source.as_bytes());
            captures.insert(path.into(), stamp);
        }
        let prepared = catalog.prepare(&dir, &captures, &files, &BTreeSet::new());
        assert_eq!(prepared.edges[from].len(), 1);
        prepared.recheck(&dir).unwrap();
        for covered in [BTreeSet::from([from]), BTreeSet::from([to])] {
            assert!(catalog
                .prepare(&dir, &captures, &files, &covered)
                .edges
                .is_empty());
        }
        for p in [from, to] {
            let mut incomplete = captures.clone();
            incomplete.remove(p);
            assert!(catalog
                .prepare(&dir, &incomplete, &files, &BTreeSet::new())
                .edges
                .is_empty());
        }
        fs::write(root.path().join("entry/oh-package.json5"), "{name:'entry'}").unwrap();
        assert!(prepared.recheck(&dir).is_err());
    }
}
