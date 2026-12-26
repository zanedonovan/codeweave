//! Declaration navigation from plain Blazor field type sites. Do not equate tags,
//! unknown generated namespaces or unvalidated local MSBuild configurations with a classpath.
use super::{Bridge, scopes};
use crate::corpus::held_names::State;
use crate::corpus::{CsharpAuthority, CsharpOmissions, RazorAuthority, RazorOmissions};
use crate::factory_sites::{children, exact_one, text, tree};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Pages {
    /// None means an existing directive file is outside the recognized grammar.
    directives: BTreeMap<String, Option<BTreeSet<String>>>,
    pages: BTreeMap<String, Page>,
}

struct Page {
    imports: BTreeSet<String>,
    sites: Vec<Reference>,
    mixed: bool,
}
#[derive(Default)]
pub(crate) struct Prepared {
    pub(crate) edges: BTreeMap<String, Vec<Edge>>,
    pub(crate) mixed_scopes: BTreeMap<String, String>,
}
impl Prepared {
    pub(crate) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        if self.mixed_scopes.is_empty() {
            return Ok(());
        }
        anyhow::ensure!(
            scopes::discover(dir, self.mixed_scopes.keys())? == self.mixed_scopes,
            "Razor mixed source scope changed before publication; retry"
        );
        Ok(())
    }
}
// Only the explicit source marker, not a general MSBuild evaluation.
fn root_namespace(src: &str) -> Option<&str> {
    fn take<'a>(s: &mut &'a str, token: &str) -> Option<()> {
        *s = s.trim_start().strip_prefix(token)?;
        Some(())
    }
    let mut s = src.trim();
    take(&mut s, r#"<Project Sdk="Microsoft.NET.Sdk.Razor">"#)?;
    take(&mut s, "<PropertyGroup>")?;
    let mut framework = false;
    let mut namespace = None;
    for _ in 0..2 {
        s = s.trim_start();
        if let Some(tail) = s.strip_prefix("<TargetFramework>") {
            let (value, rest) = tail.split_once("</TargetFramework>")?;
            if framework
                || !value.strip_prefix("net").is_some_and(|v| {
                    !v.is_empty()
                        && v.split('.')
                            .all(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_digit()))
                })
            {
                return None;
            }
            framework = true;
            s = rest;
        } else if let Some(tail) = s.strip_prefix("<RootNamespace>") {
            let (value, rest) = tail.split_once("</RootNamespace>")?;
            if namespace.is_some() || !value.split('.').all(word) {
                return None;
            }
            namespace = Some(value);
            s = rest;
        } else {
            return None;
        }
    }
    take(&mut s, "</PropertyGroup>")?;
    if s.trim_start().starts_with("<ItemGroup>") {
        take(&mut s, "<ItemGroup>")?;
        let rest = s
            .trim_start()
            .strip_prefix(r#"<FrameworkReference Include="Microsoft.AspNetCore.App""#)?;
        s = rest.trim_start().strip_prefix("/>")?;
        take(&mut s, "</ItemGroup>")?;
    }
    take(&mut s, "</Project>")?;
    (framework && s.trim().is_empty()).then_some(namespace?)
}
fn project_namespace(dir: &Dir, marker: &str, authority: &RazorAuthority) -> Option<String> {
    let leaf = marker.rsplit('/').next()?;
    if !leaf.strip_suffix(".csproj").is_some_and(word) {
        return None;
    }
    let bytes = authority.read_project(dir, marker)?;
    root_namespace(std::str::from_utf8(&bytes).ok()?).map(str::to_owned)
}

