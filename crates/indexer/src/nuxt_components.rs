//! Bounded default Nuxt 3 component navigation, not a runtime registry or import.
use crate::es_modules::Modules;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Links = BTreeMap<String, Vec<Edge>>;

#[cfg(not(unix))]
pub(crate) fn prepare(_: &Dir, _: &[GraphFile], _: &BTreeSet<&str>, _: &Modules) -> Links {
    Links::new()
}

#[cfg(unix)]
mod unix {
    use super::*;
    use crate::route_candidates::probe_declaration;
    use cap_std::fs::{MetadataExt, OpenOptions, OpenOptionsExt};
    use serde::Deserialize;
    use serde_json::{json, Value};
    use std::{cell::RefCell, io::ErrorKind};

    const MAX_ENTRIES: usize = 256;
    const MAX_VUE: usize = 64;
    const MAX_TEXT: usize = 256 * 1024;
    const MAX_DEPTH: usize = 8;

    #[derive(Deserialize)]
    struct Deps {
        nuxt: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Manifest {
        dependencies: Option<Deps>,
        dev_dependencies: Option<Deps>,
        workspaces: Option<Value>,
        overrides: Option<Value>,
        resolutions: Option<Value>,
        pnpm: Option<Value>,
    }
    fn declares(bytes: &[u8]) -> bool {
        let Ok(m) = serde_json::from_slice::<Manifest>(bytes) else {
            return false;
        };
        if m.workspaces.is_some()
            || m.overrides.is_some()
            || m.resolutions.is_some()
            || m.pnpm.is_some()
        {
            return false;
        }
        let versions: Vec<_> = [m.dependencies, m.dev_dependencies]
            .into_iter()
            .flatten()
            .filter_map(|d| d.nuxt)
            .collect();
        let [v] = versions.as_slice() else {
            return false;
        };
        let v = v.strip_prefix(['^', '~']).unwrap_or(v);
        let mut parts = v.split('.');
        parts.next() == Some("3")
            && (0..2).all(|_| {
                parts.next().is_some_and(|p| {
                    !p.is_empty()
                        && (p == "0" || !p.starts_with('0'))
                        && p.bytes().all(|c| c.is_ascii_digit())
                        && p.parse::<u32>().is_ok()
                })
            })
            && parts.next().is_none()
    }
    fn absent(dir: &Dir, path: &str) -> bool {
        dir.symlink_metadata(path)
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
    }
    fn default_config(bytes: &[u8]) -> bool {
        bytes.len() <= 4096
            && std::str::from_utf8(bytes).is_ok_and(|s| {
                matches!(
                    s.trim(),
                    "" | "export default defineNuxtConfig({})"
                        | "export default defineNuxtConfig({});"
                )
            })
    }
    fn conventional(dir: &Dir) -> bool {
        probe_declaration(dir, "", "package.json", declares)
            .ok()
            .flatten()
            == Some(true)
            && [
                "nuxt.config.js",
                "nuxt.config.mjs",
                "nuxt.config.cjs",
                "nuxt.config.mts",
                "nuxt.config.cts",
                "nuxt.config.json",
                ".nuxtrc",
                "layers",
                "plugins",
                "modules",
                "app",
                "pnpm-workspace.yaml",
                ".config",
            ]
            .into_iter()
            .all(|p| absent(dir, p))
            && match probe_declaration(dir, "", "nuxt.config.ts", default_config) {
                Ok(None | Some(true)) => true,
                _ => false,
            }
    }

