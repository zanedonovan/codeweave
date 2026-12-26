//! Explicit Rocket registration is source navigation, not a call or macro expansion.
//! Keep the ordinary Rust declaration/opaque and macro extraction rules unchanged.
use super::{allowed, Addr, Bridge, Entry, Item, Map};
use crate::corpus::held_names::{self, Kind, Observation, State};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Node as GraphNode};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const ROOT: &str = "src/lib.rs";
const MAX_UNITS: usize = 128;
const MAX_SOURCE: usize = 65_536;
const MAX_NODES: usize = 8192;
const MAX_SITES: usize = 32;
const MAX_PROBES: usize = 512;
const BASIS: &str = "rocket-explicit-registration";

fn text<'a>(n: Node<'_>, s: &'a str) -> &'a str {
    &s[n.byte_range()]
}
fn field<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    n.child_by_field_name(k)
}
fn children(n: Node<'_>) -> Vec<Node<'_>> {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .filter(|n| !n.is_extra())
        .collect()
}
fn shape(n: Node<'_>, kinds: &[&str]) -> bool {
    let cs = children(n);
    cs.len() == kinds.len()
        && cs
            .iter()
            .zip(kinds)
            .all(|(c, k)| c.kind() == *k && !c.is_missing())
}
fn plain_ident(s: &str) -> bool {
    s.len() <= 128
        && s != "_"
        && s.as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn name(n: Node<'_>, s: &str) -> Option<String> {
    (n.kind() == "identifier" && plain_ident(text(n, s))).then(|| text(n, s).into())
}
fn scoped(n: Node<'_>, s: &str, a: &str, b: &str) -> bool {
    n.kind() == "scoped_identifier"
        && shape(n, &["identifier", "::", "identifier"])
        && field(n, "path").is_some_and(|x| text(x, s) == a)
        && field(n, "name").is_some_and(|x| text(x, s) == b)
}
fn coord(n: Node<'_>, s: &str, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        s[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn owner<'a>(f: &'a GraphFile, n: Node<'_>, s: &str, word: &str) -> Option<&'a GraphNode> {
    let file = f
        .nodes
        .iter()
        .filter(|x| x.kind == "file" && x.file_path == f.path && x.language == "rust")
        .collect::<Vec<_>>();
    let [file] = file.as_slice() else { return None };
    let (a, b) = coord(n, s, false);
    let (c, d) = coord(n, s, true);
    let matches = f
        .nodes
        .iter()
        .filter(|x| {
            x.kind == "function"
                && x.name == word
                && x.qualified_name == word
                && x.file_path == f.path
                && x.language == "rust"
        })
        .collect::<Vec<_>>();
    let [raw] = matches.as_slice() else {
        return None;
    };
    (raw.scip_symbol.is_none()
        && (
            raw.start_line,
            raw.start_column,
            raw.end_line,
            raw.end_column,
        ) == (a, b, c, d)
        && f.nodes.iter().filter(|x| x.id == raw.id).count() == 1
        && f.nodes.iter().filter(|x| x.id == file.id).count() == 1
        && f.edges
            .iter()
            .filter(|e| e.kind == "contains" && e.target == raw.id)
            .count()
            == 1
        && f.edges
            .iter()
            .any(|e| e.kind == "contains" && e.source == file.id && e.target == raw.id))
    .then_some(*raw)
}
fn quoted_path(n: Node<'_>, s: &str) -> bool {
    if n.kind() != "string_literal" || !shape(n, &["\"", "string_content", "\""]) {
        return false;
    }
    let cs = children(n);
    let v = text(cs[1], s);
    text(n, s)
        .strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        == Some(v)
        && v.starts_with('/')
        && v.len() <= 256
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_'))
        && (v == "/" || v[1..].split('/').all(|x| !x.is_empty()))
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Attribute {
    Route,
    Catcher,
}
fn attribute(n: Node<'_>, s: &str) -> Option<Attribute> {
    if n.kind() != "attribute_item" || !shape(n, &["#", "[", "attribute", "]"]) {
        return None;
    }
    let a = children(n)[2];
    if !shape(a, &["scoped_identifier", "token_tree"]) {
        return None;
    }
    let cs = children(a);
    let tok = cs[1];
    if scoped(cs[0], s, "rocket", "catch") && shape(tok, &["(", "integer_literal", ")"]) {
        let v = text(children(tok)[1], s);
        let code = v.parse::<u16>().ok()?;
        return (v.len() == 3 && (400..=599).contains(&code)).then_some(Attribute::Catcher);
    }
    if ["get", "post"]
        .iter()
        .any(|m| scoped(cs[0], s, "rocket", m))
        && shape(tok, &["(", "string_literal", ")"])
        && quoted_path(children(tok)[1], s)
    {
        return Some(Attribute::Route);
    }
    None
}
fn ordinary_signature(n: Node<'_>) -> bool {
    n.kind() == "function_item"
        && (shape(
            n,
            &[
                "fn",
                "identifier",
                "parameters",
                "->",
                "reference_type",
                "block",
            ],
        ) || shape(
            n,
            &[
                "visibility_modifier",
                "fn",
                "identifier",
                "parameters",
                "->",
                "reference_type",
                "block",
            ],
        ))
        && field(n, "parameters").is_some_and(|p| shape(p, &["(", ")"]))
}
fn str_signature(n: Node<'_>, s: &str) -> bool {
    ordinary_signature(n) && field(n, "return_type").is_some_and(|x| text(x, s) == "&'static str")
}
// All admitted crate units receive a bounded syntactic census. Unsupported
// nested scopes/macros/imports cannot silently be treated as absence of shadowing.
fn clean_body(n: Node<'_>) -> bool {
    let mut stack = vec![n];
    let mut visited = 0;
    while let Some(x) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES
            || matches!(
                x.kind(),
                "macro_invocation"
                    | "macro_definition"
                    | "attribute_item"
                    | "inner_attribute_item"
                    | "use_declaration"
                    | "extern_crate_declaration"
                    | "function_item"
                    | "mod_item"
                    | "struct_item"
                    | "enum_item"
                    | "union_item"
                    | "trait_item"
                    | "impl_item"
                    | "type_item"
                    | "static_item"
                    | "const_item"
            )
        {
            return false;
        }
        if stack.len().saturating_add(x.child_count()) > MAX_NODES {
            return false;
        }
        stack.extend(children(x));
    }
    true
}
#[derive(Clone)]
struct Site {
    owner: String,
    path: Vec<String>,
    line: u32,
    column: u32,
}
fn tokens(n: Node<'_>, s: &str) -> Option<Vec<(Vec<String>, u32, u32)>> {
    if n.kind() != "token_tree" {
        return None;
    }
    let cs = children(n);
    if cs.len() < 3
        || cs.len() > MAX_SITES * 16 + 2
        || cs.first()?.kind() != "["
        || cs.last()?.kind() != "]"
    {
        return None;
    }
    let mut i = 1;
    let mut result = Vec::new();
    let mut unique = BTreeSet::new();
    while i < cs.len() - 1 {
        let (line, col) = coord(cs[i], s, false);
        let mut path = vec![name(cs[i], s)?];
        i += 1;
        while i < cs.len() - 1 && cs[i].kind() == "::" {
            i += 1;
            path.push(name(*cs.get(i)?, s)?);
            i += 1;
            if path.len() > 8 {
                return None;
            }
        }
        if !unique.insert(path.clone()) || result.len() >= MAX_SITES {
            return None;
        }
        result.push((path, line, col));
        if i == cs.len() - 1 {
            break;
        }
        if cs[i].kind() != "," {
            return None;
        }
        i += 1;
        if i == cs.len() - 1 {
            break;
        } // exact trailing comma
    }
    (!result.is_empty()).then_some(result)
}
fn call_pair<'a>(
    n: Node<'a>,
    s: &str,
    method: &str,
    mac: &str,
) -> Option<(Node<'a>, Vec<(Vec<String>, u32, u32)>)> {
    if n.kind() != "call_expression" || !shape(n, &["field_expression", "arguments"]) {
        return None;
    }
    let callee = field(n, "function")?;
    if !shape(callee, &["call_expression", ".", "field_identifier"])
        || text(field(callee, "field")?, s) != method
    {
        return None;
    }
    let args = field(n, "arguments")?;
    if !shape(args, &["(", "string_literal", ",", "macro_invocation", ")"]) {
        return None;
    }
    let cs = children(args);
    if !quoted_path(cs[1], s) {
        return None;
    }
    let m = cs[3];
    if !shape(m, &["identifier", "!", "token_tree"]) || text(field(m, "macro")?, s) != mac {
        return None;
    }
    Some((field(callee, "value")?, tokens(children(m)[2], s)?))
}
fn observed(f: &GraphFile, owner: &str, row: (Vec<String>, u32, u32)) -> Option<Site> {
    let (path, line, column) = row;
    let wanted = path.join("::");
    let mut found = f.references.iter().filter(|r| {
        r.from_node_id == owner
            && r.reference_kind == "references"
            && (r.line, r.column) == (line, column)
    });
    let r = found.next()?;
    (found.next().is_none()
        && r.reference_name == wanted
        && r.candidates.is_empty()
        && r.scip_symbol.is_none()
        && r.source_file_path.as_deref().is_none_or(|p| p == f.path))
    .then_some(Site {
        owner: owner.into(),
        path,
        line,
        column,
    })
}
fn registration(f: &GraphFile, n: Node<'_>, s: &str, word: &str) -> Option<(Vec<Site>, Vec<Site>)> {
    if !shape(
        n,
        &[
            "visibility_modifier",
            "fn",
            "identifier",
            "parameters",
            "->",
            "generic_type",
            "block",
        ],
    ) && !shape(
        n,
        &[
            "fn",
            "identifier",
            "parameters",
            "->",
            "generic_type",
            "block",
        ],
    ) {
        return None;
    }
    if text(field(n, "return_type")?, s) != "rocket::Rocket<rocket::Build>"
        || !shape(field(n, "parameters")?, &["(", ")"])
    {
        return None;
    }
    let body = field(n, "body")?;
    if !shape(body, &["{", "call_expression", "}"]) {
        return None;
    }
    let owner = owner(f, n, s, word)?;
    let tail = children(body)[1];
    let (mount, catchers) =
        if let Some((before, sites)) = call_pair(tail, s, "register", "catchers") {
            (before, sites)
        } else {
            (tail, vec![])
        };
    let (build, sites) = call_pair(mount, s, "mount", "routes")?;
    if !shape(build, &["scoped_identifier", "arguments"])
        || !scoped(field(build, "function")?, s, "rocket", "build")
        || !shape(field(build, "arguments")?, &["(", ")"])
    {
        return None;
    }
    let routes = sites
        .into_iter()
        .map(|r| observed(f, &owner.id, r))
        .collect::<Option<Vec<_>>>()?;
    let catchers = catchers
        .into_iter()
        .map(|r| observed(f, &owner.id, r))
        .collect::<Option<Vec<_>>>()?;
    // Initial profile adds only cross-file routes; a catcher is a direct local
    // control. Never add, remove, or reclassify the prior ordinary catcher edge.
    if routes.len().saturating_add(catchers.len()) > MAX_SITES
        || routes.iter().any(|r| r.path.len() < 2)
        || catchers.iter().any(|r| r.path.len() != 1)
    {
        return None;
    }
    Some((routes, catchers))
}
#[derive(Default)]
pub(super) struct Profile {
    pub(super) imports: BTreeSet<String>,
    pub(super) modules: BTreeSet<String>,
    handlers: BTreeMap<String, (Attribute, String)>,
    routes: Vec<Site>,
    catchers: Vec<Site>,
}
fn profile(f: &GraphFile, s: &str, root: Node<'_>) -> Option<Profile> {
    if f.language != "rust"
        || !f.diagnostics.is_empty()
        || f.content_hash != crate::changes::digest(s)
        || s.len() > MAX_SOURCE
        || root.has_error()
        || root.kind() != "source_file"
        || root.child_count() > 256
        || f.nodes.len() > 512
        || f.references.len() > 2048
    {
        return None;
    }
    let mut out = Profile::default();
    let mut pending = None;
    let mut names = BTreeSet::new();
    let mut registrar = false;
    for n in children(root) {
        match n.kind() {
            "attribute_item" => {
                if pending.is_some() {
                    return None;
                }
                pending = Some(attribute(n, s)?);
            }
            "use_declaration" => {
                if pending.is_some()
                    || f.path != ROOT
                    || !shape(n, &["use", "scoped_identifier", ";"])
                {
                    return None;
                }
                let a = field(n, "argument")?;
                let k = ["routes", "catchers"]
                    .into_iter()
                    .find(|k| scoped(a, s, "rocket", k))?;
                if !out.imports.insert(k.into()) {
                    return None;
                }
            }
            "mod_item" => {
                if pending.is_some()
                    || !(shape(n, &["mod", "identifier", ";"])
                        || shape(n, &["visibility_modifier", "mod", "identifier", ";"]))
                {
                    return None;
                }
                let k = name(field(n, "name")?, s)?;
                if k == "rocket" || !names.insert(k.clone()) || !out.modules.insert(k) {
                    return None;
                }
            }
            "function_item" => {
                let k = name(field(n, "name")?, s)?;
                if ["rocket", "routes", "catchers"].contains(&k.as_str())
                    || !names.insert(k.clone())
                {
                    return None;
                }
                if let Some(attr) = pending.take() {
                    if !str_signature(n, s) || !clean_body(field(n, "body")?) {
                        return None;
                    }
                    let raw = owner(f, n, s, &k)?;
                    out.handlers.insert(k, (attr, raw.id.clone()));
                } else if let Some((routes, catchers)) = registration(f, n, s, &k) {
                    if f.path != ROOT || registrar {
                        return None;
                    }
                    registrar = true;
                    out.routes = routes;
                    out.catchers = catchers;
                } else {
                    // Ordinary non-registering declarations may remain in the
                    // bounded census but cannot hide any competing macro scope.
                    if !str_signature(n, s) || !clean_body(field(n, "body")?) {
                        return None;
                    }
                }
            }
            _ => return None,
        }
    }
    if pending.is_some()
        || (!out.routes.is_empty() && !out.imports.contains("routes"))
        || (!out.catchers.is_empty() && !out.imports.contains("catchers"))
    {
        return None;
    }
    if out.catchers.iter().any(|x| {
        out.handlers
            .get(&x.path[0])
            .is_none_or(|(a, _)| *a != Attribute::Catcher)
    }) {
        return None;
    }
    Some(out)
}

fn manifest(s: &str) -> bool {
    let Ok(d) = s.parse::<toml_edit::DocumentMut>() else {
        return false;
    };
    if d.as_table().len() != 2 {
        return false;
    }
    let (Some(p), Some(deps)) = (
        d.get("package").and_then(|x| x.as_table()),
        d.get("dependencies").and_then(|x| x.as_table()),
    ) else {
        return false;
    };
    p.len() == 3
        && p.get("name")
            .and_then(|x| x.as_str())
            .is_some_and(|v| plain_ident(&v.replace('-', "_")))
        && p.get("version").and_then(|x| x.as_str()).is_some_and(|v| {
            v.split('.').count() == 3
                && v.split('.').all(|n| {
                    !n.is_empty()
                        && n.bytes().all(|b| b.is_ascii_digit())
                        && (n == "0" || !n.starts_with('0'))
                        && n.parse::<u32>().is_ok()
                })
        })
        && p.get("edition").and_then(|x| x.as_str()) == Some("2021")
        && deps.len() == 1
        && deps.get("rocket").and_then(|x| x.as_str()) == Some("=0.5.4")
}
#[derive(Default)]
pub(super) struct Authority {
    manifest: Option<(String, Observation)>,
    profiles: BTreeMap<String, Profile>,
    scanned: usize,
    exhausted: bool,
}
impl Authority {
    pub(super) fn new(dir: &Dir, enabled: bool) -> Self {
        let manifest = enabled
            .then(|| held_names::read_rocket_manifest(dir, MAX_SOURCE as u64))
            .flatten()
            .and_then(|(b, stamp)| {
                let s = std::str::from_utf8(&b).ok()?;
                manifest(s).then(|| (crate::changes::digest(s), stamp))
            });
        Self {
            manifest,
            ..Self::default()
        }
    }
    pub(super) fn scan(&mut self, f: &GraphFile, s: &str, root: Node<'_>, held: bool) {
        if self.manifest.is_none() || self.exhausted || !f.path.starts_with("src/") {
            return;
        }
        self.scanned += 1;
        if self.scanned > MAX_UNITS {
            self.exhausted = true;
            self.profiles.clear();
            return;
        }
        if held {
            if let Some(p) = profile(f, s, root) {
                self.profiles.insert(f.path.clone(), p);
            }
        }
    }
    pub(super) fn profile(&self, p: &str) -> Option<&Profile> {
        (!self.exhausted).then(|| self.profiles.get(p)).flatten()
    }
    pub(super) fn module_entry<'a>(
        &self,
        root: &str,
        at: &Addr,
        name: &str,
        entries: &'a [Entry],
    ) -> Option<&'a Entry> {
        let profile = self.profile(root)?;
        if !profile.modules.contains(name) {
            return None;
        }
        let mut selected = entries.iter().filter(|e| {
            !(at.1.is_empty()
                && root == ROOT
                && profile.imports.contains(name)
                && matches!(&e.item,Item::Use(p) if p.len()==2 && p[0]=="rocket" && p[1]==name))
        });
        let only = selected.next()?;
        (selected.next().is_none() && matches!(only.item, Item::Module)).then_some(only)
    }
}

