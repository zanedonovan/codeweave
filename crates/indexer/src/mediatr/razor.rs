//! Declaration navigation from plain Blazor field type sites. Do not equate tags,
//! unknown generated namespaces or unvalidated local MSBuild configurations with a classpath.
use super::{scopes, Bridge};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(crate) struct Pages {
    /// None means an existing directive file is outside the recognized grammar.
    directives: BTreeMap<String, Option<BTreeSet<String>>>,
    pages: BTreeMap<String, (BTreeSet<String>, Vec<Reference>)>,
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
impl Pages {
    pub(crate) fn scan(&mut self, g: &GraphFile, s: &str) {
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
            self.pages.insert(g.path.clone(), p);
        }
    }
    pub(crate) fn links(
        &self,
        dir: &Dir,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        csharp: &Bridge,
    ) -> anyhow::Result<BTreeMap<String, Vec<Edge>>> {
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        if self.pages.is_empty() {
            return Ok(out);
        }
        let inputs = files
            .iter()
            .filter(|f| f.language == "csharp" || f.language == "razor")
            .map(|f| &f.path);
        let scope = scopes::discover(dir, inputs)?;
        // A manifest-less directory fixture has no declared assembly. Report only
        // source candidates in its unconfigured checkout, never a compiled binding.
        let group = |path: &str| {
            scope.get(path).map(|v| {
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
        'pages: for (path, (own, sites)) in &self.pages {
            let Some(scope) = group(path) else {
                continue;
            };
            if opaque.contains(scope) || covered.contains(path.as_str()) {
                continue;
            }
            let project = scope
                .strip_prefix("project:")
                .and_then(|p| Path::new(p).parent());
            let mut imports = own.clone();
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
            if catalog.contains_key(&(scope, stem)) {
                continue;
            }
            for site in sites {
                let name = site.reference_name.as_str();
                if name == stem {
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
                            && (segments.is_empty()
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
                if !matches!(dir.symlink_metadata(&component_decoy),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                {
                    continue;
                }
                out.entry(path.clone()).or_default().push(Edge{source:site.from_node_id.clone(),target:id.into(),kind:"references".into(),line:Some(site.line),column:Some(site.column),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"razor-imported-field-type","runtimeVerified":false,"classpathVerified":false})});
            }
        }
        Ok(out)
    }
}
