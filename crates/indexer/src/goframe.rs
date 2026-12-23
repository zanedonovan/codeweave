//! GoFrame reflective route declarations and possible handler signatures.
//! Require direct Meta and unique scoped request/result/method declarations.
//! Route paths are verbatim; runtime group prefixes,
//! registration, network reachability, and external services are not inferred.
use super::resolution::GoModules;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;
mod signature;
use signature::{Declaration, Handler, TypeRef};
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn text<'s>(n: Ast<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn field<'s>(n: Ast<'_>, f: &str, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name(f)?, src))
}
fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |x| x.0)
}
type Package = (String, String); // nearest module root + effective import path
fn package_scope(mods: &GoModules, path: &str) -> Option<Package> {
    let d = directory(path);
    let (root, m) = mods
        .0
        .iter()
        .filter(|(r, _)| {
            r.is_empty()
                || d == r.as_str()
                || d.strip_prefix(r.as_str())
                    .is_some_and(|s| s.starts_with('/'))
        })
        .max_by_key(|(r, _)| r.len())?;
    let suffix = d.strip_prefix(root)?.trim_start_matches('/');
    Some((
        root.clone(),
        if suffix.is_empty() {
            m.to_string()
        } else {
            format!("{m}/{suffix}")
        },
    ))
}
// Go reflect.StructTag syntax is key:"quoted value" separated by spaces.
// Accept literal path/method values only (no guessed escape decoding).
pub(crate) fn tag(mut raw: &str) -> Option<(String, String)> {
    raw = raw.strip_prefix('`')?.strip_suffix('`')?;
    let mut path = None;
    let mut method = None;
    while !raw.trim_start_matches(' ').is_empty() {
        raw = raw.trim_start_matches(' ');
        let (key, mut rest) = raw.split_once(":\"")?;
        if key.is_empty()
            || key
                .bytes()
                .any(|b| b <= 32 || matches!(b, b':' | b'"' | 127))
        {
            return None;
        }
        let mut esc = false;
        let mut end = None;
        for (i, c) in rest.char_indices() {
            if esc {
                esc = false;
                continue;
            }
            if c == '\\' {
                esc = true
            } else if c == '"' {
                end = Some(i);
                break;
            }
        }
        let end = end?;
        let value = &rest[..end];
        rest = &rest[end + 1..];
        if !rest.is_empty() && !rest.starts_with(' ') {
            return None;
        }
        match key {
            "path"
                if path.is_none()
                    && !value.is_empty()
                    && value.len() <= 1024
                    && !value.contains('\\') =>
            {
                path = Some(value.to_string())
            }
            "method"
                if method.is_none()
                    && !value.is_empty()
                    && value.len() <= 32
                    && value
                        .split(',')
                        .all(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_alphabetic())) =>
            {
                method = Some(value.to_ascii_uppercase())
            }
            "path" | "method" => return None,
            _ => (),
        }
        raw = rest;
    }
    Some((method.unwrap_or_else(|| "ANY".into()), path?))
}
fn direct_meta<'a>(body: Ast<'a>, src: &str, imports: &BTreeSet<&str>) -> Option<Ast<'a>> {
    let mut candidates = kids(body)
        .filter(|n| n.kind() == "field_declaration")
        .filter(|n| {
            // Count any direct Meta spelling, even a non-framework or pointer
            // alternative. A second same-name field must not vanish from the census.
            (0..n.child_count()).any(|i| {
                n.field_name_for_child(i as u32) == Some("name")
                    && n.child(i).is_some_and(|x| text(x, src) == "Meta")
            }) || n.child_by_field_name("name").is_none()
                && n.child_by_field_name("type").is_some_and(|t| {
                    text(t, src)
                        .rsplit('.')
                        .next()
                        .is_some_and(|s| s.trim_start_matches('*') == "Meta")
                })
        });
    let meta = candidates.next()?;
    if candidates.next().is_some()
        || (0..meta.child_count())
            .filter(|i| meta.field_name_for_child(*i as u32) == Some("name"))
            .count()
            > 1
        || meta
            .child_by_field_name("name")
            .is_some_and(|n| text(n, src) != "Meta")
    {
        return None;
    }
    let q = meta
        .child_by_field_name("type")
        .filter(|n| n.kind() == "qualified_type")?;
    (field(q, "name", src) == Some("Meta")
        && field(q, "package", src).is_some_and(|p| imports.contains(p))
        && !text(meta, src).trim_start().starts_with('*'))
    .then_some(meta)
}

