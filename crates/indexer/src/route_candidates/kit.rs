//! Declared SvelteKit page/loader companions: no imports synthesized and no project code runs.
use super::{
    probe_declaration,
    web::{kids, parse, text},
};
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct KitPages {
    pages: BTreeMap<String, Site>,
    loaders: BTreeMap<String, Site>,
}
struct Site {
    id: String,
    line: u32,
    col: u32,
    generated: bool,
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
fn generated_import(n: tree_sitter::Node<'_>, src: &str, ty: &str) -> bool {
    if n.kind() != "import_statement" || !token(n, "type") {
        return false;
    }
    let Some(source) = n.child_by_field_name("source") else {
        return false;
    };
    if source.kind() != "string" || !matches!(text(source, src), "'./$types'" | "\"./$types\"") {
        return false;
    }
    let mut parts = kids(n);
    let (Some(clause), Some(literal)) = (parts.next(), parts.next()) else {
        return false;
    };
    if clause.kind() != "import_clause" || literal != source || parts.next().is_some() {
        return false;
    }
    let mut binds = kids(clause);
    let Some(named) = binds.next() else {
        return false;
    };
    if named.kind() != "named_imports" || binds.next().is_some() {
        return false;
    }
    let mut specs = kids(named);
    let Some(spec) = specs.next() else {
        return false;
    };
    if spec.kind() != "import_specifier"
        || specs.next().is_some()
        || spec.child_by_field_name("alias").is_some()
        || token(spec, "type")
    {
        return false;
    }
    let Some(name) = spec.child_by_field_name("name") else {
        return false;
    };
    matches!(name.kind(), "identifier" | "type_identifier")
        && text(name, src) == ty
        && kids(spec).count() == 1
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

fn prop(path: &str, s: &str) -> Option<(usize, bool)> {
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
        if lang != "typescript" || !generated_import(first, block, "PageData") {
            return None;
        }
        (es.next()?, true)
    } else {
        (first, false)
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
        if generated && !exact_annotation(v, block, "PageData") {
            return None;
        }
        let id = v.child_by_field_name("name")?;
        if id.kind() == "identifier" && text(id, block) == "data" {
            result = Some(range.start + id.start_byte())
        }
    } else if e.kind() == "lexical_declaration" && e.child(0).is_some_and(|x| x.kind() == "let") {
        if generated {
            return None;
        }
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
        let f = call.child_by_field_name("function")?;
        if call.kind() == "call_expression"
            && f.kind() == "identifier"
            && text(f, block) == "$props"
            && kids(call.child_by_field_name("arguments")?)
                .next()
                .is_none()
        {
            result = Some(range.start + id.start_byte())
        }
    }
    result.map(|at| (at, generated))
}
fn load(f: &GraphFile, s: &str) -> Option<Site> {
    let t = parse(&f.language, s)?;
    let top = t.root_node();
    if top.named_child_count() > 256 {
        return None;
    }
    let mut obs = None;
    let mut generated = false;
    for n in kids(top) {
        if n.kind() == "import_statement" {
            if f.language != "typescript"
                || generated
                || obs.is_some()
                || !generated_import(n, s, "PageServerLoad")
            {
                return None;
            }
            generated = true;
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
            && (dec.kind() != "variable_declarator" || !exact_annotation(dec, s, "PageServerLoad"))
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
            generated,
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
            if let Some(((at, generated), node)) =
                prop(&f.path, s).zip(f.nodes.iter().find(|r| r.kind == "file"))
            {
                let (line, col) = pos(s, at);
                self.pages.insert(
                    f.path.clone(),
                    Site {
                        id: node.id.clone(),
                        line,
                        col,
                        generated,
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
                let ok = probe_declaration(dir, root, "package.json", package)? == Some(true)
                    && probe_declaration(dir, root, "svelte.config.js", plain)? != Some(false);
                packages.insert(root, ok);
            }
            if !packages[root] {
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
            if !sole_inputs(dir, p, &ln, page.generated || loader.generated)? {
                continue;
            }
            out.insert(path.clone(),vec![Edge{source:page.id.clone(),target:loader.id.clone(),kind:"references".into(),line:Some(page.line),column:Some(page.col),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"sveltekit-page-data","basis":"declared-server-loader","targetFile":ln,"targetLine":loader.line,"targetColumn":loader.col,"runtimeVerified":false})}]);
        }
        Ok(out)
    }
}