fn word(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
/// Accept literal namespace imports, not aliases, @namespace or C# expressions.
fn using(s: &str) -> Option<&str> {
    let v = s.strip_prefix("@using ")?.trim();
    v.split('.').all(word).then_some(v)
}
fn plain_markup(s: &str) -> bool {
    let Some(tag) = s.strip_prefix('<').and_then(|v| v.split_once('>')) else {
        return false;
    };
    if !word(tag.0) || !tag.0.as_bytes()[0].is_ascii_lowercase() {
        return false;
    }
    tag.1
        .strip_suffix(&format!("</{}>", tag.0))
        .is_some_and(|content| !content.contains(['<', '>', '@']))
}
/// Binding only at the declared type token. The initializer provides no invocation fact.
fn field(s: &str) -> Option<(&str, &str)> {
    let decl = s.strip_prefix("private ")?.strip_suffix(';')?.trim();
    let (left, init) = decl
        .split_once('=')
        .map_or((decl, None), |(l, r)| (l, Some(r.trim())));
    let mut words = left.split_ascii_whitespace();
    let ty = words.next()?;
    let member = words.next()?;
    if !word(ty)
        || !word(member)
        || !ty.as_bytes()[0].is_ascii_uppercase()
        || words.next().is_some()
        || init.is_some_and(|v| v != format!("new {ty}()"))
    {
        return None;
    }
    Some((ty, member))
}
fn page(g: &GraphFile, src: &str) -> Option<(BTreeSet<String>, Vec<Reference>)> {
    let mut imports = BTreeSet::new();
    let mut sites = Vec::new();
    let mut state = 0;
    let mut fields = BTreeSet::new();
    let mut components = g
        .nodes
        .iter()
        .filter(|n| n.kind == "component" && n.qualified_name == format!("{}::{}", g.path, n.name));
    let owner = &components.next()?.id;
    if components.next().is_some() {
        return None;
    }
    let mut positions = BTreeMap::<(u32, u32), Vec<&Reference>>::new();
    for r in g
        .references
        .iter()
        .filter(|r| r.from_node_id == *owner && r.reference_kind == "references")
    {
        positions.entry((r.line, r.column)).or_default().push(r);
    }
    for (i, line) in src.lines().enumerate() {
        let v = line.trim();
        if v.is_empty() {
            continue;
        }
        match state {
            0 if using(v).is_some() => {
                imports.insert(using(v)?.to_owned());
            }
            0 if plain_markup(v) => {}
            0 if v == "@code {" => state = 1,
            1 if v == "}" => state = 2,
            1 => {
                let (ty, member) = field(v)?;
                if !fields.insert(member) {
                    return None;
                }
                let trimmed = line.trim_start();
                let prefix = (line.len() - trimmed.len()) + trimmed.len()
                    - trimmed.strip_prefix("private ")?.trim_start().len();
                let loc = (
                    i as u32 + 1,
                    line.get(..prefix)?.encode_utf16().count() as u32,
                );
                if let Some([r]) = positions.get(&loc).map(Vec::as_slice) {
                    if r.reference_name == ty {
                        sites.push((*r).clone());
                    }
                }
            }
            _ => return None,
        }
    }
    (state == 2 && !sites.is_empty()).then_some((imports, sites))
}
// A real C# member CST, exact original byte mapping, and only field type sites.
fn mixed_page(g: &GraphFile, src: &str) -> Option<Page> {
    const PREFIX: &str = "class __RazorCode__ {\n";
    if src.len() > 256 * 1024 || !g.diagnostics.is_empty() || g.references.len() > 1024 {
        return None;
    }
    let mut imports = BTreeSet::new();
    let mut at = 0;
    let mut start = None;
    let mut end = None;
    for line in src.split_inclusive('\n') {
        let v = line.trim();
        if start.is_none() {
            if v == "@code {" {
                start = Some(at + line.len());
            } else if let Some(ns) = using(v) {
                if !imports.insert(ns.to_owned()) {
                    return None;
                }
            } else if !v.is_empty() && !plain_markup(v) {
                return None;
            }
        } else if !v.is_empty() {
            end = (v == "}").then_some(at);
        }
        at += line.len();
    }
    let start = start?;
    let end = end.filter(|end| *end > start)?;
    let body = src.get(start..end)?;
    if body.lines().any(|line| line.trim_start().starts_with('#')) {
        return None;
    }
    let wrapped = format!("{PREFIX}{body}\n}}");
    let parsed = tree("csharp", &wrapped)?;
    let cls = exact_one(children(parsed.root_node()))?;
    if cls.kind() != "class_declaration"
        || text(cls.child_by_field_name("name")?, &wrapped) != "__RazorCode__"
    {
        return None;
    }
    let members = cls
        .child_by_field_name("body")
        .filter(|n| n.kind() == "declaration_list")?;
    if members.named_child_count() > 64 {
        return None;
    }
    let owner = exact_one(g.nodes.iter().filter(|n| {
        n.kind == "component"
            && n.file_path == g.path
            && n.language == "razor"
            && n.qualified_name == format!("{}::{}", g.path, n.name)
    }))?;
    if g.nodes.iter().filter(|n| n.id == owner.id).count() != 1 {
        return None;
    }
    let mut refs = BTreeMap::<usize, Vec<&Reference>>::new();
    for (i, offset) in crate::lexical::reference_positions(src, g.references.iter().enumerate()) {
        refs.entry(offset).or_default().push(&g.references[i]);
    }
    let mut names = BTreeSet::new();
    let mut types = BTreeSet::new();
    let mut sites = Vec::new();
    let mut methods = 0;
    for m in children(members) {
        match m.kind() {
            "field_declaration" => {
                let line = text(m, &wrapped);
                if line.contains('\n') {
                    return None;
                }
                let (ty, name) = field(line)?;
                let mut cs = children(m);
                let modifier = cs.next()?;
                let decl = cs.next()?;
                if modifier.kind() != "modifier"
                    || text(modifier, &wrapped) != "private"
                    || decl.kind() != "variable_declaration"
                    || cs.next().is_some()
                {
                    return None;
                }
                let ty_node = decl.child_by_field_name("type")?;
                let var = exact_one(children(decl).filter(|n| n.kind() == "variable_declarator"))?;
                if ty_node.kind() != "identifier"
                    || text(ty_node, &wrapped) != ty
                    || text(var.child_by_field_name("name")?, &wrapped) != name
                    || !children(decl).eq([ty_node, var])
                    || !names.insert(name)
                {
                    return None;
                }
                types.insert(ty);
                let offset = start.checked_add(ty_node.start_byte().checked_sub(PREFIX.len())?)?;
                if offset >= end || src.get(offset..offset + ty.len()) != Some(ty) {
                    return None;
                }
                let [r] = refs.get(&offset)?.as_slice() else {
                    return None;
                };
                if r.from_node_id != owner.id
                    || r.reference_kind != "references"
                    || r.reference_name != ty
                    || r.scip_symbol.is_some()
                    || !r.candidates.is_empty()
                    || r.source_file_path.as_ref().is_some_and(|p| p != &g.path)
                {
                    return None;
                }
                sites.push((*r).clone());
            }
            "method_declaration" => {
                let name = m.child_by_field_name("name")?;
                let returns = m.child_by_field_name("returns")?;
                let params = m.child_by_field_name("parameters")?;
                let body = m.child_by_field_name("body")?;
                if name.kind() != "identifier"
                    || !word(text(name, &wrapped))
                    || params.kind() != "parameter_list"
                    || body.kind() != "block"
                    || m.child_by_field_name("type_parameters").is_some()
                    || children(m).any(|n| {
                        ![name, returns, params, body].contains(&n)
                            && !(n.kind() == "modifier"
                                && matches!(
                                    text(n, &wrapped),
                                    "private"
                                        | "public"
                                        | "protected"
                                        | "internal"
                                        | "static"
                                        | "async"
                                ))
                    })
                    || !names.insert(text(name, &wrapped))
                {
                    return None;
                }
                methods += 1;
            }
            _ => return None,
        }
    }
    if methods == 0 || sites.is_empty() || types.iter().any(|ty| names.contains(ty)) {
        return None;
    }
    Some(Page {
        imports,
        sites,
        mixed: true,
    })
}

impl Pages {
    pub(crate) fn scan(&mut self, g: &GraphFile, s: &str, mixed_source: bool) {
        if g.language != "razor" || !g.path.ends_with(".razor") {
            return;
        }
        if Path::new(&g.path)
            .file_name()
            .is_some_and(|p| p == "_Imports.razor")
        {
            self.directives.insert(
                g.path.clone(),
                s.lines()
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(|x| using(x).map(str::to_owned))
                    .collect(),
            );
        } else if let Some(p) = page(g, s) {
            self.pages.insert(
                g.path.clone(),
                Page {
                    imports: p.0,
                    sites: p.1,
                    mixed: false,
                },
            );
        } else if let Some(p) = mixed_source.then(|| mixed_page(g, s)).flatten() {
            self.pages.insert(g.path.clone(), p);
        }
    }
    pub(crate) fn links(
        &self,
        dir: &Dir,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        csharp: &Bridge,
        admitted: &BTreeSet<String>,
        omissions: &CsharpOmissions,
        razor_omissions: &RazorOmissions,
        authority: &CsharpAuthority,
        razor_admitted: &BTreeSet<String>,
        razor_authority: &RazorAuthority,
    ) -> anyhow::Result<Prepared> {
        let mut prepared = Prepared::default();
        if self.pages.is_empty() {
            return Ok(prepared);
        }
        let inputs = files
            .iter()
            .filter(|f| f.language == "csharp" || f.language == "razor")
            .map(|f| &f.path);
        let scope_index = scopes::discover(dir, inputs)?;
        // A manifest-less directory fixture has no declared assembly. Report only
        // source candidates in its unconfigured checkout, never a compiled binding.
        let group = |path: &str| {
            scope_index.get(path).map(|v| {
                if v.starts_with("directory:") {
                    ""
                } else {
                    v.as_str()
                }
            })
        };
        let mut catalog = BTreeMap::<(&str, &str), Vec<(&str, &str, Option<&str>)>>::new();
        let mut opaque = BTreeSet::new();
        for f in files.iter().filter(|f| f.language == "csharp") {
            let Some(scope) = group(&f.path) else {
                continue;
            };
            let Some(unit) = csharp.units.get(&f.path) else {
                opaque.insert(scope);
                continue;
            };
            if unit.slots.opaque || unit.unmodeled_global_using {
                opaque.insert(scope);
                continue;
            }
            let classes: BTreeSet<_> = f
                .nodes
                .iter()
                .filter(|n| n.kind == "class")
                .map(|n| n.id.as_str())
                .collect();
            for (fq, n, id) in &unit.slots.declarations {
                if *n == 0 {
                    let (ns, name) = fq.rsplit_once('.').unwrap_or(("", fq.as_str()));
                    catalog.entry((scope, name)).or_default().push((
                        ns,
                        &f.path,
                        id.as_deref().filter(|v| classes.contains(v)),
                    ));
                }
            }
        }
        // A bounded new-profile census, indexed once. Ordinary field-only pages
        // continue on the established catalog even when this census abstains.
        let mixed_enabled = razor_authority.enabled()
            && razor_admitted.len() <= crate::corpus::MAX_RAZOR_SOURCES
            && admitted.len() <= 4096
            && catalog.values().map(Vec::len).sum::<usize>() <= 32768;
        let mut razor_files = BTreeMap::<&str, Option<&GraphFile>>::new();
        let mut names = BTreeMap::<(&str, String), usize>::new();
        let mut paths = BTreeMap::<String, usize>::new();
        if mixed_enabled {
            for f in files.iter().filter(|f| f.language == "razor") {
                razor_files
                    .entry(&f.path)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(f));
                *paths.entry(f.path.to_ascii_lowercase()).or_default() += 1;
                if let Some(scope) = group(&f.path) {
                    if Path::new(&f.path)
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("razor"))
                    {
                        if let Some(stem) = Path::new(&f.path).file_stem().and_then(|v| v.to_str())
                        {
                            *names.entry((scope, stem.to_ascii_lowercase())).or_default() += 1;
                        }
                    }
                }
            }
        }
        let mut supported = BTreeMap::<&str, Option<String>>::new();
        let mut active = BTreeSet::new();
        'pages: for (path, page) in &self.pages {
            let Some(scope) = group(path) else {
                continue;
            };
            if opaque.contains(scope) || covered.contains(path.as_str()) {
                continue;
            }
            let declared_namespace = if page.mixed {
                if !mixed_enabled {
                    continue;
                }
                let ns = supported.entry(scope).or_insert_with(|| {
                    let marker = scope.strip_prefix("project:")?;
                    let root = Path::new(marker).parent().unwrap_or(Path::new(""));
                    if !scopes::qualified_scope_name(scope)
                        || omissions.affects(scope)
                        || razor_omissions.affects(scope)
                        || !authority.complete(scope, admitted)
                        || !razor_authority.complete(marker, razor_admitted)
                        || admitted
                            .iter()
                            .filter(|p| Path::new(p).starts_with(root))
                            .any(|p| {
                                scope_index.get(p).map(String::as_str) != Some(scope)
                                    || !csharp.units.contains_key(p)
                            })
                        || razor_admitted
                            .iter()
                            .filter(|p| Path::new(p).starts_with(root))
                            .any(|p| {
                                scope_index.get(p).map(String::as_str) != Some(scope)
                                    || !razor_files
                                        .get(p.as_str())
                                        .and_then(|f| *f)
                                        .is_some_and(|f| f.diagnostics.is_empty())
                            })
                    {
                        return None;
                    }
                    project_namespace(dir, marker, razor_authority)
                });
                let Some(ns) = ns else {
                    continue;
                };
                Some(ns.clone())
            } else {
                None
            };
            let project = scope
                .strip_prefix("project:")
                .and_then(|p| Path::new(p).parent());
            let mut imports = page.imports.clone();
            for parent in Path::new(path)
                .parent()
                .into_iter()
                .flat_map(Path::ancestors)
            {
                if project.is_some_and(|root| !parent.starts_with(root)) {
                    break;
                }
                let config = parent.join("_Imports.razor");
                let Some(name) = config.to_str() else {
                    continue 'pages;
                };
                if page.mixed {
                    let parent = parent
                        .to_str()
                        .ok_or_else(|| anyhow::anyhow!("Razor parent path unavailable"))?;
                    let folded = name.to_ascii_lowercase();
                    let exact = razor_files.contains_key(name);
                    if paths.get(&folded).copied().unwrap_or(0) != usize::from(exact) {
                        continue 'pages;
                    }
                    match razor_authority.imports_state(dir, parent) {
                        Some(State::Missing) if !exact => continue,
                        Some(State::Regular)
                            if exact && !covered.contains(name) && group(name) == Some(scope) =>
                        {
                            let Some(Some(names)) = self.directives.get(name) else {
                                continue 'pages;
                            };
                            imports.extend(names.iter().cloned());
                            continue;
                        }
                        _ => continue 'pages,
                    }
                }
                match dir.symlink_metadata(&config) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Ok(m)
                        if m.is_file() && !covered.contains(name) && group(name) == Some(scope) =>
                    {
                        let Some(Some(names)) = self.directives.get(name) else {
                            continue 'pages;
                        };
                        imports.extend(names.iter().cloned());
                    }
                    _ => continue 'pages,
                }
            }
            let component = Path::new(path);
            let folder = component.parent().unwrap_or(Path::new(""));
            let relative = if let Some(root) = project {
                folder.strip_prefix(root).unwrap_or(folder)
            } else {
                folder
            };
            let segments: BTreeSet<_> = relative.iter().filter_map(|s| s.to_str()).collect();
            // The SDK can sanitize names such as "a-b" into a different namespace
            // identifier. Never use a lexical directory suffix for that case.
            if relative
                .iter()
                .any(|part| part.to_str().is_none_or(|s| !word(s)))
            {
                continue;
            }
            // Code-behind can introduce a nested type; without a complete compilation,
            // do not attribute any field to an import if a same-named page type exists.
            let Some(stem) = component.file_stem().and_then(|v| v.to_str()) else {
                continue;
            };
            if catalog.contains_key(&(scope, stem)) || page.mixed && !word(stem) {
                continue;
            }
            let mut generated_namespace = BTreeSet::new();
            if let Some(root) = declared_namespace {
                let mut ns = root.clone();
                generated_namespace.insert(ns.clone());
                while let Some((prefix, _)) = ns.rsplit_once('.') {
                    generated_namespace.insert(prefix.to_owned());
                    ns = prefix.to_owned();
                }
                let mut ns = root;
                for part in relative.iter().filter_map(|s| s.to_str()) {
                    ns.push('.');
                    ns.push_str(part);
                    generated_namespace.insert(ns.clone());
                }
            }
            let component_count = |name: &str| {
                names
                    .get(&(scope, name.to_ascii_lowercase()))
                    .copied()
                    .unwrap_or(0)
            };
            if page.mixed && component_count(stem) > 1 {
                continue;
            }
            let mut added_mixed = false;
            for site in &page.sites {
                let name = site.reference_name.as_str();
                if name == stem
                    || page.mixed && (name.eq_ignore_ascii_case(stem) || component_count(name) != 0)
                {
                    continue;
                }
                let Some(candidates) = catalog.get(&(scope, name)) else {
                    continue;
                };
                // RootNamespace is not known to a source-only index. A nonimported
                // namesake in a plausible generated page namespace is a real shadow.
                if candidates.iter().any(|(ns, _, _)| {
                    ns.is_empty()
                        || (!imports.contains(*ns)
                            && (generated_namespace.contains(*ns)
                                || segments.is_empty()
                                || ns
                                    .split('.')
                                    .next_back()
                                    .is_some_and(|s| segments.contains(s))))
                }) {
                    continue;
                }
                let mut hits = candidates.iter().filter(|(ns, _, _)| imports.contains(*ns));
                let Some(&(_, target, Some(id))) = hits.next() else {
                    continue;
                };
                if hits.next().is_some() || covered.contains(target) {
                    continue;
                }
                let component_decoy = folder.join(format!("{name}.razor"));
                if !page.mixed
                    && !matches!(dir.symlink_metadata(&component_decoy),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                {
                    continue;
                }
                let mut metadata = serde_json::json!({"basis":"razor-imported-field-type","runtimeVerified":false,"classpathVerified":false});
                if page.mixed {
                    metadata["sourceProfile"] = serde_json::json!("mixed-code");
                    added_mixed = true;
                }
                prepared.edges.entry(path.clone()).or_default().push(Edge {
                    source: site.from_node_id.clone(),
                    target: id.into(),
                    kind: "references".into(),
                    line: Some(site.line),
                    column: Some(site.column),
                    provenance: "heuristic".into(),
                    metadata,
                });
            }
            if added_mixed {
                active.insert(scope);
            }
        }
        prepared.mixed_scopes.extend(
            scope_index
                .iter()
                .filter(|(_, s)| active.contains(s.as_str()))
                .map(|(p, s)| (p.clone(), s.clone())),
        );
        Ok(prepared)
    }
}