    // Deliberately exclude punctuation, index and repeated segment prefixes
    // rather than reproduce Nuxt's broader casing and prefix-folding rules.
    fn segment(s: &str) -> Option<String> {
        let bs = s.as_bytes();
        if bs.is_empty()
            || bs.len() > 64
            || !bs[0].is_ascii_alphabetic()
            || !bs.iter().all(u8::is_ascii_alphabetic)
            || s.eq_ignore_ascii_case("index")
            || bs
                .windows(2)
                .any(|w| w[0].is_ascii_uppercase() && w[1].is_ascii_uppercase())
        {
            return None;
        }
        let mut out = s.to_string();
        out[..1].make_ascii_uppercase();
        Some(out)
    }
    fn alias(path: &str) -> Option<String> {
        let rest = path.strip_prefix("components/")?.strip_suffix(".vue")?;
        let mut output = String::new();
        let mut words = BTreeSet::new();
        for part in rest.split('/') {
            let next = segment(part)?;
            // Every capital starts a new ASCII word. Reject overlap across
            // segments rather than infer Nuxt's partial-prefix deduplication.
            let starts: Vec<_> = next
                .match_indices(|c: char| c.is_ascii_uppercase())
                .map(|(i, _)| i)
                .chain(std::iter::once(next.len()))
                .collect();
            for pair in starts.windows(2) {
                if !words.insert(next[pair[0]..pair[1]].to_owned()) {
                    return None;
                }
            }
            output.push_str(&next);
        }
        (!output.is_empty()
            && output.len() <= 128
            && !output.starts_with("Lazy")
            && !output.starts_with("Nuxt")
            && !matches!(
                output.as_str(),
                "ClientOnly"
                    | "DevOnly"
                    | "Teleport"
                    | "Suspense"
                    | "Transition"
                    | "TransitionGroup"
                    | "KeepAlive"
            ))
        .then_some(output)
    }
    fn stamp(m: &cap_std::fs::Metadata) -> (u64, u64, u64, u64, i64, i64, i64, i64) {
        (
            m.dev(),
            m.ino(),
            m.nlink(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        )
    }
    fn walk(
        parent: &Dir,
        name: &str,
        prefix: &str,
        depth: usize,
        seen: &mut usize,
        paths: &mut Vec<String>,
    ) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        let observed = parent.symlink_metadata(name).ok()?;
        if !observed.is_dir() || observed.dev() != parent.dir_metadata().ok()?.dev() {
            return None;
        }
        let mut opts = OpenOptions::new();
        opts.read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_NONBLOCK);
        let held = parent.open_with(name, &opts).ok()?;
        if stamp(&held.metadata().ok()?) != stamp(&observed) {
            return None;
        }
        let child = Dir::from_std_file(held.into_std());
        for entry in child.entries().ok()? {
            let entry = entry.ok()?;
            *seen += 1;
            if *seen > MAX_ENTRIES {
                return None;
            }
            let name = entry.file_name().into_string().ok()?;
            let path = format!("{prefix}/{name}");
            let ty = entry.file_type().ok()?;
            if ty.is_dir() {
                segment(&name)?;
                walk(&child, &name, &path, depth + 1, seen, paths)?;
            } else if ty.is_file() {
                alias(&path)?;
                let m = child.symlink_metadata(&name).ok()?;
                if !m.is_file()
                    || m.dev() != observed.dev()
                    || m.nlink() != 1
                    || m.len() > MAX_TEXT as u64
                {
                    return None;
                }
                paths.push(path);
                if paths.len() > MAX_VUE {
                    return None;
                }
            } else {
                return None;
            }
        }
        if stamp(&parent.symlink_metadata(name).ok()?) != stamp(&observed) {
            return None;
        }
        Some(())
    }
    fn source(f: &GraphFile, dir: &Dir) -> Option<String> {
        if f.path.len() > 1024 || f.path.split('/').count() > MAX_DEPTH + 2 {
            return None;
        }
        let (parent, leaf) = f.path.rsplit_once('/').unwrap_or(("", f.path.as_str()));
        let mut scope = parent;
        while !scope.is_empty() {
            if probe_declaration(dir, scope, "package.json", |_| false)
                .ok()?
                .is_some()
            {
                return None;
            }
            scope = scope.rsplit_once('/').map_or("", |x| x.0);
        }
        let text = RefCell::new(None);
        let ok = probe_declaration(dir, parent, leaf, |bytes| {
            if bytes.len() > MAX_TEXT {
                return false;
            }
            let Ok(s) = std::str::from_utf8(bytes) else {
                return false;
            };
            if crate::changes::digest(s) != f.content_hash {
                return false;
            }
            text.replace(Some(s.to_owned()));
            true
        })
        .ok()
        .flatten()
            == Some(true);
        if ok {
            text.into_inner()
        } else {
            None
        }
    }
    fn source_path(path: &str) -> bool {
        path == "app.vue"
            || ["components/", "pages/", "layouts/"]
                .iter()
                .any(|prefix| path.starts_with(prefix))
    }
    // Only literal top-level template and absent or simple declaration-only
    // setup block. Reject explicit imports, bindings that shadow an alias,
    // registration code, external scripts, slot/local scope and custom syntax.
    fn template(s: &str) -> Option<(usize, usize, BTreeSet<String>)> {
        let leading = s.trim_start();
        let start = s.len() - leading.len() + "<template>".len();
        let content = leading.strip_prefix("<template>")?;
        let (body, tail) = content.split_once("</template>")?;
        if [
            "<template",
            "<script",
            "<style",
            "v-for",
            "v-slot",
            "v-pre",
            "v-is",
            ":is=",
        ]
        .iter()
        .any(|x| body.contains(x))
            || body
                .as_bytes()
                .windows(2)
                .any(|w| w[0].is_ascii_whitespace() && w[1] == b'#')
        {
            return None;
        }
        let end = start + body.len();
        let tail = tail.trim();
        let mut locals = BTreeSet::new();
        if tail.is_empty() {
            return Some((start, end, locals));
        }
        let (lang, block) = if let Some(b) = tail.strip_prefix("<script setup>") {
            ("javascript", b)
        } else {
            (
                "typescript",
                tail.strip_prefix("<script setup lang=\"ts\">")?,
            )
        };
        let script = block.strip_suffix("</script>")?;
        let ranges = cg_extract::embedded_component_bindings(s, "vue");
        if ranges.len() != 1 || ranges[0].0 != lang || &s[ranges[0].1.clone()] != script {
            return None;
        }
        let mut p = tree_sitter::Parser::new();
        p.set_language(&cg_kernel::grammar_for(lang)?).ok()?;
        let tree = p.parse(script, None)?;
        let root = tree.root_node();
        if root.has_error() || root.named_child_count() > 16 {
            return None;
        }
        for i in 0..root.named_child_count() {
            let n = root.named_child(i)?;
            if n.is_extra() {
                continue;
            }
            if n.kind() != "lexical_declaration"
                || n.child(0)?.kind() != "const"
                || n.named_child_count() != 1
            {
                return None;
            }
            let v = n.named_child(0)?;
            if v.kind() != "variable_declarator" {
                return None;
            }
            let name = v.child_by_field_name("name")?;
            let value = v.child_by_field_name("value")?;
            if name.kind() != "identifier"
                || !(matches!(
                    value.kind(),
                    "number" | "string" | "true" | "false" | "null"
                ) || value.kind() == "object" && value.named_child_count() == 0)
            {
                return None;
            }
            let local = &script[name.byte_range()];
            if !local
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'))
                || !locals.insert(local.to_owned())
            {
                return None;
            }
        }
        Some((start, end, locals))
    }
    pub(super) fn plan(
        dir: &Dir,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
        es: &Modules,
    ) -> Option<Links> {
        if !files
            .iter()
            .any(|f| f.language == "vue" && source_path(&f.path))
            || !conventional(dir)
        {
            return None;
        }
        let mut paths = Vec::new();
        let mut seen = 0;
        walk(dir, "components", "components", 0, &mut seen, &mut paths)?;
        paths.sort();
        let admitted: BTreeMap<_, _> = files
            .iter()
            .filter(|f| f.language == "vue")
            .map(|f| (f.path.as_str(), f))
            .collect();
        // The metadata inventory must agree with the previously admitted
        // component paths in both directions. A removed provider cannot be
        // silently dropped from ambiguity evidence in the held graph.
        if paths.iter().map(String::as_str).collect::<BTreeSet<_>>()
            != admitted
                .keys()
                .copied()
                .filter(|p| p.starts_with("components/"))
                .collect::<BTreeSet<_>>()
        {
            return None;
        }
        let mut aliases = BTreeMap::<String, Vec<(&str, &str)>>::new();
        for path in &paths {
            let f = *admitted.get(path.as_str())?;
            // Validate admitted bytes, ownership and export identity. A covered
            // or unavailable provider is not erased from ambiguity evidence.
            let provider = source(f, dir)?;
            if !provider.trim_start().starts_with("<template>") || !provider.contains("</template>")
            {
                return None;
            }
            let id = es.0.get(path)?.component_id()?;
            aliases.entry(alias(path)?).or_default().push((path, id));
        }
        if admitted.keys().filter(|p| source_path(p)).count() > MAX_VUE {
            return None;
        }
        let mut out = Links::new();
        for (path, f) in admitted {
            if !source_path(path) || covered.contains(path) || f.references.len() > 1024 {
                continue;
            }
            let Some(text) = source(f, dir) else {
                continue;
            };
            let Some((start, end, locals)) = template(&text) else {
                continue;
            };
            let Some(module) = es.0.get(path) else {
                continue;
            };
            for (i, offset) in
                crate::lexical::reference_positions(&text, f.references.iter().enumerate())
            {
                let r = &f.references[i];
                let name = &r.reference_name;
                if module.template_use(r) != Some(true)
                    || r.scip_symbol.is_some()
                    || !r.candidates.is_empty()
                    || r.source_file_path.as_ref().is_some_and(|p| p != &f.path)
                    || locals.iter().any(|local| local.eq_ignore_ascii_case(name))
                    || offset <= start
                    || offset >= end
                {
                    continue;
                }
                let Some(tail) = text[offset..end].strip_prefix(name) else {
                    continue;
                };
                if text.as_bytes().get(offset - 1) != Some(&b'<')
                    || !tail
                        .as_bytes()
                        .first()
                        .is_some_and(|b| b.is_ascii_whitespace() || matches!(b, b'/' | b'>'))
                {
                    continue;
                }
                let Some([(target_path, target_id)]) = aliases.get(name).map(Vec::as_slice) else {
                    continue;
                };
                if *target_path == path || covered.contains(target_path) {
                    continue;
                }
                out.entry(path.into()).or_default().push(Edge {
                    source: r.from_node_id.clone(), target: (*target_id).into(),
                    kind: "possible_module_source_target".into(), line: Some(r.line), column: Some(r.column),
                    provenance: "heuristic".into(), metadata: json!({"basis":"nuxt-default-component-path","alias":name,"runtimeVerified":false}),
                });
            }
        }
        Some(out)
    }
}

#[cfg(unix)]
pub(crate) fn prepare(
    dir: &Dir,
    files: &[GraphFile],
    covered: &BTreeSet<&str>,
    es: &Modules,
) -> Links {
    unix::plan(dir, files, covered, es).unwrap_or_default()
}
