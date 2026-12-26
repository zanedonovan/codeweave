//! Possible PHP script-directory source target, not a definite import.
//! The process include_path, working directory and runtime target are unknown.
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const KIND: &str = "possible_php_include_source_target";
type Links = BTreeMap<String, Vec<Edge>>;
#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) links: Links,
    #[cfg(unix)]
    witnesses: Vec<unix::Witness>,
}
impl Plan {
    pub(crate) fn recheck(&self, dir: &Dir) -> anyhow::Result<()> {
        #[cfg(unix)]
        unix::recheck(&self.witnesses, dir)?;
        #[cfg(not(unix))]
        let _ = dir;
        Ok(())
    }
}
#[cfg(not(unix))]
pub(crate) fn prepare(_: &Dir, _: &[GraphFile], _: &BTreeSet<&str>) -> Plan {
    Plan::default()
}

#[cfg(unix)]
pub(crate) use unix::prepare;

#[cfg(unix)]
mod unix {
    use super::*;
    use crate::factory_sites::{children, exact_one, text, tree};
    use cap_std::fs::{MetadataExt, OpenOptions, OpenOptionsExt};
    use std::io::{ErrorKind, Read};
    use tree_sitter::Node;
    const MAX_TEXT: usize = 256 * 1024;
    const MAX_ENTRIES: usize = 65_536;
    const MAX_DIRECTORY: usize = 4096;
    type Stamp = (u64, u64, u64, u64, i64, i64, i64, i64);

