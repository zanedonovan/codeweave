//! GoFrame reflective route declarations. Require an embedded Meta from the
//! real GoFrame import and a unique handler with that exact local request type
//! as a pointer INPUT. Route paths are verbatim; runtime group prefixes,
//! registration, network reachability, and external services are not inferred.
use super::resolution::GoModules;
use cg_core::{Edge, GraphFile, Node};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;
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
fn package_path(mods: &GoModules, path: &str) -> Option<String> {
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
    Some(if suffix.is_empty() {
        m.to_string()
    } else {
        format!("{m}/{suffix}")
    })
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
#[derive(Default)]
struct File {
    pkg: String,
    imports: Vec<(Option<String>, String)>,
    routes: Vec<(String, Node)>,
    // Declared input type spelling, method id, declaration line.
    handlers: Vec<(Option<String>, String, String, u32)>,
}
#[derive(Default)]
pub struct Bridge {
    files: BTreeMap<String, File>,
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, src: &str, root: Ast<'_>, pkg: &str) {
        let mut doc = File {
            pkg: pkg.into(),
            ..Default::default()
        };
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
                    continue;
                };
                if path.contains('\\') {
                    continue;
                }
                let local = field(n, "name", src);
                if matches!(local, Some("_" | ".")) {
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
            if n.kind() == "type_declaration" && !gf.is_empty() {
                for decl in kids(n).filter(|n| n.kind() == "type_spec") {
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
                    let Some(meta) = kids(body).find(|f| f.kind() == "field_declaration") else {
                        continue;
                    };
                    if meta.child_by_field_name("name").is_some() {
                        continue;
                    }
                    let Some(q) = meta
                        .child_by_field_name("type")
                        .filter(|n| n.kind() == "qualified_type")
                    else {
                        continue;
                    };
                    if field(q, "name", src) != Some("Meta")
                        || !field(q, "package", src).is_some_and(|p| gf.contains(p))
                    {
                        continue;
                    }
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
            } else if n.kind() == "method_declaration" {
                let Some(params) = n.child_by_field_name("parameters") else {
                    continue;
                };
                let line = n.start_position().row as u32 + 1;
                let Some([id]) = field(n, "name", src)
                    .and_then(|name| methods.get(&(name, line)))
                    .map(Vec::as_slice)
                else {
                    continue;
                };
                // GoFrame's conventional controller takes (context.Context, *Req).
                // An arbitrary method taking or returning *Req isn't dispatch proof.
                let ps = kids(params).collect::<Vec<_>>();
                let [ctx, param] = ps.as_slice() else {
                    continue;
                };
                if !matches!(param.kind(), "parameter_declaration")
                    || ps.iter().any(|p| {
                        (0..p.child_count())
                            .filter(|i| p.field_name_for_child(*i as u32) == Some("name"))
                            .count()
                            > 1
                    })
                {
                    continue;
                }
                let Some(ctx) = ctx.child_by_field_name("type").filter(|x| {
                    x.kind() == "qualified_type" && field(*x, "name", src) == Some("Context")
                }) else {
                    continue;
                };
                let Some(ctx_pkg) = field(ctx, "package", src) else {
                    continue;
                };
                if !doc.imports.iter().any(|(local, m)| {
                    m == "context" && local.as_deref().unwrap_or("context") == ctx_pkg
                }) {
                    continue;
                }
                {
                    let Some(t) = param
                        .child_by_field_name("type")
                        .filter(|t| t.kind() == "pointer_type")
                        .and_then(|t| t.named_child(0))
                    else {
                        continue;
                    };
                    let (qual, name) = match t.kind() {
                        "type_identifier" => (None, Some(text(t, src))),
                        "qualified_type" => (field(t, "package", src), field(t, "name", src)),
                        _ => continue,
                    };
                    if let Some(name) = name {
                        doc.handlers.push((
                            qual.map(str::to_string),
                            name.into(),
                            id.to_string(),
                            line,
                        ))
                    }
                }
            }
        }
        if !doc.handlers.is_empty() || !doc.routes.is_empty() {
            self.files.insert(f.path.clone(), doc);
        }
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
        type Key = (String, String, String);
        let mut wanted = BTreeMap::<Key, Vec<(&str, &Node)>>::new();
        let mut packages = BTreeMap::<&str, BTreeSet<&str>>::new();
        let owned_paths = self
            .files
            .keys()
            .filter_map(|p| Some((p.as_str(), package_path(mods, p)?)))
            .collect::<BTreeMap<_, _>>();
        for (p, f) in &self.files {
            if covered.contains(p.as_str()) {
                continue;
            }
            let Some(module) = owned_paths.get(p.as_str()) else {
                continue;
            };
            for (name, node) in &f.routes {
                wanted
                    .entry((module.clone(), f.pkg.clone(), name.clone()))
                    .or_default()
                    .push((p, node));
                packages.entry(module).or_default().insert(&f.pkg);
            }
        }
        let mut handlers = BTreeMap::<Key, BTreeSet<(&str, &str, u32)>>::new();
        for (p, f) in &self.files {
            if covered.contains(p.as_str()) {
                continue;
            }
            for (qual, n, id, line) in &f.handlers {
                let mut keys = BTreeSet::new();
                if let Some(alias) = qual {
                    for (local, m) in &f.imports {
                        if let Some(pkgs) = packages.get(m.as_str()) {
                            for pkg in pkgs {
                                if local.as_deref().unwrap_or(pkg) == alias {
                                    keys.insert((m.clone(), pkg.to_string(), n.clone()));
                                }
                            }
                        }
                    }
                } else if let Some(m) = owned_paths.get(p.as_str()) {
                    keys.insert((m.clone(), f.pkg.clone(), n.clone()));
                }
                if keys.len() == 1 {
                    let k = keys.pop_first().unwrap();
                    if wanted.contains_key(&k) {
                        handlers.entry(k).or_default().insert((id, p, *line));
                    }
                }
            }
        }
        let lookup = files
            .iter_mut()
            .enumerate()
            .map(|(i, f)| (f.path.clone(), i))
            .collect::<BTreeMap<_, _>>();
        for (key, routes) in wanted {
            let unambiguous = routes.len() == 1;
            for (p, node) in routes {
                let Some(ix) = lookup.get(p) else { continue };
                if files[*ix].nodes.iter().any(|n| n.id == node.id) {
                    continue;
                }
                files[*ix].nodes.push(node.clone());
                if !unambiguous {
                    continue;
                }
                if let Some(matches) = handlers.get(&key) {
                    if matches.len() == 1 {
                        let (id, path, line) = matches.first().unwrap();
                        edges.entry(p.into()).or_default().push(Edge{source:node.id.clone(),target:id.to_string(),kind:"calls".into(),provenance:"heuristic".into(),line:Some(node.start_line),metadata:serde_json::json!({"synthesizedBy":"goframe-route","route":node.name,"requestType":key.2,"declaredAt":format!("{path}:{line}"),"registrationVerified":false,"basis":"declared-request-input"}),..Default::default()});
                    }
                }
            }
        }
        edges
    }
}

#[cfg(test)]
mod bounds;
