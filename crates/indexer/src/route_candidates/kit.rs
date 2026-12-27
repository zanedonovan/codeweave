//! Declared SvelteKit page/loader companions: no imports synthesized and no project code runs.
use super::{
    probe_declaration,
    web::{kids, parse, text},
};
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use serde::Deserialize;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Default)]
pub(crate) struct KitPages {
    pages: BTreeMap<String, Site>,
    loaders: BTreeMap<String, Site>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceProfile {
    Plain,
    Generated,
    GeneratedRune,
}
struct Site {
    id: String,
    line: u32,
    col: u32,
    profile: SourceProfile,
}
fn folder(path: &str) -> Option<(&str, &str, &str)> {
    let (parent, leaf) = path.rsplit_once('/')?;
    let (root, rel) = if let Some(s) = parent.strip_prefix("src/routes/") {
        ("", s)
    } else if parent == "src/routes" {
        ("", "")
    } else if let Some((r, s)) = parent.rsplit_once("/src/routes/") {
        (r, s)
    } else {
        (parent.strip_suffix("/src/routes")?, "")
    };
    if !rel.is_empty()
        && !rel.split('/').all(|c| {
            !c.is_empty()
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        })
    {
        return None;
    }
    Some((root, parent, leaf))
}
fn pos(s: &str, at: usize) -> (u32, u32) {
    let before = &s[..at];
    (
        before.bytes().filter(|x| *x == b'\n').count() as u32 + 1,
        before
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .encode_utf16()
            .count() as u32,
    )
}
fn token(n: tree_sitter::Node<'_>, k: &str) -> bool {
    (0..n.child_count())
        .filter_map(|i| n.child(i))
        .any(|x| x.kind() == k)
}
/// The one generated type import supplies its exact local binding, never a
/// name guessed from an annotation or a same-named foreign module.
fn generated_import<'s>(n: tree_sitter::Node<'_>, src: &'s str, ty: &str) -> Option<&'s str> {
    if n.kind() != "import_statement" || !token(n, "type") {
        return None;
    }
    let source = n.child_by_field_name("source")?;
    if source.kind() != "string" || !matches!(text(source, src), "'./$types'" | "\"./$types\"") {
        return None;
    }
    let mut parts = kids(n);
    let (clause, literal) = (parts.next()?, parts.next()?);
    if clause.kind() != "import_clause" || literal != source || parts.next().is_some() {
        return None;
    }
    let mut binds = kids(clause);
    let named = binds.next()?;
    if named.kind() != "named_imports" || binds.next().is_some() {
        return None;
    }
    let mut specs = kids(named);
    let spec = specs.next()?;
    if spec.kind() != "import_specifier" || specs.next().is_some() || token(spec, "type") {
        return None;
    }
    let name = spec.child_by_field_name("name")?;
    if !matches!(name.kind(), "identifier" | "type_identifier") || text(name, src) != ty {
        return None;
    }
    if let Some(alias) = spec.child_by_field_name("alias") {
        if alias.kind() != "identifier" || !token(spec, "as") || !kids(spec).eq([name, alias]) {
            return None;
        }
        let local = text(alias, src);
        let mut bytes = local.bytes();
        (local.len() <= 128
            && bytes
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !matches!(local, "data" | "load"))
        .then_some(local)
    } else {
        (kids(spec).count() == 1 && !token(spec, "as")).then(|| text(name, src))
    }
}
fn exact_annotation(n: tree_sitter::Node<'_>, src: &str, ty: &str) -> bool {
    let Some(annotation) = n.child_by_field_name("type") else {
        return false;
    };
    if annotation.kind() != "type_annotation" {
        return false;
    }
    let mut types = kids(annotation);
    let Some(t) = types.next() else {
        return false;
    };
    t.kind() == "type_identifier" && text(t, src) == ty && types.next().is_none()
}

/// Only the direct required `{ data: LocalGeneratedType }` property, not an
/// arbitrary structural type or an optional/readonly/quoted/indexed member.
fn generated_data_annotation(n: tree_sitter::Node<'_>, src: &str, ty: &str) -> bool {
    (|| {
        let annotation = n.child_by_field_name("type")?;
        if annotation.kind() != "type_annotation" {
            return None;
        }
        let mut types = kids(annotation);
        let obj = types.next()?;
        if obj.kind() != "object_type" || types.next().is_some() {
            return None;
        }
        let mut properties = kids(obj);
        let property = properties.next()?;
        if property.kind() != "property_signature" || properties.next().is_some() {
            return None;
        }
        let name = property.child_by_field_name("name")?;
        let annotation = property.child_by_field_name("type")?;
        // Unnamed tokens also matter: optional and readonly modifiers are
        // not included in the named-child sequence of this grammar.
        Some(
            name.kind() == "property_identifier"
                && text(name, src) == "data"
                && (0..property.child_count())
                    .filter_map(|i| property.child(i))
                    .filter(|child| !child.is_extra())
                    .eq([name, annotation])
                && exact_annotation(property, src, ty),
        )
    })()
    .unwrap_or(false)
}

fn direct_props(call: tree_sitter::Node<'_>, src: &str) -> bool {
    (|| {
        let f = call.child_by_field_name("function")?;
        let args = call.child_by_field_name("arguments")?;
        Some(
            call.kind() == "call_expression"
                && f.kind() == "identifier"
                && text(f, src) == "$props"
                && args.kind() == "arguments"
                && kids(args).next().is_none()
                && (0..call.child_count())
                    .filter_map(|i| call.child(i))
                    .filter(|child| !child.is_extra())
                    .eq([f, args]),
        )
    })()
    .unwrap_or(false)
}

fn prop(path: &str, s: &str) -> Option<(usize, SourceProfile)> {
    let s0 = s.trim_start();
    let src = if let Some(x) = s0.strip_prefix("<script>") {
        x
    } else {
        s0.strip_prefix("<script lang=\"ts\">")?
    };
    let (block, tail) = src.split_once("</script>")?;
    if tail.contains("<script") || tail.contains("<svelte:options") || tail.contains("</script>") {
        return None;
    }
    let mut rs = cg_extract::embedded_component_bindings(s, "svelte").into_iter();
    let (lang, range) = rs.next()?;
    if rs.next().is_some() || &s[range.clone()] != block || !path.ends_with("+page.svelte") {
        return None;
    }
    let t = parse(lang, block)?;
    let mut result = None;
    // Restricted body: one optional exact generated type-only import, then a direct declaration.
    let mut es = kids(t.root_node());
    let first = es.next()?;
    let (e, generated) = if first.kind() == "import_statement" {
        if lang != "typescript" {
            return None;
        }
        (
            es.next()?,
            Some(generated_import(first, block, "PageData")?),
        )
    } else {
        (first, None)
    };
    if es.next().is_some() {
        return None;
    }
    if e.kind() == "export_statement" {
        let d = e.child_by_field_name("declaration")?;
        if d.kind() != "lexical_declaration" || !d.child(0).is_some_and(|x| x.kind() == "let") {
            return None;
        }
        let mut vars = kids(d);
        let v = vars.next()?;
        if vars.next().is_some()
            || v.kind() != "variable_declarator"
            || v.child_by_field_name("value").is_some()
        {
            return None;
        }
        if generated.is_some_and(|ty| !exact_annotation(v, block, ty)) {
            return None;
        }
        let id = v.child_by_field_name("name")?;
        if id.kind() == "identifier" && text(id, block) == "data" {
            let profile = if generated.is_some() {
                SourceProfile::Generated
            } else {
                SourceProfile::Plain
            };
            result = Some((range.start + id.start_byte(), profile))
        }
    } else if e.kind() == "lexical_declaration" && e.child(0).is_some_and(|x| x.kind() == "let") {
        let mut vars = kids(e);
        let v = vars.next()?;
        if vars.next().is_some() {
            return None;
        }
        let obj = v.child_by_field_name("name")?;
        let mut fields = kids(obj);
        let id = fields.next()?;
        if obj.kind() != "object_pattern"
            || fields.next().is_some()
            || id.kind() != "shorthand_property_identifier_pattern"
            || text(id, block) != "data"
        {
            return None;
        }
        let call = v.child_by_field_name("value")?;
        let valid = if let Some(ty) = generated {
            generated_data_annotation(v, block, ty) && direct_props(call, block)
        } else {
            // Preserve the existing no-generated-import source profile.
            let f = call.child_by_field_name("function")?;
            call.kind() == "call_expression"
                && f.kind() == "identifier"
                && text(f, block) == "$props"
                && kids(call.child_by_field_name("arguments")?)
                    .next()
                    .is_none()
        };
        if valid {
            let profile = if generated.is_some() {
                SourceProfile::GeneratedRune
            } else {
                SourceProfile::Plain
            };
            result = Some((range.start + id.start_byte(), profile))
        }
    }
    result
}
fn load(f: &GraphFile, s: &str) -> Option<Site> {
    let t = parse(&f.language, s)?;
    let top = t.root_node();
    if top.named_child_count() > 256 {
        return None;
    }
    let mut obs = None;
    let mut generated = None;
    for n in kids(top) {
        if n.kind() == "import_statement" {
            if f.language != "typescript" || generated.is_some() || obs.is_some() {
                return None;
            }
            generated = Some(generated_import(n, s, "PageServerLoad")?);
            continue;
        }
        if n.kind() != "export_statement" {
            if n.kind() == "comment" {
                continue;
            }
            return None;
        }
        let d = n.child_by_field_name("declaration")?;
        if !matches!(d.kind(), "function_declaration" | "lexical_declaration") {
            return None;
        }
        let dec = if d.kind() == "lexical_declaration" {
            if !d.child(0).is_some_and(|c| c.kind() == "const") {
                return None;
            }
            let mut ds = kids(d);
            let v = ds.next()?;
            if ds.next().is_some() {
                return None;
            }
            v
        } else {
            d
        };
        if generated
            .is_some_and(|ty| dec.kind() != "variable_declarator" || !exact_annotation(dec, s, ty))
        {
            return None;
        }
        let name = dec.child_by_field_name("name")?;
        if name.kind() != "identifier" || text(name, s) != "load" || obs.is_some() {
            return None;
        }
        if dec.kind() == "variable_declarator"
            && !dec
                .child_by_field_name("value")
                .is_some_and(|v| matches!(v.kind(), "arrow_function" | "function_expression"))
        {
            return None;
        }
        if (0..n.child_count())
            .filter_map(|i| n.child(i))
            .any(|x| x.kind() == "default")
        {
            return None;
        }
        let (l, c) = pos(s, name.start_byte());
        let mut defs = f.nodes.iter().filter(|r| {
            r.name == "load"
                && matches!(r.kind.as_str(), "function" | "constant")
                && r.start_line <= l
                && r.end_line >= l
        });
        let a = defs.next()?;
        if defs.next().is_some() {
            return None;
        }
        obs = Some(Site {
            id: a.id.clone(),
            line: l,
            col: c,
            profile: if generated.is_some() {
                SourceProfile::Generated
            } else {
                SourceProfile::Plain
            },
        });
    }
    obs
}
#[derive(Deserialize)]
struct Pkg {
    dependencies: Option<Dep>,
    #[serde(rename = "devDependencies")]
    dev: Option<Dep>,
    overrides: Option<serde_json::Value>,
    resolutions: Option<serde_json::Value>,
    workspaces: Option<serde_json::Value>,
    name: Option<String>,
}
#[derive(Deserialize)]
struct Dep {
    #[serde(rename = "@sveltejs/kit")]
    kit: Option<String>,
}
fn package(b: &[u8]) -> bool {
    let Ok(p) = serde_json::from_slice::<Pkg>(b) else {
        return false;
    };
    if p.name.as_deref() == Some("@sveltejs/kit")
        || p.overrides.is_some()
        || p.resolutions.is_some()
        || p.workspaces.is_some()
    {
        return false;
    }
    let versions: Vec<_> = [p.dependencies, p.dev]
        .into_iter()
        .flatten()
        .filter_map(|x| x.kit)
        .collect();
    matches!(versions.as_slice(),[v]if v=="2.20.8")
}
// Separate declaration parser: malformed or incompatible Svelte metadata must
// withhold only the newly admitted typed rune profile, never change the
// established Kit/classic/alias package authority.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunePackage {
    dependencies: Option<RuneDeps>,
    dev_dependencies: Option<RuneDeps>,
    optional_dependencies: Option<RuneDeps>,
    peer_dependencies: Option<RuneDeps>,
    peer_dependencies_meta: Option<RuneDeps>,
    bundled_dependencies: Option<serde_json::Value>,
    bundle_dependencies: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct RuneDeps {
    // Preserve a present null as a declaration; it cannot silently disappear
    // beside a valid declaration in the other section.
    #[serde(default, deserialize_with = "present_dependency")]
    svelte: Option<serde_json::Value>,
}
fn present_dependency<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(d).map(Some)
}
fn generated_rune_package(b: &[u8]) -> bool {
    let Ok(p) = serde_json::from_slice::<RunePackage>(b) else {
        return false;
    };
    if p.bundled_dependencies.is_some()
        || p.bundle_dependencies.is_some()
        || [
            p.optional_dependencies,
            p.peer_dependencies,
            p.peer_dependencies_meta,
        ]
        .into_iter()
        .flatten()
        .any(|d| d.svelte.is_some())
    {
        return false;
    }
    let declarations: Vec<_> = [p.dependencies, p.dev_dependencies]
        .into_iter()
        .flatten()
        .filter_map(|d| d.svelte)
        .collect();
    matches!(declarations.as_slice(), [serde_json::Value::String(version)] if version == "5.28.2")
}
#[derive(Clone, Copy)]
struct PackageAuthority {
    declared: bool,
    generated_runes: bool,
}

