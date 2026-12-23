//! Possible file navigation under one explicit, checkout-local Lua search pattern.
//! Never open a path taken from program text. Source text is not a loader, and
//! package.preload, searchers or package.loaded can supersede the disk file.
use cap_std::{ambient_authority, fs::Dir};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub(super) struct Layouts(Vec<Site>);
struct Site {
    source: String,
    from: String,
    base: String,
    module: String,
    line: u32,
    column: u32,
}
fn named(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra() && n.kind() != "empty_statement")
}
fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut kids = named(n);
    let one = kids.next()?;
    kids.next().is_none().then_some(one)
}
fn of<'s>(n: Node<'_>, src: &'s str) -> &'s str {
    &src[n.byte_range()]
}
fn quoted<'s>(n: Node<'_>, src: &'s str) -> Option<&'s str> {
    if n.kind() != "string" {
        return None;
    }
    let child = only(n)?;
    if child.kind() != "string_content" {
        return None;
    }
    let raw = of(n, src);
    let value = of(child, src);
    let ok = ['"', '\'']
        .iter()
        .any(|&q| raw.strip_prefix(q).and_then(|r| r.strip_suffix(q)) == Some(value));
    (ok && !value.contains(['\\', '\0', '\r', '\n']) && value.len() <= 4096).then_some(value)
}
fn local_call(site: Node<'_>) -> Option<Node<'_>> {
    if site.kind() == "function_call" {
        return Some(site);
    }
    if site.kind() != "variable_declaration" {
        return None;
    }
    let assign = only(site)?;
    if assign.kind() != "assignment_statement" {
        return None;
    }
    let mut parts = named(assign);
    let lhs = parts.next()?;
    let rhs = parts.next()?;
    if parts.next().is_some()
        || lhs.kind() != "variable_list"
        || only(lhs)?.kind() != "identifier"
        || rhs.kind() != "expression_list"
    {
        return None;
    }
    let call = only(rhs)?;
    (call.kind() == "function_call").then_some(call)
}
impl Layouts {
    pub fn scan(&mut self, f: &GraphFile, src: &str) {
        if f.language != "lua"
            || !src.contains("package")
            || !src.contains("path")
            || !src.contains("?.lua")
            || !f.references.iter().any(|r| r.reference_kind == "imports")
        {
            return;
        }
        if let Some(site) = Self::site(f, src) {
            self.0.push(site)
        }
    }
    fn site(f: &GraphFile, src: &str) -> Option<Site> {
        let mut p = Parser::new();
        p.set_language(&cg_kernel::grammar_for("lua")?).ok()?;
        let tree = p.parse(src, None)?;
        if tree.root_node().has_error() {
            return None;
        }
        let mut top = named(tree.root_node());
        let first = top.next()?;
        if first.kind() != "assignment_statement" {
            return None;
        }
        let mut a = named(first);
        let vars = a.next()?;
        let values = a.next()?;
        if a.next().is_some()
            || vars.kind() != "variable_list"
            || values.kind() != "expression_list"
        {
            return None;
        }
        let field = only(vars)?;
        if field.kind() != "dot_index_expression" || of(field, src) != "package.path" {
            return None;
        }
        let base = quoted(only(values)?, src)?.strip_suffix("/?.lua")?;
        if base.contains([';', '?']) {
            return None;
        }
        let call = local_call(top.next()?)?;
        let callee = call.child_by_field_name("name")?;
        if callee.kind() != "identifier" || of(callee, src) != "require" {
            return None;
        }
        let module = quoted(only(call.child_by_field_name("arguments")?)?, src)?;
        let point = call.start_position();
        let col = src[call.start_byte() - point.column..call.start_byte()]
            .encode_utf16()
            .count() as u32;
        let mut refs = f.references.iter().filter(|r| {
            r.reference_kind == "imports"
                && r.reference_name == module
                && r.line == point.row as u32 + 1
                && r.column == col
        });
        let r = refs.next()?;
        if refs.next().is_some() {
            return None;
        }
        // f.references is the canonical, unshadowed source syntax. Never
        // substitute text from elsewhere or look up a globally unique basename.
        Some(Site {
            source: f.path.clone(),
            from: r.from_node_id.clone(),
            base: base.into(),
            module: module.into(),
            line: r.line,
            column: r.column,
        })
    }
    pub fn finish(
        self,
        root: &Path,
        dir: &Dir,
        files: &[GraphFile],
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        if self.0.is_empty() {
            return out;
        }
        let Some(root) = bound_root(root, dir) else {
            return out;
        };
        let files: BTreeMap<_, _> = files
            .iter()
            .filter(|f| f.language == "lua")
            .map(|f| (f.path.as_str(), f))
            .collect();
        for site in self.0 {
            let Some(target) = target_key(&root, &site.base, &site.module) else {
                continue;
            };
            if covered.contains(site.source.as_str())
                || covered.contains(target.as_str())
                || target == site.source
            {
                continue;
            }
            let Some(file) = files.get(target.as_str()) else {
                continue;
            };
            let mut ids = file.nodes.iter().filter(|n| n.kind == "file");
            let Some(node) = ids.next() else { continue };
            if ids.next().is_some() {
                continue;
            }
            out.entry(site.source).or_default().push(Edge{source:site.from,target:node.id.clone(),kind:"imports".into(),line:Some(site.line),column:Some(site.column),
                provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"lua-explicit-checkout-search-pattern","runtimeVerified":false})});
        }
        out
    }
}
/// Consult only the user-supplied checkout path, never a path from Lua.
fn bound_root(root: &Path, held: &Dir) -> Option<PathBuf> {
    let canon = root.canonicalize().ok()?;
    let named = Dir::open_ambient_dir(&canon, ambient_authority())
        .ok()?
        .into_std_file();
    let pinned = held.try_clone().ok()?.into_std_file();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let (a, b) = (named.metadata().ok()?, pinned.metadata().ok()?);
        if a.dev() != b.dev() || a.ino() != b.ino() {
            return None;
        }
    }
    #[cfg(windows)]
    {
        let (a, b) = (
            winapi_util::file::information(&named).ok()?,
            winapi_util::file::information(&pinned).ok()?,
        );
        if a.volume_serial_number() != b.volume_serial_number() || a.file_index() != b.file_index()
        {
            return None;
        }
        // Canonical Windows paths may use the verbatim disk prefix. Plain drive
        // names are equivalent for this validated ASCII child path; UNC abstains.
        if let Some(s) = canon.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
            if s.as_bytes().get(1) == Some(&b':') {
                return Some(PathBuf::from(s));
            }
            return None;
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (named, pinned);
        return None;
    }
    Some(canon)
}
fn target_key(root: &Path, base: &str, module: &str) -> Option<String> {
    // Exact components only; do not normalize unmatched traversal, symlinks,
    // percent encodings, aliases, alternative module suffixes or search order.
    if !Path::new(base).is_absolute()
        || base.split('/').any(|p| matches!(p, "." | ".."))
        || base.contains([';', '?', '\\'])
    {
        return None;
    }
    let rel = Path::new(base).strip_prefix(root).ok()?;
    let safe = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    };
    if !rel.iter().all(|p| p.to_str().is_some_and(safe)) || !module.split('.').all(safe) {
        return None;
    }
    let m = format!("{}.lua", module.replace('.', "/"));
    Some(rel.join(m).to_str()?.replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_admitted_both_endpoints_and_pinned_directory_are_required() {
        let w = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let root = w.path().canonicalize().unwrap();
        let held = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        let base = bound_root(&root, &held)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = format!("package.path = \"{base}/?.lua\"\nrequire('codec')\n");
        let src = cg_extract::extract("entry.lua", &text, "lua").unwrap();
        let target = cg_extract::extract("codec.lua", "return {}", "lua").unwrap();
        let lookup = |f: &GraphFile, parts: &[GraphFile], covered: BTreeSet<&str>, root: &Path| {
            let mut found = Layouts::default();
            found.scan(f, &text);
            found.finish(root, &held, parts, &covered).len()
        };
        let both = [src.clone(), target.clone()];
        assert_eq!(lookup(&src, &both, BTreeSet::new(), &root), 1);
        assert_eq!(lookup(&src, &both, BTreeSet::from(["entry.lua"]), &root), 0);
        assert_eq!(lookup(&src, &both, BTreeSet::from(["codec.lua"]), &root), 0);
        assert_eq!(lookup(&src, &both, BTreeSet::new(), other.path()), 0);
        assert_eq!(lookup(&src, &[src.clone()], BTreeSet::new(), &root), 0);
        let mut dup = src.clone();
        let r = dup
            .references
            .iter()
            .find(|r| r.reference_kind == "imports")
            .unwrap()
            .clone();
        dup.references.push(r);
        assert_eq!(lookup(&dup, &both, BTreeSet::new(), &root), 0);
        let mut duplicate = target.clone();
        duplicate
            .nodes
            .extend(target.nodes.iter().filter(|n| n.kind == "file").cloned());
        assert_eq!(lookup(&src, &[duplicate], BTreeSet::new(), &root), 0);
    }
    #[test]
    fn exact_checkout_literal_and_no_alternative_search_root() {
        let root = std::env::temp_dir().join("lua-checked-root");
        let base = root.join("lib");
        let portable = base.to_str().unwrap().replace('\\', "/");
        let b = portable.as_str();
        assert_eq!(
            target_key(&root, b, "pkg.codec").as_deref(),
            Some("lib/pkg/codec.lua")
        );
        for bad in ["../outside", "lib", "lib/a;other", "/other/root"] {
            assert!(target_key(&root, bad, "pkg.codec").is_none());
        }
        for suffix in ["/../else", "/./x", "/a?", "/a;b"] {
            assert!(target_key(&root, &format!("{b}{suffix}"), "ok").is_none());
        }
        for name in ["pkg..bad", "pkg/../../escape", "pkg[*]"] {
            assert!(target_key(&root, b, name).is_none());
        }
    }
}
