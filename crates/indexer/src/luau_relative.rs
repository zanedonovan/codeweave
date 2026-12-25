//! Possible standalone Luau relative source navigation. No module execution,
//! Roblox instance inference, alias expansion or directory-package lookup.
use crate::corpus::held_names::{self, Kind, Observation};
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(target_os = "linux")]
fn ident(s: &str) -> bool {
    let mut bytes = s.bytes();
    s.len() <= 64
        && !s.eq_ignore_ascii_case("init")
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
#[cfg(target_os = "linux")]
fn module_stem(path: &str) -> bool {
    path.len() <= 512 && path.split('/').count() <= 8 && path.split('/').all(ident)
}
#[cfg(target_os = "linux")]
pub(crate) fn source_path(path: &str) -> bool {
    path.len() <= 512 && path.strip_suffix(".luau").is_some_and(module_stem)
}
#[derive(Default)]
pub(crate) struct Prepared {
    pub(crate) links: BTreeMap<String, Vec<Edge>>,
    stamps: Vec<(String, Kind, Observation)>,
}
impl Prepared {
    pub(crate) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.stamps
                .iter()
                .all(|(path, kind, before)| held_names::observe(dir, path, *kind) == *before),
            "Luau relative module authority changed before publication; retry"
        );
        Ok(())
    }
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn prepare(_: &Dir, _: &[GraphFile], _: &BTreeSet<&str>) -> Prepared {
    Prepared::default()
}
#[cfg(target_os = "linux")]
pub(crate) fn prepare(dir: &Dir, files: &[GraphFile], covered: &BTreeSet<&str>) -> Prepared {
    linux::prepare(dir, files, covered)
}
#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use serde_json::json;
    use tree_sitter::{Node, Parser};
    const MAX_TEXT: u64 = 256 * 1024;
    const MAX_SITES: usize = 32;
    const MAX_NAMES: usize = 256;
    fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
        (0..n.named_child_count())
            .filter_map(move |i| n.named_child(i))
            .filter(|n| !n.is_extra() && n.kind() != "empty_statement")
    }
    fn one(n: Node<'_>) -> Option<Node<'_>> {
        let mut c = kids(n);
        let first = c.next()?;
        c.next().is_none().then_some(first)
    }
    fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
        &s[n.byte_range()]
    }
    fn local_call<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(Node<'t>, Option<&'s str>)> {
        if n.kind() == "function_call" {
            return Some((n, None));
        }
        if n.kind() != "variable_declaration" {
            return None;
        }
        let a = one(n)?;
        if a.kind() != "assignment_statement" {
            return None;
        }
        let mut c = kids(a);
        let lhs = c.next()?;
        let rhs = c.next()?;
        if c.next().is_some() || lhs.kind() != "variable_list" || rhs.kind() != "expression_list" {
            return None;
        }
        let v = one(lhs)?;
        let call = one(rhs)?;
        (v.kind() == "identifier"
            && ident(text(v, s))
            && text(v, s) != "require"
            && call.kind() == "function_call")
            .then_some((call, Some(text(v, s))))
    }
    fn literal_module<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
        if n.kind() != "string" {
            return None;
        }
        let child = one(n)?;
        if child.kind() != "string_content" {
            return None;
        }
        let raw = text(n, s);
        let value = text(child, s);
        if !['\'', '"']
            .into_iter()
            .any(|q| raw.strip_prefix(q).and_then(|v| v.strip_suffix(q)) == Some(value))
        {
            return None;
        }
        let stem = value.strip_prefix("./")?;
        module_stem(stem).then_some(value)
    }
    fn site<'s>(f: &GraphFile, src: &'s str) -> Option<(&'s str, u32, u32)> {
        let mut parser = Parser::new();
        parser.set_language(&cg_kernel::grammar_for("luau")?).ok()?;
        let tree = parser.parse(src, None)?;
        let root = tree.root_node();
        if root.has_error() {
            return None;
        }
        let mut top = kids(root);
        let (call, local) = local_call(top.next()?, src)?;
        if let Some(ret) = top.next() {
            if ret.kind() != "return_statement" {
                return None;
            }
            let list = one(ret)?;
            let v = one(list)?;
            if list.kind() != "expression_list"
                || v.kind() != "identifier"
                || Some(text(v, src)) != local
            {
                return None;
            }
        }
        if top.next().is_some() {
            return None;
        }
        let callee = call.child_by_field_name("name")?;
        if callee.kind() != "identifier" || text(callee, src) != "require" {
            return None;
        }
        let name = literal_module(one(call.child_by_field_name("arguments")?)?, src)?;
        let pt = call.start_position();
        let line = pt.row as u32 + 1;
        let start = call.start_byte();
        let col = src
            .get(start.checked_sub(pt.column)?..start)?
            .encode_utf16()
            .count() as u32;
        let mut nodes = f.nodes.iter().filter(|n| n.kind == "file");
        let owner = nodes.next()?;
        if nodes.next().is_some() || owner.file_path != f.path {
            return None;
        }
        let mut refs = f.references.iter().filter(|r| {
            r.reference_kind == "imports"
                && r.reference_name == name
                && r.line == line
                && r.column == col
        });
        let r = refs.next()?;
        if refs.next().is_some()
            || r.from_node_id != owner.id
            || !r.candidates.is_empty()
            || r.scip_symbol.is_some()
            || r.source_file_path.as_deref().is_some_and(|p| p != f.path)
        {
            return None;
        }
        let mut imports = f.nodes.iter().filter(|n| {
            n.kind == "import" && n.name == name && n.start_line == line && n.start_column == col
        });
        let imp = imports.next()?;
        if imports.next().is_some()
            || imp.file_path != f.path
            || !f
                .edges
                .iter()
                .filter(|e| e.kind == "contains" && e.target == imp.id)
                .map(|e| e.source.as_str())
                .eq([owner.id.as_str()])
        {
            return None;
        }
        Some((name, line, col))
    }
    fn read(dir: &Dir, f: &GraphFile) -> Option<(String, Observation)> {
        if !f.diagnostics.is_empty() {
            return None;
        }
        let (bytes, stamp) = held_names::read_luau(dir, &f.path, MAX_TEXT)?;
        let s = crate::changes::accepted_text(bytes)?;
        (crate::changes::digest(&s) == f.content_hash).then_some((s, stamp))
    }
    fn unique_name(names: &[String], name: &str) -> bool {
        names
            .iter()
            .filter(|n| n.eq_ignore_ascii_case(name))
            .map(String::as_str)
            .eq([name])
    }
    fn marker(n: &str) -> bool {
        let n = n.to_ascii_lowercase();
        n == ".luaurc" || n == ".luauconfig" || n == "rojo.json" || n.ends_with(".project.json")
    }
    fn append_part(scope: &mut String, part: &str) {
        if !scope.is_empty() {
            scope.push('/');
        }
        scope.push_str(part);
    }
    fn has_name(names: &[String], name: &str) -> bool {
        names.iter().any(|n| n.eq_ignore_ascii_case(name))
    }
    fn names_for_parent(
        dir: &Dir,
        parent: &str,
        importer: &str,
        module: &str,
    ) -> Option<Vec<(String, Kind, Observation)>> {
        let mut stamps = Vec::new();
        let mut scope = String::new();
        let mut parents = parent.split('/').filter(|p| !p.is_empty());
        let mut modules = module.split('/').peekable();
        let mut checked_importer = false;
        loop {
            let (names, stamp) = held_names::directory_names(dir, &scope, MAX_NAMES)?;
            if names.iter().any(|n| marker(n)) {
                return None;
            }
            stamps.push((scope.clone(), Kind::Directory, stamp));
            if let Some(part) = parents.next() {
                if !unique_name(&names, part) {
                    return None;
                }
                append_part(&mut scope, part);
                continue;
            }
            if !checked_importer {
                if !unique_name(&names, importer) {
                    return None;
                }
                checked_importer = true;
            }
            let part = modules.next()?;
            let luau = format!("{part}.luau");
            let lua = format!("{part}.lua");
            if modules.peek().is_some() {
                // A component must denote one exact directory, not an
                // alternate same-stem file or case-insensitive spelling.
                if !unique_name(&names, part) || has_name(&names, &luau) || has_name(&names, &lua) {
                    return None;
                }
                append_part(&mut scope, part);
            } else {
                if !unique_name(&names, &luau) || has_name(&names, part) || has_name(&names, &lua) {
                    return None;
                }
                return Some(stamps);
            }
        }
    }
    pub(super) fn prepare(dir: &Dir, files: &[GraphFile], covered: &BTreeSet<&str>) -> Prepared {
        let mut admitted = BTreeMap::new();
        for f in files
            .iter()
            .filter(|f| f.language == "luau" && source_path(&f.path))
        {
            if admitted.insert(f.path.as_str(), f).is_some() {
                return Prepared::default();
            }
        }
        let inputs = admitted
            .values()
            .filter(|f| {
                !covered.contains(f.path.as_str())
                    && f.references.iter().any(|r| {
                        r.reference_kind == "imports"
                            && r.reference_name.strip_prefix("./").is_some_and(module_stem)
                    })
            })
            .take(MAX_SITES + 1)
            .collect::<Vec<_>>();
        if inputs.len() > MAX_SITES {
            return Prepared::default();
        }
        let mut prepared = Prepared::default();
        for source in inputs {
            let Some((src, source_stamp)) = read(dir, source) else {
                continue;
            };
            let Some((path, line, column)) = site(source, &src) else {
                continue;
            };
            let Some(module) = path.strip_prefix("./") else {
                continue;
            };
            let (parent, leaf) = source
                .path
                .rsplit_once('/')
                .unwrap_or(("", source.path.as_str()));
            let target_path = if parent.is_empty() {
                format!("{module}.luau")
            } else {
                format!("{parent}/{module}.luau")
            };
            if target_path == source.path || covered.contains(target_path.as_str()) {
                continue;
            }
            let Some(target) = admitted.get(target_path.as_str()) else {
                continue;
            };
            let Some(mut stamps) = names_for_parent(dir, parent, leaf, module) else {
                continue;
            };
            let Some((_, target_stamp)) = read(dir, target) else {
                continue;
            };
            stamps.push((source.path.clone(), Kind::LuauSource, source_stamp));
            stamps.push((target.path.clone(), Kind::LuauSource, target_stamp));
            if !stamps
                .iter()
                .all(|(p, k, stamp)| held_names::observe(dir, p, *k) == *stamp)
            {
                continue;
            }
            let mut ids = target.nodes.iter().filter(|n| n.kind == "file");
            let Some(dst) = ids.next() else { continue };
            if ids.next().is_some() || dst.file_path != target.path {
                continue;
            }
            let Some(owner) = source.nodes.iter().find(|n| n.kind == "file") else {
                continue;
            };
            prepared.links.entry(source.path.clone()).or_default().push(Edge{source:owner.id.clone(),target:dst.id.clone(),kind:"possible_module_source_target".into(),line:Some(line),column:Some(column),provenance:"heuristic".into(),metadata:json!({"basis":"luau-relative-source-module","runtimeVerified":false})});
            prepared.stamps.extend(stamps);
        }
        prepared
    }
}
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::fs;
    #[test]
    fn luau_relative_held_recheck_detects_metadata_and_source_change() {
        let t = tempfile::tempdir().unwrap();
        let src = "local helper = require(\"./helper\")\nreturn helper\n";
        let tgt = "return {}\n";
        let mut files = vec![];
        for (p, s) in [("Entry.luau", src), ("helper.luau", tgt)] {
            fs::write(t.path().join(p), s).unwrap();
            let mut f = cg_extract::extract(p, s, "luau").unwrap();
            f.content_hash = crate::changes::digest(s);
            files.push(f);
        }
        let dir = Dir::open_ambient_dir(t.path(), ambient_authority()).unwrap();
        let proof = prepare(&dir, &files, &BTreeSet::new());
        assert_eq!(proof.links.len(), 1);
        assert!(proof.recheck(&dir).is_ok());
        fs::write(t.path().join("helper.lua"), tgt).unwrap();
        assert!(proof.recheck(&dir).is_err());
        assert!(prepare(&dir, &files, &BTreeSet::new()).links.is_empty());
        fs::remove_file(t.path().join("helper.lua")).unwrap();
        let proof = prepare(&dir, &files, &BTreeSet::new());
        assert_eq!(proof.links.len(), 1);
        fs::write(t.path().join("helper.luau"), "return 123\n").unwrap();
        assert!(proof.recheck(&dir).is_err());
        assert!(prepare(&dir, &files, &BTreeSet::new()).links.is_empty());
    }
    #[test]
    fn luau_nested_held_recheck_detects_descendant_marker() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("Util")).unwrap();
        let src = "local helper = require(\"./Util/helper\")\nreturn helper\n";
        let tgt = "return {}\n";
        let mut files = vec![];
        for (p, s) in [("Entry.luau", src), ("Util/helper.luau", tgt)] {
            fs::write(t.path().join(p), s).unwrap();
            let mut f = cg_extract::extract(p, s, "luau").unwrap();
            f.content_hash = crate::changes::digest(s);
            files.push(f);
        }
        let dir = Dir::open_ambient_dir(t.path(), ambient_authority()).unwrap();
        let proof = prepare(&dir, &files, &BTreeSet::new());
        assert_eq!(proof.links.len(), 1);
        assert!(proof.recheck(&dir).is_ok());
        fs::write(t.path().join("Util/.luaurc"), "{}").unwrap();
        assert!(proof.recheck(&dir).is_err());
        assert!(prepare(&dir, &files, &BTreeSet::new()).links.is_empty());
    }
}
