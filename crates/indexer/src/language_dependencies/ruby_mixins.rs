//! Source-declared Ruby mixin navigation through an exact admitted local load.
//! No runtime method lookup, global load path or transitive load simulation.
use super::*;

const MAX_SOURCE: usize = 128 * 1024;
const MAX_UNITS: usize = 4096;
const MAX_NAMES: usize = 32_768;
const MAX_LOCAL: usize = 64;

#[derive(Default)]
pub(super) struct Evidence {
    counts: BTreeMap<String, usize>,
    units: BTreeMap<String, RubyUnit>,
    opaque: bool,
    scanned: usize,
}

#[derive(Default)]
struct RubyUnit {
    imports: Vec<String>,
    modules: BTreeMap<String, Anchor>,
    sites: Vec<Site>,
    provider: bool,
}
struct Anchor {
    name: String,
    id: String,
    line: u32,
    column: u32,
}
struct Site {
    owner: Anchor,
    name: String,
    operation: &'static str,
    line: u32,
    column: u32,
}

fn constant<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let name = text(s, n);
    (n.kind() == "constant"
        && name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && crate::resolution::ident(name))
    .then_some(name)
}
fn short_owner<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let n = n.child_by_field_name("name")?;
    constant(n, s).or_else(|| {
        (n.kind() == "scope_resolution")
            .then(|| n.child_by_field_name("name"))
            .flatten()
            .and_then(|leaf| constant(leaf, s))
    })
}
fn reserved(name: &str) -> bool {
    matches!(
        name,
        "Object" | "BasicObject" | "Class" | "Module" | "Kernel"
    )
}
fn loader_or_mixin_shadow(name: &str) -> bool {
    matches!(
        name,
        "require_relative"
            | "include"
            | "prepend"
            | "extend"
            | "included"
            | "prepended"
            | "extended"
            | "append_features"
            | "prepend_features"
            | "extend_object"
    )
}
fn ordinary_path(path: &str) -> bool {
    path.ends_with(".rb")
        && path.len() <= 4096
        && path.split('/').count() <= 32
        && path.split('/').all(|p| p != "." && p != ".." && ident(p))
}
fn method_name<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    n.child_by_field_name("method").map(|m| text(s, m))
}
fn direct_call<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    if n.kind() != "call"
        || n.child_by_field_name("receiver").is_some()
        || n.child_by_field_name("block").is_some()
        || kids(n).count() != 2
    {
        return None;
    }
    method_name(n, s)
}
fn mixin(n: Node, s: &str) -> Option<(&'static str, String)> {
    let operation = match direct_call(n, s)? {
        "include" => "include",
        "prepend" => "prepend",
        "extend" => "extend",
        _ => return None,
    };
    let name = constant(only(n.child_by_field_name("arguments")?)?, s)?;
    (!reserved(name)).then(|| (operation, name.into()))
}
fn anchor(g: &GraphFile, n: Node, spans: &Spans, kind: &str, name: &str) -> Option<Anchor> {
    let (line, column) = spans.pos(n);
    let mut matches = g.nodes.iter().filter(|symbol| {
        symbol.kind == kind
            && symbol.name == name
            && symbol.qualified_name == name
            && symbol.file_path == g.path
            && symbol.language == "ruby"
            && (symbol.start_line, symbol.start_column) == (line, column)
    });
    let symbol = matches.next()?;
    if matches.next().is_some()
        || g.nodes.iter().filter(|x| x.id == symbol.id).count() != 1
        || g.edges
            .iter()
            .filter(|e| e.kind == "contains" && e.target == symbol.id)
            .count()
            != 1
        || !g.edges.iter().any(|e| {
            e.kind == "contains"
                && e.target == symbol.id
                && file(g).is_some_and(|parent| e.source == parent.id)
        })
    {
        return None;
    }
    Some(Anchor {
        name: name.into(),
        id: symbol.id.clone(),
        line,
        column,
    })
}
fn type_body<'tree>(n: Node<'tree>) -> Option<Option<Node<'tree>>> {
    let name = n.child_by_field_name("name")?;
    let body = n.child_by_field_name("body");
    // No superclass, singleton class, qualified declaration or other wrapper.
    if n.child_by_field_name("superclass").is_some()
        || kids(n).any(|c| c != name && Some(c) != body)
    {
        return None;
    }
    Some(body)
}
fn direct_method(n: Node, s: &str) -> bool {
    n.kind() == "method"
        && n.child_by_field_name("name")
            .is_some_and(|name| !loader_or_mixin_shadow(text(s, name)))
}
fn ref_matches(g: &GraphFile, site: &Site) -> bool {
    g.references
        .iter()
        .filter(|r| {
            r.reference_kind == "implements"
                && r.reference_name == site.name
                && (r.line, r.column) == (site.line, site.column)
        })
        .count()
        == 1
        && g.references.iter().any(|r| {
            r.reference_kind == "implements"
                && r.reference_name == site.name
                && (r.line, r.column) == (site.line, site.column)
                && r.from_node_id == site.owner.id
                && r.source_file_path.as_deref() == Some(g.path.as_str())
        })
}
fn unit(
    g: &GraphFile,
    root: Node,
    s: &str,
    spans: &Spans,
    imports: Option<&Unit>,
) -> Option<RubyUnit> {
    let mut proof = RubyUnit {
        provider: true,
        ..Default::default()
    };
    let mut loads = imports.into_iter().flat_map(|u| u.import_sites.iter());
    let mut prefix = true;
    for n in kids(root) {
        if prefix && direct_call(n, s) == Some("require_relative") {
            let (path, line, column) = loads.next()?;
            if spans.pos(n) != (*line, *column)
                || !ordinary_path(path)
                || proof.imports.len() >= MAX_LOCAL
                || proof.imports.contains(path)
            {
                return None;
            }
            proof.provider = false;
            proof.imports.push(path.clone());
            continue;
        }
        prefix = false;
        if !matches!(n.kind(), "class" | "module") {
            return None;
        }
        let name = constant(n.child_by_field_name("name")?, s)?;
        if reserved(name) {
            return None;
        }
        let body = type_body(n)?;
        if n.kind() == "module" {
            if proof.modules.len() >= MAX_LOCAL
                || body.is_some_and(|b| kids(b).any(|m| !direct_method(m, s)))
            {
                return None;
            }
            let target = anchor(g, n, spans, "module", name)?;
            if proof.modules.insert(name.into(), target).is_some() {
                return None;
            }
            continue;
        }
        proof.provider = false;
        let owner = anchor(g, n, spans, "class", name)?;
        for child in body.into_iter().flat_map(kids) {
            if direct_method(child, s) {
                continue;
            }
            if proof.sites.len() >= MAX_LOCAL {
                return None;
            }
            let (operation, name) = mixin(child, s)?;
            let (line, column) = spans.pos(child);
            let site = Site {
                owner: Anchor {
                    name: owner.name.clone(),
                    id: owner.id.clone(),
                    line: owner.line,
                    column: owner.column,
                },
                name,
                operation,
                line,
                column,
            };
            if !ref_matches(g, &site) {
                return None;
            }
            proof.sites.push(site);
        }
    }
    loads.next().is_none().then_some(proof)
}
fn still_anchored(g: &GraphFile, a: &Anchor, kind: &str) -> bool {
    g.nodes.iter().filter(|n| n.id == a.id).count() == 1
        && g.nodes.iter().any(|n| {
            n.id == a.id
                && n.name == a.name
                && n.qualified_name == a.name
                && n.kind == kind
                && n.language == "ruby"
                && n.file_path == g.path
                && (n.start_line, n.start_column) == (a.line, a.column)
        })
}
impl Evidence {
    pub(super) fn invalidate(&mut self) {
        self.opaque = true;
    }
    pub(super) fn scan(
        &mut self,
        g: &GraphFile,
        root: Node,
        s: &str,
        spans: &Spans,
        imports: Option<&Unit>,
    ) {
        if self.opaque {
            return;
        }
        self.scanned += 1;
        if self.scanned > MAX_UNITS || s.len() > MAX_SOURCE || !g.diagnostics.is_empty() {
            self.invalidate();
            return;
        }
        // Competing declarations and constant writes anywhere in the admitted
        // Ruby snapshot make an unqualified name ambiguous, even if the
        // competitor is not one of the explicit local load operands.
        walk(root, |n| {
            // Anonymous keyword tokens share declaration kind names.
            if self.opaque || !n.is_named() {
                return;
            }
            if matches!(n.kind(), "class" | "module") {
                if let Some(name) = short_owner(n, s) {
                    self.record(name);
                    if reserved(name) {
                        self.invalidate();
                    }
                } else {
                    self.invalidate();
                }
            }
            let assigned = match n.kind() {
                "assignment" | "operator_assignment" => n.child_by_field_name("left"),
                "for" => n.child_by_field_name("pattern"),
                _ => None,
            };
            if let Some(lhs) = assigned {
                walk(lhs, |part| {
                    if let Some(name) = constant(part, s) {
                        self.record(name);
                    }
                });
            }
            if matches!(n.kind(), "method" | "singleton_method")
                && n.child_by_field_name("name")
                    .is_some_and(|id| loader_or_mixin_shadow(text(s, id)))
            {
                self.invalidate();
            }
            if matches!(n.kind(), "alias" | "undef" | "singleton_class")
                || n.kind() == "call"
                    && method_name(n, s).is_some_and(|name| {
                        matches!(
                            name,
                            "eval"
                                | "class_eval"
                                | "module_eval"
                                | "instance_eval"
                                | "const_set"
                                | "remove_const"
                                | "autoload"
                                | "define_method"
                                | "define_singleton_method"
                                | "alias_method"
                                | "remove_method"
                                | "undef_method"
                                | "send"
                                | "public_send"
                        )
                    })
            {
                self.invalidate();
            }
        });
        if !self.opaque && ordinary_path(&g.path) {
            if let Some(proof) = unit(g, root, s, spans, imports) {
                if self.units.insert(g.path.clone(), proof).is_some() {
                    self.invalidate();
                }
            }
        }
    }
    fn record(&mut self, name: &str) {
        if self.counts.len() >= MAX_NAMES && !self.counts.contains_key(name) {
            self.invalidate();
        } else {
            *self.counts.entry(name.into()).or_default() += 1;
        }
    }
    pub(super) fn apply(
        &self,
        fs: &[GraphFile],
        covered: &BTreeSet<&str>,
        loader_shadow: bool,
        out: &mut BTreeMap<String, Vec<Edge>>,
    ) {
        if self.opaque || loader_shadow {
            return;
        }
        let files = fs
            .iter()
            .filter(|f| f.language == "ruby")
            .map(|f| (f.path.as_str(), f))
            .collect::<BTreeMap<_, _>>();
        let mut folds = BTreeMap::new();
        for f in fs {
            *folds.entry(f.path.to_ascii_lowercase()).or_insert(0usize) += 1;
        }
        let admitted = |path: &str| {
            if covered.contains(path) || folds.get(&path.to_ascii_lowercase()) != Some(&1) {
                return None;
            }
            files
                .get(path)
                .copied()
                .filter(|f| f.diagnostics.is_empty() && file(f).is_some())
        };
        for (src, u) in &self.units {
            if u.sites.is_empty() || u.imports.is_empty() {
                continue;
            }
            let Some(source) = admitted(src) else {
                continue;
            };
            let deps = u
                .imports
                .iter()
                .map(|path| {
                    if src == path {
                        return None;
                    }
                    let target = admitted(path)?;
                    let proof = self.units.get(path).filter(|p| p.provider)?;
                    Some((target, proof))
                })
                .collect::<Option<Vec<_>>>();
            let Some(deps) = deps else { continue };
            for site in &u.sites {
                if self.counts.get(&site.owner.name) != Some(&1)
                    || self.counts.get(&site.name) != Some(&1)
                    || !still_anchored(source, &site.owner, "class")
                    || !ref_matches(source, site)
                {
                    continue;
                }
                let mut matches = deps.iter().filter_map(|(f, p)| {
                    let a = p.modules.get(&site.name)?;
                    still_anchored(f, a, "module").then_some(a)
                });
                let Some(target) = matches.next() else {
                    continue;
                };
                if matches.next().is_some() {
                    continue;
                }
                let mut relation = edge(
                    &site.owner.id,
                    &target.id,
                    "implements",
                    site.line,
                    site.column,
                    "ruby-explicit-local-mixin",
                );
                relation.metadata["mixinKind"] = json!(site.operation);
                out.entry(src.clone()).or_default().push(relation);
            }
        }
    }
}