    fn path(p: &str, max: usize, parts: usize) -> bool {
        p.len() <= max
            && p.ends_with(".php")
            && p.split('/').count() <= parts
            && p.split('/').all(|c| {
                !c.is_empty()
                    && !c.starts_with('.')
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
            })
    }
    fn direct_literal<'s>(inc: Node<'_>, src: &'s str) -> Option<&'s str> {
        if !matches!(
            inc.kind(),
            "include_expression"
                | "include_once_expression"
                | "require_expression"
                | "require_once_expression"
        ) {
            return None;
        }
        let mut arg = exact_one(children(inc))?;
        if arg.kind() == "parenthesized_expression" {
            arg = exact_one(children(arg))?;
        }
        if !matches!(arg.kind(), "string" | "encapsed_string") {
            return None;
        }
        let content = exact_one(children(arg)).filter(|n| n.kind() == "string_content")?;
        let token = text(arg, src);
        let tail = text(content, src);
        let first = token.as_bytes().first()?;
        if !matches!(*first, b'\'' | b'"')
            || token.as_bytes().last() != Some(first)
            || token.len() != tail.len() + 2
            || token.get(1..token.len() - 1) != Some(tail)
            || !path(tail, 512, 8)
        {
            return None;
        }
        Some(tail)
    }
    fn owner(f: &GraphFile) -> Option<&cg_core::Node> {
        if f.language != "php" || !f.diagnostics.is_empty() || !path(&f.path, 1024, 16) {
            return None;
        }
        let n = exact_one(
            f.nodes
                .iter()
                .filter(|n| n.kind == "file" && n.language == "php" && n.file_path == f.path),
        )?;
        (f.nodes.iter().filter(|x| x.id == n.id).count() == 1 && n.scip_symbol.is_none())
            .then_some(n)
    }
    fn sites(f: &GraphFile, src: &str) -> Option<Vec<(String, u32, u32)>> {
        let own = owner(f)?;
        if f.references.len() > 1024 {
            return None;
        }
        let parsed = tree("php", src)?;
        let root = parsed.root_node();
        // Direct known include environment mutators anywhere in this source
        // are sufficient to abstain. Unknown runtime state remains unverified.
        let mut stack = vec![root];
        let mut visited = 0;
        while let Some(n) = stack.pop() {
            visited += 1;
            if visited > 16384 {
                return None;
            }
            if n.kind() == "function_call_expression" {
                let name = n
                    .child_by_field_name("function")
                    .or_else(|| children(n).next())
                    .map(|x| text(x, src))
                    .unwrap_or("");
                if [
                    "set_include_path",
                    "restore_include_path",
                    "chdir",
                    "ini_set",
                ]
                .iter()
                .any(|v| name.trim_start_matches('\\').eq_ignore_ascii_case(v))
                {
                    return None;
                }
            }
            if n.named_child_count() > 16384usize.saturating_sub(visited + stack.len()) {
                return None;
            }
            stack.extend(children(n));
        }
        let raw_pos: BTreeMap<_, _> =
            crate::lexical::reference_positions(src, f.references.iter().enumerate())
                .into_iter()
                .collect();
        let mut out = Vec::new();
        for stmt in children(root).filter(|n| n.kind() == "expression_statement") {
            let Some(inc) = exact_one(children(stmt)) else {
                continue;
            };
            let Some(tail) = direct_literal(inc, src) else {
                continue;
            };
            let Some(r) = exact_one(
                f.references
                    .iter()
                    .enumerate()
                    .filter(|(i, r)| {
                        r.from_node_id == own.id
                            && r.reference_kind == "imports"
                            && r.reference_name == tail
                            && r.scip_symbol.is_none()
                            && r.candidates.is_empty()
                            && r.source_file_path.as_ref().is_none_or(|p| p == &f.path)
                            && raw_pos.get(i) == Some(&inc.start_byte())
                    })
                    .map(|(_, r)| r),
            ) else {
                continue;
            };
            if f.references
                .iter()
                .filter(|x| {
                    x.from_node_id == r.from_node_id && x.line == r.line && x.column == r.column
                })
                .count()
                != 1
            {
                continue;
            }
            out.push((tail.to_owned(), r.line, r.column));
            if out.len() > 32 {
                return None;
            }
        }
        Some(out)
    }
    fn stamp(m: &cap_std::fs::Metadata) -> Stamp {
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
    // Keep every ancestor descriptor and exact named link until validation.
    // The final leaf can be proven absent at an intermediate component; an
    // omitted competitor is never opened for content.
    struct Parent {
        dir: Dir,
        stamp: Stamp,
        part: String,
        child: Stamp,
    }
    struct HeldPath {
        chain: Vec<Parent>,
        parent: Dir,
        parent_stamp: Stamp,
        leaf: String,
        observed: Option<Stamp>,
    }
    impl HeldPath {
        fn valid(&self) -> Option<()> {
            for (i, p) in self.chain.iter().enumerate() {
                let child = self.chain.get(i + 1).map_or(&self.parent, |next| &next.dir);
                let named = p.dir.symlink_metadata(&p.part).ok()?;
                if !named.is_dir()
                    || stamp(&named) != p.child
                    || stamp(&p.dir.dir_metadata().ok()?) != p.stamp
                    || stamp(&child.dir_metadata().ok()?) != p.child
                {
                    return None;
                }
            }
            if stamp(&self.parent.dir_metadata().ok()?) != self.parent_stamp {
                return None;
            }
            let leaf = self.parent.symlink_metadata(&self.leaf);
            match self.observed {
                Some(expected) => {
                    let actual = leaf.ok()?;
                    if !actual.is_file() || stamp(&actual) != expected {
                        return None;
                    }
                }
                None => {
                    if !leaf.err().is_some_and(|e| e.kind() == ErrorKind::NotFound) {
                        return None;
                    }
                }
            }
            if stamp(&self.parent.dir_metadata().ok()?) != self.parent_stamp {
                return None;
            }
            // Recheck every held parent after inspecting the leaf, not just
            // the deepest detached directory.
            for p in &self.chain {
                if stamp(&p.dir.dir_metadata().ok()?) != p.stamp {
                    return None;
                }
            }
            Some(())
        }
        fn open_checked(&self, expected: Stamp) -> Option<cap_std::fs::File> {
            if self.observed != Some(expected) {
                return None;
            }
            self.valid()?;
            let mut opts = OpenOptions::new();
            opts.read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
            let f = self.parent.open_with(&self.leaf, &opts).ok()?;
            let m = f.metadata().ok()?;
            if !m.is_file() || stamp(&m) != expected {
                return None;
            }
            self.valid()?;
            Some(f)
        }
        fn read(&self, expected: Stamp, hash: &str) -> Option<String> {
            // Validate fstat against the admitted observed identity BEFORE any
            // read, then bound and verify actual bytes from that same handle.
            let mut f = self.open_checked(expected)?;
            let mut bytes = Vec::new();
            (&mut f)
                .take((MAX_TEXT + 1) as u64)
                .read_to_end(&mut bytes)
                .ok()?;
            if bytes.len() > MAX_TEXT
                || bytes.len() as u64 != expected.3
                || stamp(&f.metadata().ok()?) != expected
            {
                return None;
            }
            self.valid()?;
            let s = String::from_utf8(bytes).ok()?;
            (crate::changes::digest(&s) == hash).then_some(s)
        }
    }
    fn hold(dir: &Dir, p: &str, budget: &mut usize) -> Option<HeldPath> {
        let root_dev = dir.dir_metadata().ok()?.dev();
        let mut held = dir.try_clone().ok()?;
        let mut chain: Vec<Parent> = Vec::new();
        let mut pieces = p.split('/').peekable();
        while let Some(part) = pieces.next() {
            let before = stamp(&held.dir_metadata().ok()?);
            if chain.last().is_some_and(|p| p.child != before) {
                return None;
            }
            let mut found = 0;
            let mut exact = false;
            let mut count = 0;
            for entry in held.entries().ok()? {
                *budget = budget.checked_sub(1)?;
                count += 1;
                if count > MAX_DIRECTORY {
                    return None;
                }
                let name = entry.ok()?.file_name().into_string().ok()?;
                if name.eq_ignore_ascii_case(part) {
                    found += 1;
                    exact |= name == part;
                }
            }
            if stamp(&held.dir_metadata().ok()?) != before {
                return None;
            }
            if found == 0 {
                let proof = HeldPath {
                    chain,
                    parent: held,
                    parent_stamp: before,
                    leaf: part.into(),
                    observed: None,
                };
                proof.valid()?;
                return Some(proof);
            }
            if found != 1 || !exact {
                return None;
            }
            let observed = held.symlink_metadata(part).ok()?;
            if observed.dev() != root_dev {
                return None;
            }
            let key = stamp(&observed);
            if pieces.peek().is_none() {
                if !observed.is_file() || observed.nlink() != 1 || observed.len() > MAX_TEXT as u64
                {
                    return None;
                }
                let proof = HeldPath {
                    chain,
                    parent: held,
                    parent_stamp: before,
                    leaf: part.into(),
                    observed: Some(key),
                };
                proof.valid()?;
                return Some(proof);
            }
            if !observed.is_dir() {
                return None;
            }
            let mut opts = OpenOptions::new();
            opts.read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_NONBLOCK);
            let child = held.open_with(part, &opts).ok()?;
            if stamp(&child.metadata().ok()?) != key
                || stamp(&held.symlink_metadata(part).ok()?) != key
                || stamp(&held.dir_metadata().ok()?) != before
            {
                return None;
            }
            chain.push(Parent {
                dir: held,
                stamp: before,
                part: part.into(),
                child: key,
            });
            held = Dir::from_std_file(child.into_std());
        }
        None
    }
    fn observe(dir: &Dir, p: &str, budget: &mut usize) -> Option<Option<Stamp>> {
        Some(hold(dir, p, budget)?.observed)
    }
    #[derive(Clone)]
    struct Evidence {
        path: String,
        hash: String,
        stamp: Stamp,
    }
    fn source(
        path: &str,
        hash: &str,
        expected: Option<Stamp>,
        dir: &Dir,
        budget: &mut usize,
    ) -> Option<(Evidence, String)> {
        let held = hold(dir, path, budget)?;
        let before = held.observed?;
        if expected.is_some_and(|key| key != before) {
            return None;
        }
        let body = held.read(before, hash)?;
        Some((
            Evidence {
                path: path.to_owned(),
                hash: hash.to_owned(),
                stamp: before,
            },
            body,
        ))
    }
    pub(super) struct Witness {
        caller: Evidence,
        target: Evidence,
        alternative: Option<String>,
    }
    fn absent(dir: &Dir, alternative: Option<&str>, budget: &mut usize) -> bool {
        alternative.is_none_or(|p| observe(dir, p, budget) == Some(None))
    }