#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) links: Vec<Edge>,
    observations: BTreeMap<String, (Kind, Observation)>,
}
impl Plan {
    fn sample(&mut self, dir: &Dir, path: &str, kind: Kind) -> Option<Observation> {
        if let Some((k, o)) = self.observations.get(path) {
            return (*k == kind).then(|| o.clone());
        }
        if self.observations.len() >= MAX_PROBES {
            return None;
        }
        let o = held_names::observe(dir, path, kind);
        self.observations.insert(path.into(), (kind, o.clone()));
        Some(o)
    }
    pub(crate) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        if !self.links.is_empty() {
            for (p, (kind, o)) in &self.observations {
                anyhow::ensure!(
                    held_names::observe(dir, p, *kind) == *o,
                    "Rocket source authority changed before publication; retry"
                );
            }
        }
        Ok(())
    }
}
fn direct_handler<'a>(map: &Map<'a>, access: &Addr, site: &Site) -> Option<&'a str> {
    let mut at = access.clone();
    for (i, k) in site.path.iter().enumerate() {
        let p = *map.at.get(&at)?;
        let unit = map.bridge.units.get(p)?;
        let profile = map.bridge.rocket.profile(p)?;
        if map.covered.contains(p) {
            return None;
        }
        let entries = unit.entries.get(k)?;
        if i + 1 == site.path.len() {
            let [entry] = entries.as_slice() else {
                return None;
            };
            if !matches!(entry.item, Item::Opaque) || !allowed(entry.vis, &at, access) {
                return None;
            }
            let (kind, id) = profile.handlers.get(k)?;
            return (*kind == Attribute::Route && p != ROOT).then_some(id.as_str());
        }
        let entry = map.bridge.rocket.module_entry(p, &at, k, entries)?;
        if !allowed(entry.vis, &at, access) {
            return None;
        }
        at.1.push(k.clone());
    }
    None
}
fn qualified(bridge: &Bridge, dir: &Dir, covered: &BTreeSet<&str>) -> Option<Plan> {
    let auth = &bridge.rocket;
    let (digest, initial) = auth.manifest.as_ref()?;
    let root = auth.profile(ROOT)?;
    if root.routes.is_empty()
        || root.routes.len().saturating_add(root.catchers.len()) > MAX_SITES
        || bridge.projects.owner.get(ROOT).map(String::as_str) != Some("")
        || bridge.projects.hashes.get("") != Some(digest)
    {
        return None;
    }
    let map = Map::new_rocket(bridge, covered);
    let access = (ROOT.to_owned(), vec![]);
    if map.at.get(&access) != Some(&ROOT) || map.at.len() > MAX_UNITS {
        return None;
    }
    let mut plan = Plan::default();
    if plan.sample(dir, "Cargo.toml", Kind::RocketManifest)? != *initial {
        return None;
    }
    for p in [".cargo/config", ".cargo/config.toml"] {
        if plan.sample(dir, p, Kind::RocketBoundary)?.state != State::Missing {
            return None;
        }
    }
    if plan.sample(dir, "build.rs", Kind::Rust)?.state != State::Missing {
        return None;
    }
    for (at, p) in &map.at {
        let p = *p;
        let profile = auth.profile(p)?;
        if covered.contains(p)
            || map
                .addresses
                .get(p)
                .is_none_or(|a| a.as_slice() != [at.clone()])
            || at.1.len() > 16
        {
            return None;
        }
        let winner = if at.1.is_empty() {
            ROOT.to_owned()
        } else {
            let base = format!("src/{}", at.1.join("/"));
            let flat = format!("{base}.rs");
            let nested = format!("{base}/mod.rs");
            match (
                plan.sample(dir, &flat, Kind::Rust)?.state,
                plan.sample(dir, &nested, Kind::Rust)?.state,
            ) {
                (State::Regular, State::Missing) => flat,
                (State::Missing, State::Regular) => nested,
                _ => return None,
            }
        };
        if winner != p || plan.sample(dir, p, Kind::Rust)? != *bridge.source_stamps.get(p)? {
            return None;
        }
        for ancestor in std::path::Path::new(p).ancestors().skip(1) {
            let s = ancestor.to_str()?;
            if s.is_empty() {
                break;
            }
            let marker = format!("{s}/Cargo.toml");
            if plan.sample(dir, &marker, Kind::RocketBoundary)?.state != State::Missing
                || plan
                    .sample(dir, &format!("{s}/.git"), Kind::GitMarker)?
                    .state
                    != State::Missing
            {
                return None;
            }
        }
        // Every direct declaration must be in the reached, held census;
        // ignored/omitted module bytes are never read to prove their absence.
        for module in &profile.modules {
            let mut child = at.clone();
            child.1.push(module.clone());
            if !map.at.contains_key(&child) {
                return None;
            }
        }
    }
    for site in &root.routes {
        let Some(target) = direct_handler(&map, &access, site) else {
            continue;
        };
        if target == site.owner {
            continue;
        }
        plan.links.push(Edge {
            source: site.owner.clone(),
            target: target.into(),
            kind: "references".into(),
            line: Some(site.line),
            column: Some(site.column),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({
                "basis": BASIS,
                "registrationKind": "route",
                "runtimeVerified": false,
                "buildVerified": false,
            }),
        });
    }
    Some(plan)
}
pub(super) fn prepare(bridge: &Bridge, dir: &Dir, covered: &BTreeSet<&str>) -> Plan {
    qualified(bridge, dir, covered).unwrap_or_default()
}