#[derive(Default)]
struct File {
    pkg: String,
    imports: Vec<(Option<String>, String)>,
    routes: Vec<(String, Node)>,
    handlers: Vec<Handler>,
    types: BTreeMap<String, Vec<Declaration>>,
    opaque: bool,
    error_shadow: bool,
}
#[derive(Default)]
pub struct Bridge {
    files: BTreeMap<String, File>,
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str, root: Ast<'_>, pkg: &str) {
        if f.path.ends_with("_test.go") {
            return;
        }
        let mut doc = File {
            pkg: pkg.into(),
            opaque: root.has_error(),
            error_shadow: signature::shadows_error(root, src),
            ..Default::default()
        };
        if doc.opaque {
            self.files.insert(f.path.clone(), doc);
            return;
        }
        let mut gf = BTreeSet::new();
        for decl in kids(root).filter(|n| n.kind() == "import_declaration") {
            let mut queue = vec![decl];
            while let Some(n) = queue.pop() {
                if n.kind() != "import_spec" {
                    queue.extend(kids(n));
                    continue;
                }
                let Some(path) =
                    field(n, "path", src).and_then(|v| v.strip_prefix('"')?.strip_suffix('"'))
                else {
                    doc.opaque = true;
                    continue;
                };
                if path.contains('\\') {
                    doc.opaque = true;
                    continue;
                }
                let local = field(n, "name", src);
                if local == Some(".") {
                    doc.opaque = true;
                    continue;
                }
                if local == Some("_") {
                    continue;
                }
                if matches!(
                    path,
                    "github.com/gogf/gf/frame/g" | "github.com/gogf/gf/v2/frame/g"
                ) {
                    gf.insert(local.unwrap_or("g"));
                }
                doc.imports.push((local.map(str::to_string), path.into()));
            }
        }
        let mut methods = BTreeMap::<(&str, u32), Vec<&str>>::new();
        for n in f.nodes.iter().filter(|n| n.kind == "method") {
            methods
                .entry((&n.name, n.start_line))
                .or_default()
                .push(&n.id);
        }
        for n in kids(root) {
            if n.kind() == "type_declaration" {
                for decl in kids(n).filter(|n| matches!(n.kind(), "type_spec" | "type_alias")) {
                    if let Some(name) = field(decl, "name", src) {
                        doc.types
                            .entry(name.into())
                            .or_default()
                            .push(signature::decl_kind(decl));
                    }
                    if gf.is_empty()
                        || doc.opaque
                        || signature::decl_kind(decl) != Declaration::Struct
                    {
                        continue;
                    }
                    let Some(req) = field(decl, "name", src)
                        .filter(|n| n.chars().next().is_some_and(char::is_uppercase))
                    else {
                        continue;
                    };
                    let Some(body) = decl
                        .child_by_field_name("type")
                        .filter(|n| n.kind() == "struct_type")
                        .and_then(|n| kids(n).find(|b| b.kind() == "field_declaration_list"))
                    else {
                        continue;
                    };
                    let Some(meta) = direct_meta(body, src, &gf) else {
                        continue;
                    };
                    let Some((method, path)) = field(meta, "tag", src).and_then(tag) else {
                        continue;
                    };
                    let display = format!("{method} {path}");
                    let line = decl.start_position().row as u32 + 1;
                    // The natural identity is the request type declaration,
                    // not the following annotation line. Keep each span honest.
                    let Some(name_node) = decl.child_by_field_name("name") else {
                        continue;
                    };
                    let col = |pos: usize| {
                        let off = src[..pos].rfind('\n').map_or(0, |i| i + 1);
                        src[off..pos].encode_utf16().count() as u32
                    };
                    let route = Node {
                        id: cg_kernel::node_id(&f.path, "route", &format!("{req}:{display}"), line),
                        kind: "route".into(),
                        name: display,
                        qualified_name: format!("{}::goframe-route:{pkg}.{req}", f.path),
                        file_path: f.path.clone(),
                        language: "go".into(),
                        start_line: line,
                        end_line: line,
                        start_column: col(name_node.start_byte()),
                        end_column: col(name_node.end_byte()),
                        metadata: serde_json::json!({"framework":"goframe","synthesizedBy":"goframe-route","annotationLine":meta.start_position().row as u32+1,"annotationColumn":col(meta.start_byte())}),
                        ..Default::default()
                    };
                    doc.routes.push((req.into(), route));
                }
            } else if n.kind() == "method_declaration" && !doc.opaque {
                let line = n.start_position().row as u32 + 1;
                let id = field(n, "name", src)
                    .and_then(|name| methods.get(&(name, line)))
                    .and_then(|ids| match ids.as_slice() {
                        [id] => Some((*id).into()),
                        _ => None,
                    });
                if let Some(handler) = signature::signature(n, src, &doc.imports, id, line) {
                    doc.handlers.push(handler);
                }
            }
        }
        self.files.insert(f.path.clone(), doc);
    }
    pub fn apply(
        self,
        files: &mut [GraphFile],
        mods: &GoModules,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut edges = BTreeMap::<String, Vec<Edge>>::new();
        if self.files.values().all(|f| f.routes.is_empty()) {
            return edges;
        }
        type Key = (Package, String, String);
        let mut wanted = BTreeMap::<Key, Vec<(&str, &Node)>>::new();
        let mut packages = BTreeMap::<Package, BTreeSet<&str>>::new();
        let mut types = BTreeMap::<Key, Vec<Declaration>>::new();
        let mut opaque = BTreeSet::<Package>::new();
        let mut shadowed = BTreeSet::<Package>::new();
        let owned_paths = self
            .files
            .keys()
            .filter_map(|p| Some((p.as_str(), package_scope(mods, p)?)))
            .collect::<BTreeMap<_, _>>();
        // Census all discovered files, even covered files and those without
        // routes, before deciding whether a candidate is uniquely publishable.
        for (p, f) in &self.files {
            let Some(module) = owned_paths.get(p.as_str()) else {
                continue;
            };
            packages.entry(module.clone()).or_default().insert(&f.pkg);
            if f.opaque {
                opaque.insert(module.clone());
            }
            if f.error_shadow {
                shadowed.insert(module.clone());
            }
            for (name, kinds) in &f.types {
                types
                    .entry((module.clone(), f.pkg.clone(), name.clone()))
                    .or_default()
                    .extend(kinds);
            }
            for (name, node) in &f.routes {
                wanted
                    .entry((module.clone(), f.pkg.clone(), name.clone()))
                    .or_default()
                    .push((p, node));
            }
        }

        // Default Go import names come from package declarations, not path
        // basenames. Only the two known libraries or the complete local
        // package census can prove a default name. Still retain uncertain
        // candidates in the uniqueness census before withholding emission.
        let verified_imports = self
            .files
            .iter()
            .filter_map(|(p, f)| {
                let owner = owned_paths.get(p.as_str())?;
                if opaque.contains(owner) {
                    return None;
                }
                let mut names = BTreeSet::<String>::new();
                for (alias, path) in &f.imports {
                    let name = if let Some(alias) = alias {
                        alias.clone()
                    } else if path == "context" {
                        "context".into()
                    } else if matches!(
                        path.as_str(),
                        "github.com/gogf/gf/frame/g" | "github.com/gogf/gf/v2/frame/g"
                    ) {
                        "g".into()
                    } else {
                        let imported = (owner.0.clone(), path.clone());
                        if opaque.contains(&imported) {
                            return None;
                        }
                        let pkgs = packages.get(&imported)?;
                        if pkgs.len() != 1 {
                            return None;
                        }
                        (*pkgs.first()?).to_string()
                    };
                    if !names.insert(name) {
                        return None;
                    }
                }
                Some((p.as_str(), names))
            })
            .collect::<BTreeMap<_, _>>();
        let unique_type = |key: &Key, expected: Option<Declaration>| {
            if opaque.contains(&key.0) || packages.get(&key.0).is_none_or(|v| v.len() != 1) {
                return false;
            }
            matches!(types.get(key).map(Vec::as_slice), Some([d]) if *d!=Declaration::Opaque && expected.is_none_or(|e| *d==e))
        };
        let resolve = |f: &File, owner: &Package, ty: &TypeRef| -> Option<Key> {
            let Some(alias) = ty.qualifier.as_deref() else {
                return Some((owner.clone(), f.pkg.clone(), ty.name.clone()));
            };
            // A qualified reference cannot select a private name in another package.
            if !ty.name.chars().next().is_some_and(char::is_uppercase) {
                return None;
            }
            let mut found = f.imports.iter().filter_map(|(local, m)| {
                let target = (owner.0.clone(), m.clone());
                let pkgs = packages.get(&target)?;
                if pkgs.len() != 1 {
                    return None;
                }
                let pkg = *pkgs.first()?;
                (local.as_deref().unwrap_or(pkg) == alias)
                    .then(|| (target, pkg.into(), ty.name.clone()))
            });
            let one = found.next()?;
            found.next().is_none().then_some(one)
        };
        let mut handlers = BTreeMap::<Key, Vec<(&str, &Handler)>>::new();
        for (p, f) in &self.files {
            let Some(owner) = owned_paths.get(p.as_str()) else {
                continue;
            };
            if opaque.contains(owner) || packages[owner].len() != 1 {
                continue;
            }
            for h in &f.handlers {
                let receiver = (owner.clone(), f.pkg.clone(), h.receiver.clone());
                let Some(req) = resolve(f, owner, &h.request) else {
                    continue;
                };
                let Some(res) = resolve(f, owner, &h.response) else {
                    continue;
                };
                if unique_type(&receiver, Some(Declaration::Struct))
                    && unique_type(&req, Some(Declaration::Struct))
                    && unique_type(&res, None)
                    && wanted.contains_key(&req)
                {
                    handlers.entry(req).or_default().push((p, h));
                }
            }
        }
        let lookup = files
            .iter_mut()
            .enumerate()
            .map(|(i, f)| (f.path.clone(), i))
            .collect::<BTreeMap<_, _>>();
        for (key, routes) in wanted {
            let unambiguous = routes.len() == 1 && unique_type(&key, Some(Declaration::Struct));
            for (p, node) in routes {
                if covered.contains(p) || !verified_imports.contains_key(p) {
                    continue;
                }
                let Some(ix) = lookup.get(p) else { continue };
                if files[*ix].nodes.iter().any(|n| n.id == node.id) {
                    continue;
                }
                files[*ix].nodes.push(node.clone());
                if !unambiguous {
                    continue;
                }
                let Some([(path, h)]) = handlers.get(&key).map(Vec::as_slice) else {
                    continue;
                };
                let Some(id) = &h.id else { continue };
                if covered.contains(path)
                    || verified_imports
                        .get(path)
                        .is_none_or(|names| names.contains("error"))
                    || owned_paths.get(path).is_none_or(|p| shadowed.contains(p))
                {
                    continue;
                }
                let line = h.line;
                edges.entry(p.into()).or_default().push(Edge{source:node.id.clone(),target:id.clone(),kind:"calls".into(),provenance:"heuristic".into(),line:Some(node.start_line),metadata:serde_json::json!({"synthesizedBy":"goframe-route","route":node.name,"requestType":key.2,"declaredAt":format!("{path}:{line}"),"registrationVerified":false,"basis":"declared-request-input"}),..Default::default()});
            }
        }
        edges
    }
}

#[cfg(test)]
mod bounds;