fn plain(b: &[u8]) -> bool {
    let Ok(s) = std::str::from_utf8(b) else {
        return false;
    };
    let Some(tree) = parse("javascript", s) else {
        return false;
    };
    let root = tree.root_node();
    let mut es = kids(root);
    let Some(e) = es.next() else { return false };
    e.kind() == "export_statement"
        && es.next().is_none()
        && (0..e.child_count())
            .filter_map(|i| e.child(i))
            .any(|n| n.kind() == "default")
        && e.child_by_field_name("value")
            .is_some_and(|v| v.kind() == "object" && kids(v).next().is_none())
}
// A plain +page and a layout-reset +page@... cannot both own the same route.
#[cfg(unix)]
fn sole_inputs(dir: &Dir, parent: &str, server: &str, generated: bool) -> Result<bool> {
    use cap_std::fs::{OpenOptions, OpenOptionsExt};
    let mut d = dir.try_clone()?;
    for part in parent.split('/') {
        if matches!(part, "" | "." | "..") {
            return Ok(false);
        }
        let mut opt = OpenOptions::new();
        opt.read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK);
        let Ok(next) = d.open_with(part, &opt) else {
            return Ok(false);
        };
        d = Dir::from_std_file(next.into_std());
    }
    let leaf = server.rsplit('/').next().unwrap_or("");
    for (n, item) in d.entries()?.enumerate() {
        if n >= 1024 {
            return Ok(false);
        }
        let name = item?.file_name();
        let Some(name) = name.to_str() else {
            return Ok(false);
        };
        // A real local module can shadow the generated framework identity.
        // Names only; no generated source or module resolution is attempted.
        if generated {
            let lower = name.to_ascii_lowercase();
            if lower == "$types" || lower.starts_with("$types.") {
                return Ok(false);
            }
        }
        if name.starts_with("+page") && name != "+page.svelte" && name != leaf {
            return Ok(false);
        }
    }
    Ok(true)
}
#[cfg(not(unix))]
fn sole_inputs(_: &Dir, _: &str, _: &str, _: bool) -> Result<bool> {
    Ok(false)
}
impl KitPages {
    pub(crate) fn scan(&mut self, f: &GraphFile, s: &str) {
        if s.len() > 256 * 1024 {
            return;
        }
        let Some((_, _, leaf)) = folder(&f.path) else {
            return;
        };
        if leaf == "+page.svelte" && f.language == "svelte" {
            if let Some(((at, profile), node)) =
                prop(&f.path, s).zip(f.nodes.iter().find(|r| r.kind == "file"))
            {
                let (line, col) = pos(s, at);
                self.pages.insert(
                    f.path.clone(),
                    Site {
                        id: node.id.clone(),
                        line,
                        col,
                        profile,
                    },
                );
            }
        } else if matches!(leaf, "+page.server.js" | "+page.server.ts") {
            if let Some(n) = load(f, s) {
                self.loaders.insert(f.path.clone(), n);
            }
        }
    }
    pub(crate) fn links(
        &self,
        dir: &Dir,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
    ) -> Result<BTreeMap<String, Vec<Edge>>> {
        let mut out = BTreeMap::new();
        let known = files
            .iter()
            .map(|f| f.path.as_str())
            .collect::<BTreeSet<_>>();
        let mut packages = BTreeMap::new();
        let mut nested = BTreeMap::new();
        for (path, page) in &self.pages {
            if covered.contains(path.as_str()) {
                continue;
            }
            let Some((root, p, _)) = folder(path) else {
                continue;
            };
            let mut paths = ["+page.server.js", "+page.server.ts"]
                .map(|l| format!("{p}/{l}"))
                .into_iter()
                .filter(|n| known.contains(n.as_str()));
            let Some(ln) = paths.next() else { continue };
            let Some(loader) = self.loaders.get(&ln) else {
                continue;
            };
            if paths.next().is_some() || covered.contains(ln.as_str()) {
                continue;
            }
            if !packages.contains_key(root) {
                // Both profiles come from the same exact held manifest bytes.
                // The callback result cannot grant authority on an unsafe read.
                let generated_runes = Cell::new(false);
                let declared = probe_declaration(dir, root, "package.json", |bytes| {
                    let ordinary = package(bytes);
                    generated_runes.set(ordinary && generated_rune_package(bytes));
                    ordinary
                })? == Some(true)
                    && probe_declaration(dir, root, "svelte.config.js", plain)? != Some(false);
                packages.insert(
                    root,
                    PackageAuthority {
                        declared,
                        generated_runes: declared && generated_runes.get(),
                    },
                );
            }
            let authority = packages[root];
            if !authority.declared
                || page.profile == SourceProfile::GeneratedRune && !authority.generated_runes
            {
                continue;
            }
            // A nested package is a boundary, and a competing sibling remains a competitor even if ignored by the index.
            let mut owner = p;
            let mut denied = false;
            while owner != root {
                if !nested.contains_key(owner) {
                    nested.insert(
                        owner,
                        probe_declaration(dir, owner, "package.json", |_| true)?.is_some(),
                    );
                }
                if nested[owner] {
                    denied = true;
                    break;
                }
                owner = owner.rsplit_once('/').map_or("", |x| x.0);
            }
            if denied {
                continue;
            }
            if !sole_inputs(
                dir,
                p,
                &ln,
                page.profile != SourceProfile::Plain || loader.profile != SourceProfile::Plain,
            )? {
                continue;
            }
            out.insert(path.clone(),vec![Edge{source:page.id.clone(),target:loader.id.clone(),kind:"references".into(),line:Some(page.line),column:Some(page.col),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"sveltekit-page-data","basis":"declared-server-loader","targetFile":ln,"targetLine":loader.line,"targetColumn":loader.col,"runtimeVerified":false})}]);
        }
        Ok(out)
    }
}