    pub(crate) fn prepare(dir: &Dir, files: &[GraphFile], covered: &BTreeSet<&str>) -> Plan {
        let php: Vec<_> = files
            .iter()
            .filter(|f| f.language == "php")
            .take(4097)
            .collect();
        if php.len() > 4096 {
            return Plan::default();
        }
        let mut paths = BTreeMap::new();
        let mut ids = BTreeMap::<&str, usize>::new();
        for f in php {
            if paths.insert(f.path.as_str(), f).is_some() {
                return Plan::default();
            }
            if let Some(n) = owner(f) {
                ids.insert(&n.id, 0);
            }
        }
        for f in files {
            for n in &f.nodes {
                if let Some(count) = ids.get_mut(n.id.as_str()) {
                    *count += 1;
                }
            }
        }
        let mut plan = Plan::default();
        let mut budget = MAX_ENTRIES;
        let mut candidates = 0usize;
        for f in paths.values().copied() {
            if covered.contains(f.path.as_str())
                || !f
                    .references
                    .iter()
                    .any(|r| r.reference_kind == "imports" && path(&r.reference_name, 512, 8))
            {
                continue;
            }
            let Some(src_owner) = owner(f).filter(|o| ids.get(o.id.as_str()) == Some(&1)) else {
                continue;
            };
            candidates += 1;
            if candidates > 64 {
                return Plan::default();
            }
            let Some((caller, body)) = source(&f.path, &f.content_hash, None, dir, &mut budget)
            else {
                continue;
            };
            let Some(sites) = sites(f, &body) else {
                continue;
            };
            for (tail, line, col) in sites {
                let dest = f
                    .path
                    .rsplit_once('/')
                    .map_or_else(|| tail.clone(), |(parent, _)| format!("{parent}/{tail}"));
                if !path(&dest, 1024, 16) || dest == f.path || covered.contains(dest.as_str()) {
                    continue;
                }
                let Some(target) = paths.get(dest.as_str()).copied() else {
                    continue;
                };
                let Some(dst_owner) = owner(target).filter(|o| ids.get(o.id.as_str()) == Some(&1))
                else {
                    continue;
                };
                if dst_owner.id == src_owner.id {
                    continue;
                }
                let alternative = (dest != tail).then_some(tail);
                if !absent(dir, alternative.as_deref(), &mut budget) {
                    continue;
                }
                let Some((target_evidence, _)) =
                    source(&dest, &target.content_hash, None, dir, &mut budget)
                else {
                    continue;
                };
                if !absent(dir, alternative.as_deref(), &mut budget) {
                    continue;
                }
                plan.links.entry(f.path.clone()).or_default().push(Edge{source:src_owner.id.clone(),target:dst_owner.id.clone(),kind:KIND.into(),line:Some(line),column:Some(col),provenance:"heuristic".into(),metadata:serde_json::json!({"basis":"php-script-dir-fallback-candidate","runtimeVerified":false,"includePathVerified":false})});
                plan.witnesses.push(Witness {
                    caller: caller.clone(),
                    target: target_evidence,
                    alternative,
                });
                if plan.witnesses.len() > 128 {
                    return Plan::default();
                }
            }
        }
        if budget == 0 {
            return Plan::default();
        }
        plan
    }
    pub(super) fn recheck(witnesses: &[Witness], dir: &Dir) -> anyhow::Result<()> {
        let mut budget = MAX_ENTRIES;
        for w in witnesses {
            for e in [&w.caller, &w.target] {
                anyhow::ensure!(
                    source(&e.path, &e.hash, Some(e.stamp), dir, &mut budget)
                        .is_some_and(|(proof, _)| proof.stamp == e.stamp),
                    "PHP fallback source evidence changed before publication; retry"
                );
            }
            anyhow::ensure!(
                absent(dir, w.alternative.as_deref(), &mut budget),
                "PHP fallback competitor changed before publication; retry"
            );
        }
        anyhow::ensure!(
            budget > 0,
            "PHP fallback evidence recheck exceeded budget; retry"
        );
        Ok(())
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn held_ancestor_and_leaf_replacements_refuse_before_content_read() {
            let t = tempfile::tempdir().unwrap();
            let root = t.path();
            std::fs::create_dir_all(root.join("a/b")).unwrap();
            std::fs::write(root.join("a/b/source.php"), "<?php echo 1;").unwrap();
            let dir = Dir::open_ambient_dir(root, cap_std::ambient_authority()).unwrap();
            let mut budget = MAX_ENTRIES;
            let file = hold(&dir, "a/b/source.php", &mut budget).unwrap();
            let key = file.observed.unwrap();
            let absent = hold(&dir, "a/b/other.php", &mut budget).unwrap();
            assert!(absent.observed.is_none());
            assert!(file.open_checked(key).is_some());
            assert!(absent.valid().is_some());
            std::fs::rename(root.join("a/b/source.php"), root.join("a/b/old.php")).unwrap();
            std::fs::write(root.join("a/b/source.php"), "<?php echo 2;").unwrap();
            assert!(file.open_checked(key).is_none());
            assert!(file
                .read(key, &crate::changes::digest("<?php echo 1;"))
                .is_none());
            let replacement = hold(&dir, "a/b/source.php", &mut budget).unwrap();
            let replacement_key = replacement.observed.unwrap();
            assert!(replacement.open_checked(replacement_key).is_some());
            let absent = hold(&dir, "a/b/other.php", &mut budget).unwrap();
            std::fs::rename(root.join("a"), root.join("detached")).unwrap();
            std::fs::create_dir_all(root.join("a/b")).unwrap();
            std::fs::write(root.join("a/b/other.php"), "<?php echo 3;").unwrap();
            assert!(absent.valid().is_none());
            assert!(replacement.open_checked(replacement_key).is_none());
            assert!(!absent_path(&dir, "a/b/other.php", &mut budget));
        }
        fn absent_path(dir: &Dir, path: &str, budget: &mut usize) -> bool {
            observe(dir, path, budget) == Some(None)
        }
    }
}
