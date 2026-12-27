//! Static source evidence for one deliberately narrow Nest RouterModule shape.
//! Never rename a source route or imply that an HTTP application has been started.
use super::web::{kids, parse, string, text};
use crate::{
    es_modules::{Module, Modules},
    project_paths::Paths,
};
use cg_core::{GraphFile, Reference};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
type Key = (String, String);
#[derive(Default)]
pub(crate) struct NestMounts {
    units: BTreeMap<String, Unit>,
    owners: BTreeMap<String, String>,
}
#[derive(Default)]
struct Unit {
    classes: BTreeMap<String, Vec<Class>>,
}
struct Class {
    start: (u32, u32),
    end: (u32, u32),
    module: Option<Declaration>,
    injectable: bool,
}
#[derive(Default)]
struct Declaration {
    controllers: Vec<Reference>,
    imports: Vec<Reference>,
    mounts: Vec<Mount>,
    providers: Vec<Reference>,
    exports: Vec<Reference>,
}
struct Mount {
    prefix: String,
    module: Reference,
}
fn pos(n: Node<'_>, src: &str, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        src[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn one(n: Node<'_>) -> Option<Node<'_>> {
    let mut x = kids(n);
    let a = x.next()?;
    x.next().is_none().then_some(a)
}
fn props<'a>(n: Node<'a>, src: &str) -> Option<BTreeMap<String, Node<'a>>> {
    if n.kind() != "object" || n.named_child_count() > 16 {
        return None;
    }
    let mut m = BTreeMap::new();
    for x in kids(n) {
        if x.kind() != "pair" {
            return None;
        }
        let k = x.child_by_field_name("key")?;
        if k.kind() != "property_identifier" {
            return None;
        }
        if m.insert(text(k, src).into(), x.child_by_field_name("value")?)
            .is_some()
        {
            return None;
        }
    }
    Some(m)
}
fn array(n: Node<'_>) -> Option<impl Iterator<Item = Node<'_>>> {
    (n.kind() == "array" && n.named_child_count() <= 128).then(|| kids(n))
}
fn member<'a>(n: Node<'a>, src: &str) -> Option<Reference> {
    (n.kind() == "identifier").then(|| crate::react_routes::reference(n, src))
}
/// No holes, spread, computed expressions, or provider objects. Inspect the
/// punctuation as well as named children; a sparse array is not a class list.
fn provider_members(n: Node<'_>, src: &str) -> Option<Vec<Reference>> {
    if n.kind() != "array" || n.named_child_count() > 128 {
        return None;
    }
    let mut out = Vec::new();
    let mut cursor = n.walk();
    let mut expect_value = true;
    for child in n.children(&mut cursor) {
        match child.kind() {
            "[" | "]" => (),
            "identifier" if expect_value => {
                out.push(member(child, src)?);
                expect_value = false;
            }
            "," if !expect_value => expect_value = true,
            _ => return None,
        }
    }
    Some(out)
}
fn collect_mounts(
    n: Node<'_>,
    src: &str,
    base: &str,
    depth: usize,
    out: &mut Vec<Mount>,
) -> Option<()> {
    if depth > 8 {
        return None;
    }
    for obj in array(n)? {
        let mut d = props(obj, src)?;
        let part = string(d.remove("path")?, src)?;
        if part.is_empty()
            || part.split('/').any(|p| {
                p.is_empty()
                    || !p
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            })
        {
            return None;
        }
        let prefix = format!("{base}/{part}");
        if prefix.len() > 1024 || out.len() >= 128 {
            return None;
        }
        out.push(Mount {
            prefix: prefix.clone(),
            module: member(d.remove("module")?, src)?,
        });
        if let Some(ch) = d.remove("children") {
            collect_mounts(ch, src, &prefix, depth + 1, out)?
        }
        if !d.is_empty() {
            return None;
        }
    }
    Some(())
}
fn real(m: &Module, n: Node<'_>, src: &str, pkg: &str, name: &str) -> bool {
    n.kind() == "identifier"
        && m.binding(text(n, src), true)
            .is_some_and(|b| b.module == pkg && b.name == name)
}
fn injectable(class: Node<'_>, decoration: Node<'_>, src: &str, m: &Module) -> bool {
    let Some(call) = one(decoration).filter(|n| n.kind() == "call_expression") else {
        return false;
    };
    let Some(function) = call.child_by_field_name("function") else {
        return false;
    };
    let Some(arguments) = call.child_by_field_name("arguments") else {
        return false;
    };
    if !real(m, function, src, "@nestjs/common", "Injectable")
        || kids(call).count() != 2
        || arguments.named_child_count() != 0
    {
        return false;
    }
    // Plain concrete class registration only. No generic, abstract, ambient
    // or inherited class shape acquires additional source authority here.
    let mut cursor = class.walk();
    let unsupported = class.children(&mut cursor).any(|n| {
        matches!(
            n.kind(),
            "abstract" | "declare" | "type_parameters" | "type_parameter_list" | "class_heritage"
        )
    });
    !unsupported
}
fn decl(n: Node<'_>, src: &str, m: &Module) -> Option<Declaration> {
    let call = one(n)?;
    let f = call.child_by_field_name("function")?;
    if !real(m, f, src, "@nestjs/common", "Module") {
        return None;
    }
    let mut d = props(one(call.child_by_field_name("arguments")?)?, src)?;
    let mut o = Declaration::default();
    if let Some(ctrl) = d.remove("controllers") {
        for e in array(ctrl)? {
            o.controllers.push(member(e, src)?)
        }
    }
    if let Some(providers) = d.remove("providers") {
        o.providers = provider_members(providers, src)?;
    }
    if let Some(exports) = d.remove("exports") {
        o.exports = provider_members(exports, src)?;
    }
    if let Some(im) = d.remove("imports") {
        for e in array(im)? {
            if let Some(r) = member(e, src) {
                o.imports.push(r);
                continue;
            }
            let fun = e.child_by_field_name("function")?;
            if e.kind() != "call_expression"
                || fun.kind() != "member_expression"
                || kids(fun).count() != 2
                || text(fun.child_by_field_name("property")?, src) != "register"
                || !real(
                    m,
                    fun.child_by_field_name("object")?,
                    src,
                    "@nestjs/core",
                    "RouterModule",
                )
            {
                return None;
            }
            collect_mounts(
                one(e.child_by_field_name("arguments")?)?,
                src,
                "",
                0,
                &mut o.mounts,
            )?;
        }
    }
    d.is_empty().then_some(o)
}
#[derive(Deserialize)]
struct Pkg {
    dependencies: Option<Deps>,
    name: Option<String>,
    workspaces: Option<serde_json::Value>,
    overrides: Option<serde_json::Value>,
    resolutions: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct Deps {
    #[serde(rename = "@nestjs/core")]
    core: Option<String>,
    #[serde(rename = "@nestjs/common")]
    common: Option<String>,
}
fn package(b: &[u8]) -> bool {
    serde_json::from_slice::<Pkg>(b)
        .ok()
        .filter(|v| {
            v.workspaces.is_none()
                && v.overrides.is_none()
                && v.resolutions.is_none()
                && !matches!(v.name.as_deref(), Some("@nestjs/core" | "@nestjs/common"))
        })
        .and_then(|v| v.dependencies)
        .is_some_and(|v| {
            v.core.as_deref() == Some("11.1.3") && v.common.as_deref() == Some("11.1.3")
        })
}
fn plain_config(b: &[u8]) -> bool {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(b) else {
        return false;
    };
    v.is_object()
        && ["extends", "references"]
            .iter()
            .all(|k| v.get(*k).is_none())
        && v.get("compilerOptions").is_none_or(|o| {
            o.is_object()
                && [
                    "baseUrl",
                    "paths",
                    "rootDirs",
                    "moduleSuffixes",
                    "customConditions",
                    "noResolve",
                ]
                .iter()
                .all(|k| o.get(*k).is_none())
        })
}
fn unique_relative(known: &BTreeSet<&str>, from: &str, spec: &str) -> Option<String> {
    if spec.contains(['\\', ':', '?', '#', '%']) || spec.len() > 1024 {
        return None;
    }
    let mut parts: Vec<_> = from.split('/').collect();
    parts.pop()?;
    for a in spec.split('/') {
        match a {
            "." => (),
            ".." => {
                parts.pop()?;
            }
            "" => return None,
            _ => parts.push(a),
        }
    }
    let p = parts.join("/");
    let f = parts.last()?;
    let mut options = Vec::new();
    if let Some((_, ext)) = f.rsplit_once('.') {
        if ext != "ts" && ext != "js" {
            return None;
        }
        let stem = p.rsplit_once('.')?.0;
        for ext in ["ts", "tsx", "d.ts", "js", "jsx"] {
            options.push(format!("{stem}.{ext}"))
        }
    } else {
        for ext in ["ts", "tsx", "d.ts", "js", "jsx", "mts", "cts", "mjs", "cjs"] {
            options.extend([format!("{p}.{ext}"), format!("{p}/index.{ext}")]);
        }
    }
    let mut present = options.into_iter().filter(|v| known.contains(v.as_str()));
    let v = present.next()?;
    present.next().is_none().then_some(v)
}
impl NestMounts {
    pub(crate) fn scan(&mut self, f: &GraphFile, src: &str, m: &Module) {
        if !matches!(f.language.as_str(), "typescript" | "tsx")
            || !src.contains("@nestjs/common")
            || src.len() > 1024 * 1024
        {
            return;
        }
        let Some(t) = parse(&f.language, src) else {
            return;
        };
        let root = t.root_node();
        if root.named_child_count() > 1024
            || kids(root).any(|n| {
                !matches!(
                    n.kind(),
                    "import_statement" | "class_declaration" | "empty_statement"
                ) && !(n.kind() == "export_statement"
                    && n.child_by_field_name("declaration")
                        .is_some_and(|c| c.kind() == "class_declaration"))
            })
        {
            return;
        }
        let mut u = Unit::default();
        for top in kids(root) {
            let exported = top.kind() == "export_statement";
            let Some(c) = (if exported {
                top.child_by_field_name("declaration")
            } else {
                Some(top)
            })
            .filter(|n| n.kind() == "class_declaration") else {
                continue;
            };
            let Some(n) = c.child_by_field_name("name") else {
                continue;
            };
            if m.has_import(text(n, src)) {
                return;
            }
            let ds: Vec<_> = kids(c)
                .chain(kids(top).filter(|_| exported))
                .filter(|n| n.kind() == "decorator")
                .collect();
            let module = if let [dec] = ds.as_slice() {
                decl(*dec, src, m)
            } else {
                None
            };
            u.classes
                .entry(text(n, src).into())
                .or_default()
                .push(Class {
                    start: pos(top, src, false),
                    end: pos(top, src, true),
                    module,
                    injectable: matches!(ds.as_slice(), [dec] if injectable(c, *dec, src, m)),
                });
        }
        if !u.classes.is_empty() {
            self.units.insert(f.path.clone(), u);
        }
    }
    pub(crate) fn scopes(
        &mut self,
        dir: &cap_std::fs::Dir,
    ) -> anyhow::Result<&BTreeMap<String, String>> {
        let mut cache = BTreeMap::new();
        let mut config = BTreeMap::new();
        for path in self.units.keys() {
            let at = std::path::Path::new(path);
            let mut safe = true;
            for x in at.ancestors().skip(1).filter_map(|x| x.to_str()) {
                let v = if let Some(v) = config.get(x) {
                    *v
                } else {
                    let mut accepted = true;
                    for name in ["tsconfig.json", "jsconfig.json"] {
                        if super::probe_declaration(dir, x, name, plain_config)? == Some(false) {
                            accepted = false;
                            break;
                        }
                    }
                    config.insert(x, accepted);
                    accepted
                };
                if !v {
                    safe = false;
                    break;
                }
            }
            if !safe {
                continue;
            }
            let mut prefix = path.rsplit_once('/').map_or("", |x| x.0);
            loop {
                let ok = if let Some(v) = cache.get(prefix) {
                    *v
                } else {
                    let v = super::probe_declaration(dir, prefix, "package.json", package)?;
                    cache.insert(prefix, v);
                    v
                };
                if let Some(v) = ok {
                    if v {
                        self.owners.insert(path.clone(), prefix.into());
                    }
                    break;
                }
                if prefix.is_empty() {
                    break;
                }
                prefix = prefix.rsplit_once('/').map_or("", |x| x.0);
            }
        }
        Ok(&self.owners)
    }
    fn target(
        &self,
        path: &str,
        r: &Reference,
        m: &Modules,
        known: &BTreeSet<&str>,
        covered: &BTreeSet<&str>,
    ) -> Option<Key> {
        let module = m.0.get(path)?;
        let word = r.reference_name.as_str();
        let local = self.units.get(path)?.classes.get(word);
        let id = if module.has_import(word) {
            let b = module.binding(word, true)?;
            if local.is_some() || !(b.module.starts_with("./") || b.module.starts_with("../")) {
                return None;
            }
            let canon = unique_relative(known, path, &b.module)?;
            if !m.0.get(&canon)?.exports_own_name(&b.name) {
                return None;
            } // deliberately no barrel or star
            (canon, b.name)
        } else {
            (path.to_owned(), word.to_owned())
        };
        if covered.contains(id.0.as_str())
            || self.owners.get(path)? != self.owners.get(&id.0)?
            || self.units.get(&id.0)?.classes.get(&id.1)?.len() != 1
        {
            return None;
        }
        Some(id)
    }
    /// Admit module metadata only when every newly supported class provider
    /// has an exact, direct source identity and every export names one of
    /// those providers. This does not model DI tokens or runtime injection.
    fn class_providers(
        &self,
        path: &str,
        declaration: &Declaration,
        m: &Modules,
        p: &Paths,
        known: &BTreeSet<&str>,
        covered: &BTreeSet<&str>,
    ) -> bool {
        let mut providers = BTreeSet::new();
        for r in &declaration.providers {
            let Some(id) = self.target(path, r, m, known, covered) else {
                return false;
            };
            let Some([class]) = self
                .units
                .get(&id.0)
                .and_then(|u| u.classes.get(&id.1))
                .map(Vec::as_slice)
            else {
                return false;
            };
            if !class.injectable
                || ["@nestjs/core", "@nestjs/common"]
                    .iter()
                    .any(|name| p.module(&id.0, name).is_some())
                || !providers.insert(id)
            {
                return false;
            }
        }
        let mut exports = BTreeSet::new();
        for r in &declaration.exports {
            let Some(id) = self.target(path, r, m, known, covered) else {
                return false;
            };
            if !providers.contains(&id) || !exports.insert(id) {
                return false;
            }
        }
        true
    }
    pub(crate) fn apply(
        &self,
        files: &mut [GraphFile],
        covered: &BTreeSet<&str>,
        m: &Modules,
        p: &Paths,
    ) {
        use serde_json::json;
        let mut mounts: BTreeMap<Key, Vec<(&str, &Mount)>> = BTreeMap::new();
        let mut claims: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        let known = files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<BTreeSet<_>>();
        for (path, unit) in &self.units {
            if covered.contains(path.as_str())
                || !self.owners.contains_key(path)
                || ["@nestjs/core", "@nestjs/common"]
                    .iter()
                    .any(|id| p.module(path, id).is_some())
            {
                continue;
            }
            for (name, classes) in &unit.classes {
                let [cl] = classes.as_slice() else { continue };
                let Some(d) = &cl.module else { continue };
                if !self.class_providers(path, d, m, p, &known, covered) {
                    continue;
                }
                let id = (path.clone(), name.clone());
                for r in &d.controllers {
                    if let Some(t) = self.target(path, r, m, &known, covered) {
                        claims.entry(t).or_default().push(id.clone());
                    }
                }
                let imported: BTreeSet<_> = d
                    .imports
                    .iter()
                    .filter_map(|r| self.target(path, r, m, &known, covered))
                    .collect();
                for a in &d.mounts {
                    if let Some(t) = self
                        .target(path, &a.module, m, &known, covered)
                        .filter(|t| imported.contains(t))
                    {
                        mounts.entry(t).or_default().push((path, a));
                    }
                }
            }
        }
        for f in files.iter_mut() {
            let Some(u) = self.units.get(&f.path) else {
                continue;
            };
            for r in &mut f.nodes {
                if r.kind != "route"
                    || r.metadata["framework"] != "nestjs"
                    || r.metadata["scope"] != "method-decoration"
                {
                    continue;
                }
                let rows = (r.start_line, r.start_column);
                let mut classes = u
                    .classes
                    .iter()
                    .filter(|(_, cs)| matches!(cs.as_slice(),[c]if c.start<=rows&&rows<=c.end));
                let Some((name, _)) = classes.next() else {
                    continue;
                };
                if classes.next().is_some() {
                    continue;
                }
                let Some([owner]) = claims
                    .get(&(f.path.clone(), name.clone()))
                    .map(Vec::as_slice)
                else {
                    continue;
                };
                let Some([(path, mount)]) = mounts.get(owner).map(Vec::as_slice) else {
                    continue;
                };
                let Some((_, bare)) = r.name.split_once(' ') else {
                    continue;
                };
                if !bare.starts_with('/') {
                    continue;
                }
                let full = if bare == "/" {
                    mount.prefix.clone()
                } else {
                    format!("{}{bare}", mount.prefix)
                };
                r.metadata["declaredMount"] = json!({"path":full,"prefix":mount.prefix,"sourceFile":path,"line":mount.module.line,"column":mount.module.column,"moduleFile":owner.0,"module":owner.1,"runtimeVerified":false});
            }
        }
    }
}
