//! ECMAScript static module graph. Only explicit exports are visible to other
//! modules; multiple star exports may resolve to the *same* original binding,
//! but two different declarations (or an unknown star) are not guessed.
use crate::project_paths::{component_language, language, Paths};
use cg_core::{GraphFile, Reference};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct Binding {
    pub module: String,
    pub name: String,
    pub type_only: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Export {
    Local(String),
    Remote(Binding),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct ReExportSite {
    line: u32,
    column: u32,
    name: String,
    owner: String,
    binding: Option<Binding>,
}
struct PendingReExport {
    offset: usize,
    name: String,
    alias: Option<String>,
    binding: Option<Binding>,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Module {
    imports: BTreeMap<String, Vec<Binding>>, // "*" denotes namespace binding
    named: BTreeMap<String, Vec<(Export, bool)>>,
    stars: Vec<(String, bool)>,
    component_id: Option<String>,
    script_bindings: BTreeMap<(u32, u32, String), Binding>,
    markup_binds_locals: bool,
    #[serde(default)]
    complete_ordinary_source: bool,
    // Vec is intentional; a tuple-key map cannot be serialized as JSON by
    // the selected-file publication profile. Sorted by the exact raw site.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reexport_sites: Vec<ReExportSite>,
}
fn text<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn tok(n: Node<'_>, s: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|x| x.kind() == s)
}
fn source<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    let value = text(n.child_by_field_name("source")?, src);
    let inner = value
        .strip_prefix('\'')
        .and_then(|v| v.strip_suffix('\''))
        .or_else(|| value.strip_prefix('"')?.strip_suffix('"'))?;
    (!inner.contains(['\\', '\0'])).then_some(inner)
}
fn spec(n: Node<'_>, src: &str) -> Option<(String, String)> {
    let orig = text(n.child_by_field_name("name")?, src);
    let alias = n
        .child_by_field_name("alias")
        .map(|v| text(v, src))
        .unwrap_or(orig);
    (super::resolution::ident(orig) && super::resolution::ident(alias))
        .then(|| (orig.to_owned(), alias.to_owned()))
}
impl Module {
    pub(crate) fn declared_imports(&self) -> impl Iterator<Item = (&str, &Binding)> {
        self.imports
            .iter()
            .flat_map(|(name, v)| v.iter().map(move |d| (name.as_str(), d)))
    }
    /// Literal forwarded value bindings; consumers may use these as a veto,
    /// not as a proof of local singleton identity.
    pub(crate) fn forwarded_values(&self) -> impl Iterator<Item = Binding> + '_ {
        self.named.values().flatten().filter_map(|(e,ty)|match e {Export::Remote(b) if !*ty && !b.type_only=>Some(b.clone()),_=>None})
            .chain(self.stars.iter().filter(|(_,ty)|!*ty).map(|(module,_)|Binding{module:module.clone(),name:"*".into(),type_only:false}))
    }
    pub fn from_file(file: &GraphFile, src: &str) -> Option<Self> {
        if !component_language(&file.language) {
            let (mut module, pending) = Self::parse_with_sites(&file.language, src)?;
            module.complete_ordinary_source &= file.diagnostics.is_empty();
            // Corroborate the original name token with the actual raw file-owned
            // imports reference. Never interpret a local alias or name match as
            // evidence of the remote origin. Opaque sites still claim the raw
            // occurrence so another resolver cannot accidentally bind it.
            if !pending.is_empty() {
                let mut owners = file.nodes.iter().filter(|n| {
                    n.kind == "file" && n.file_path == file.path
                });
                if let (Some(owner), None) = (owners.next(), owners.next()) {
                    let pending = pending.into_iter().map(|p| (p.offset, p))
                        .collect::<BTreeMap<_, _>>();
                    let mut sites = BTreeMap::new();
                    let refs = file.references.iter().enumerate().filter(|(_, r)| {
                        r.reference_kind == "imports" && r.from_node_id == owner.id
                    });
                    for (i, off) in crate::lexical::reference_positions(src, refs) {
                        let r = &file.references[i];
                        let Some(p) = pending.get(&off).filter(|p| p.name == r.reference_name) else {
                            continue;
                        };
                        let binding = p.binding.clone().filter(|_| {
                            module.complete_ordinary_source
                                && r.scip_symbol.is_none() && r.candidates.is_empty()
                                && r.source_file_path.as_ref().is_none_or(|path| path == &file.path)
                                && p.alias.as_ref().and_then(|a| module.named.get(a))
                                    .is_some_and(|exports| exports.len() == 1)
                        });
                        sites.entry((r.line, r.column, r.reference_name.clone(), r.from_node_id.clone()))
                            .and_modify(|value| *value = None).or_insert(binding);
                    }
                    module.reexport_sites = sites.into_iter().map(|((line, column, name, owner), binding)| {
                        ReExportSite { line, column, name, owner, binding }
                    }).collect();
                }
            }
            return Some(module);
        }
        let stem = Path::new(&file.path).file_stem()?.to_str()?;
        let fq = format!("{}::{stem}", file.path);
        let mut roots = file.nodes.iter().filter(|n| {
            n.kind == "component"
                && n.qualified_name == fq
                && n.metadata["isExported"].as_bool() == Some(true)
        });
        let root = roots.next()?;
        if roots.next().is_some() {
            return None;
        }
        let mut module = Self {
            component_id: Some(root.id.clone()),
            ..Self::default()
        };
        // An SFC has a generated default export; a script export default is
        // not an additional symbol to be chosen by name.
        module
            .named
            .insert("default".into(), vec![(Export::Local(stem.into()), false)]);
        let visible = cg_extract::embedded_component_bindings(src, &file.language);
        let mut positions =
            crate::lexical::reference_positions(src, file.references.iter().enumerate());
        positions.sort_by_key(|(_, off)| *off);
        let mut lines = vec![0];
        lines.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        for (lang, span) in cg_extract::embedded_modules(src, &file.language) {
            let code = &src[span.clone()];
            let block = Self::parse(lang, code)?;
            let front = positions.partition_point(|(_, off)| *off < span.start);
            let back = positions.partition_point(|(_, off)| *off < span.end);
            let start_line = lines
                .partition_point(|off| *off <= span.start)
                .saturating_sub(1);
            let start_col = src[lines[start_line]..span.start].encode_utf16().count() as u32;
            let absolute = &positions[front..back];
            let local = absolute
                .iter()
                .map(|(i, _)| {
                    let mut r = file.references[*i].clone();
                    r.line -= start_line as u32;
                    if r.line == 1 {
                        r.column -= start_col;
                    }
                    r
                })
                .collect::<Vec<_>>();
            let vetoes = crate::lexical::blocked(lang, code, &local);
            for (j, (ix, _)) in absolute.iter().enumerate() {
                let r = &file.references[*ix];
                let value = matches!(
                    r.reference_kind.as_str(),
                    "calls" | "instantiates" | "function_ref"
                );
                if !vetoes.contains(&j) {
                    if let Some(b) = block.binding(&r.reference_name, value) {
                        module
                            .script_bindings
                            .insert((r.line, r.column, r.reference_name.clone()), b);
                    }
                }
            }
            if visible.iter().any(|(l, r)| *l == lang && *r == span) {
                for (name, bindings) in block.imports {
                    module.imports.entry(name).or_default().extend(bindings);
                }
            }
        }
        // Template-local shadowing needs a framework scope graph. Abstain
        // rather than binding tags in v-for/slots/each/snippets or JSX locals.
        module.markup_binds_locals = match file.language.as_str() {
            "vue" => ["v-for", "v-slot", "<template #", " #"]
                .iter()
                .any(|k| src.contains(k)),
            "svelte" => ["{#", "{@", "let:"].iter().any(|k| src.contains(k)),
            "astro" => src.contains("=>") || src.contains("function "),
            _ => false,
        };
        Some(module)
    }
    pub fn template_use(&self, r: &Reference) -> Option<bool> {
        if self
            .script_bindings
            .contains_key(&(r.line, r.column, r.reference_name.clone()))
        {
            return None;
        }
        self.component_id.as_ref().map(|id| {
            !self.markup_binds_locals && id == &r.from_node_id && r.reference_kind == "references"
        })
    }
    /// True only when a value declaration in this source is explicitly exported
    /// (directly, renamed or as default), not because a similarly named symbol exists.
    pub(super) fn exports_local_value(&self, name: &str) -> bool {
        self.named
            .values()
            .flatten()
            .any(|(e, ty)| !*ty && matches!(e,Export::Local(n) if n==name))
    }
    /// One actual named local value export with this exact public name (not a default or a star).
    pub(super) fn exports_own_name(&self, name: &str) -> bool {
        matches!(self.named.get(name).map(Vec::as_slice),Some([(Export::Local(local),false)]) if local==name)
    }
    pub fn component_id(&self) -> Option<&str> {
        self.component_id.as_deref()
    }
    pub fn parse(lang: &str, src: &str) -> Option<Self> {
        Self::parse_with_sites(lang, src).map(|(module, _)| module)
    }
    fn parse_with_sites(lang: &str, src: &str) -> Option<(Self, Vec<PendingReExport>)> {
        if !language(lang) {
            return None;
        }
        let mut m = Self::default();
        let mut pending = Vec::new();
        if !src.contains("import") && !src.contains("export") {
            return Some((m, pending));
        }
        let mut p = Parser::new();
        p.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
        let tree = p.parse(src, None)?;
        let ordinary = matches!(lang, "typescript" | "tsx" | "javascript" | "jsx");
        m.complete_ordinary_source = ordinary && !tree.root_node().has_error();
        for item in children(tree.root_node()) {
            // Legacy consumer maps intentionally retain their behavior. A
            // strict named re-export chase cannot certify an opaque import,
            // named export or star source anywhere in a participating module.
            if matches!(item.kind(), "import_statement" | "export_statement")
                && item.child_by_field_name("source").is_some() && source(item, src).is_none() {
                m.complete_ordinary_source = false;
            }
            match item.kind() {
                "import_statement" => {
                    let Some(module) = source(item, src) else {
                        continue;
                    };
                    let Some(clause) = children(item).find(|n| n.kind() == "import_clause") else {
                        continue;
                    };
                    let mut bind = |local: &str, name: &str, type_only: bool| {
                        m.imports.entry(local.into()).or_default().push(Binding {
                            module: module.into(),
                            name: name.into(),
                            type_only,
                        })
                    };
                    let ty = tok(item, "type");
                    for part in children(clause) {
                        match part.kind() {
                            "identifier" => bind(text(part, src), "default", ty),
                            "namespace_import" => {
                                if let Some(id) = children(part).find(|n| n.kind() == "identifier")
                                {
                                    bind(text(id, src), "*", ty)
                                }
                            }
                            "named_imports" => {
                                for s in children(part) {
                                    if let Some((orig, alias)) = spec(s, src) {
                                        bind(&alias, &orig, ty || tok(s, "type"))
                                    }
                                }
                            }
                            _ => (),
                        }
                    }
                }
                "export_statement" => {
                    let ty = tok(item, "type");
                    let default = tok(item, "default");
                    if let Some(decl) = item.child_by_field_name("declaration") {
                        let declaration_type = matches!(
                            decl.kind(),
                            "type_alias_declaration" | "interface_declaration"
                        );
                        let mut add = |id: Node| {
                            let n = text(id, src);
                            if super::resolution::ident(n) {
                                m.named
                                    .entry(if default { "default".into() } else { n.into() })
                                    .or_default()
                                    .push((Export::Local(n.into()), ty || declaration_type));
                            }
                        };
                        if let Some(id) = decl.child_by_field_name("name") {
                            add(id)
                        } else {
                            for n in children(decl).filter(|n| n.kind() == "variable_declarator") {
                                if let Some(id) = n.child_by_field_name("name") {
                                    add(id)
                                }
                            }
                        }
                        continue;
                    }
                    if default {
                        if let Some(v) = item
                            .child_by_field_name("value")
                            .filter(|v| v.kind() == "identifier")
                        {
                            m.named
                                .entry("default".into())
                                .or_default()
                                .push((Export::Local(text(v, src).into()), ty));
                        }
                        continue;
                    }
                    let module = source(item, src);
                    if let Some(clause) = children(item).find(|n| n.kind() == "export_clause") {
                        for sp in children(clause) {
                            let parsed = spec(sp, src);
                            if ordinary && item.child_by_field_name("source").is_some() && sp.kind() == "export_specifier" {
                                if let Some(n) = sp.child_by_field_name("name").or_else(|| sp.named_child(0)) {
                                    let name = text(n, src);
                                    if !name.is_empty() && name != "default" {
                                        let binding = module.filter(|m| {
                                            matches!(*m, "." | "..") || m.starts_with("./") || m.starts_with("../")
                                        }).zip(parsed.as_ref()).map(|(module, (orig, _))| Binding {
                                            module: module.into(), name: orig.clone(), type_only: ty || tok(sp, "type")
                                        });
                                        pending.push(PendingReExport { offset: n.start_byte(), name: name.into(),
                                            alias: parsed.as_ref().map(|(_, a)| a.clone()), binding });
                                    }
                                }
                            }
                            if let Some((orig, alias)) = parsed {
                                let export = if let Some(module) = module {
                                    Export::Remote(Binding {
                                        module: module.into(),
                                        name: orig,
                                        type_only: false,
                                    })
                                } else {
                                    Export::Local(orig)
                                };
                                m.named
                                    .entry(alias)
                                    .or_default()
                                    .push((export, ty || tok(sp, "type")));
                            }
                        }
                    } else if tok(item, "*") {
                        if let Some(module) = module {
                            m.stars.push((module.into(), ty));
                        }
                    }
                }
                _ => (),
            }
        }
        Some((m, pending))
    }
    /// A remote site with no eligible binding still vetoes local-name fallback.
    pub(super) fn reexport_binding(&self, site: &Reference) -> Option<&Option<Binding>> {
        if site.reference_kind != "imports" { return None; }
        let key = (site.line, site.column, site.reference_name.as_str(), site.from_node_id.as_str());
        let i = self.reexport_sites.binary_search_by(|r| {
            (r.line, r.column, r.name.as_str(), r.owner.as_str()).cmp(&key)
        }).ok()?;
        Some(&self.reexport_sites[i].binding)
    }
    pub(super) fn has_import(&self, word: &str) -> bool {
        self.imports
            .contains_key(word.split('.').next().unwrap_or(word))
    }
    pub fn binding(&self, word: &str, value_use: bool) -> Option<Binding> {
        let (head, member) = word
            .split_once('.')
            .map_or((word, None), |(a, b)| (a, Some(b)));
        let [b] = self.imports.get(head)?.as_slice() else {
            return None;
        };
        if b.type_only && value_use {
            return None;
        }
        match (b.name.as_str(), member) {
            ("*", Some(n)) if super::resolution::ident(n) => Some(Binding {
                name: n.into(),
                ..b.clone()
            }),
            ("*", _) => None,
            (_, None) => Some(b.clone()),
            _ => None,
        }
    }
}
#[derive(Default)]
pub struct Modules(pub BTreeMap<String, Module>);
impl Modules {
    /// Returns canonical (path, local-name) pairs. None signals unresolved
    /// evidence even when another wildcard branch happens to resolve.
    pub fn target(
        &self,
        paths: &Paths,
        from: &str,
        site: &Reference,
        value_use: bool,
    ) -> Option<(String, String)> {
        self.target_with_default(paths, from, site, value_use, |_| false)
    }
    /// Some frameworks prove an anonymous default object directly from their
    /// AST. Only this consumer may supply that fact: `export *` still never
    /// grants access to a default, and genuine ambiguous reexports stay unresolved.
    pub(super) fn target_with_default(
        &self,
        paths: &Paths,
        from: &str,
        site: &Reference,
        value_use: bool,
        direct: impl Fn(&str) -> bool,
    ) -> Option<(String, String)> {
        let module = self.0.get(from)?;
        let b = module
            .script_bindings
            .get(&(site.line, site.column, site.reference_name.clone()))
            .cloned()
            .or_else(|| module.binding(&site.reference_name, value_use))?;
        self.binding_target(paths, from, &b, value_use, direct, |_| true, false)
    }
    pub(super) fn reexport_target(&self, paths: &Paths, from: &str, b: &Binding, covered: &BTreeSet<&str>) -> Option<(String, String)> {
        self.binding_target(paths, from, b, false, |_| false,
            |path| !covered.contains(path) && self.0.get(path).is_some_and(|m| m.complete_ordinary_source), true)
    }
    fn binding_target(&self, paths: &Paths, from: &str, b: &Binding, value_use: bool,
        direct: impl Fn(&str) -> bool, eligible: impl Fn(&str) -> bool, strict_named: bool) -> Option<(String, String)> {
        let path = paths.module(from, &b.module)?;
        let mut found = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut queue = vec![(path, b.name.clone())];
        while let Some((path, name)) = queue.pop() {
            // Cycles are allowed (ESM ResolveExport's resolveSet). Count states,
            // not recursion depth, to bound a diamond-shaped wildcard graph.
            if !visited.insert((path.clone(), name.clone())) {
                continue;
            }
            if visited.len() > 1024 {
                return None;
            }
            if !eligible(&path) { return None; }
            let m = self.0.get(&path)?;
            if let Some(exports) = m.named.get(&name) {
                if strict_named && exports.len() != 1 { return None; }
                for (export, ty) in exports {
                    if *ty && value_use {
                        continue;
                    }
                    let forward = match export {
                        Export::Remote(b) => Some(b.clone()),
                        Export::Local(n) => {
                            if (name == "default" && m.component_id().is_some())
                                || !m.imports.contains_key(n)
                            {
                                found.insert((path.clone(), n.clone()));
                                None
                            } else {
                                Some(m.binding(n, value_use)?)
                            }
                        }
                    };
                    if let Some(b) = forward {
                        queue.push((paths.module(&path, &b.module)?, b.name));
                    }
                }
            } else if name == "default" && direct(&path) {
                found.insert((path, "default".into()));
            } else if name != "default" {
                for (module, ty) in &m.stars {
                    if !*ty || !value_use {
                        queue.push((paths.module(&path, module)?, name.clone()));
                    }
                }
            }
        }
        (found.len() == 1).then(|| found.pop_first().unwrap())
    }
}
