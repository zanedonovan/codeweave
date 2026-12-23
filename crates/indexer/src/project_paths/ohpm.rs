//! Strict data-only subset of the OHPM manifest. Package names never become
//! global lookup keys: the nearest checked consumer manifest owns each path.
use super::joined;
use cap_std::fs::Dir;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

const MAX_MANIFEST: u64 = 128 * 1024;
const MAX_DIRS: usize = 4096;
const MAX_TOTAL: usize = 4 * 1024 * 1024;
const MAX_DEPENDENCIES: usize = 256;
const MAX_DEPTH: usize = 24;
const MAX_VALUES: usize = 8192;

fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn spelling<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    let v = s.get(n.byte_range())?;
    if n.kind() == "string" {
        let q = v.as_bytes().first()?;
        if !matches!(q, b'\'' | b'"') || v.as_bytes().last() != Some(q) || v.len() < 2 {
            return None;
        }
        let inner = v.get(1..v.len() - 1)?;
        (!inner.contains(['\\', '\0', '\n', '\r']) && !inner.chars().any(char::is_control))
            .then_some(inner)
    } else if n.kind() == "property_identifier" {
        (!v.contains('\\')).then_some(v)
    } else {
        None
    }
}
fn value(n: Node<'_>, s: &str, depth: usize, remaining: &mut usize) -> Option<Value> {
    if depth > MAX_DEPTH || *remaining == 0 {
        return None;
    }
    *remaining -= 1;
    match n.kind() {
        "object" => {
            let mut fields = Map::new();
            for c in children(n) {
                if c.kind() != "pair" {
                    return None;
                }
                let key = spelling(c.child_by_field_name("key")?, s)?;
                let sub = value(c.child_by_field_name("value")?, s, depth + 1, remaining)?;
                if fields.insert(key.into(), sub).is_some() {
                    return None;
                }
            }
            Some(Value::Object(fields))
        }
        "array" => {
            // JSON5 accepts one trailing comma, not JS array elisions.
            let mut wants_value = true;
            let mut values = Vec::new();
            for c in (0..n.child_count())
                .filter_map(|i| n.child(i))
                .filter(|n| !n.is_extra())
            {
                match c.kind() {
                    "[" | "]" => (),
                    "," if !wants_value => wants_value = true,
                    _ if c.is_named() && wants_value => {
                        values.push(value(c, s, depth + 1, remaining)?);
                        wants_value = false;
                    }
                    _ => return None,
                }
            }
            Some(Value::Array(values))
        }
        "string" => Some(Value::String(spelling(n, s)?.into())),
        "number" | "true" | "false" | "null" => serde_json::from_str(s.get(n.byte_range())?).ok(),
        _ => None,
    }
}
fn document(source: &str) -> Option<Value> {
    if source.len() as u64 > MAX_MANIFEST {
        return None;
    }
    // Parse a single literal object, without interpreting JS expressions or
    // accepting source outside that object. The restricted visitor above
    // rejects computed access, templates, spreads, methods and duplicates.
    let text = format!("const __manifest = ({source}\n);");
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for("typescript")?)
        .ok()?;
    let tree = p.parse(&text, None)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let mut top = children(root);
    let stmt = top.next()?;
    if stmt.kind() != "lexical_declaration" || top.next().is_some() {
        return None;
    }
    let mut declarations = children(stmt);
    let d = declarations.next()?;
    if d.kind() != "variable_declarator" || declarations.next().is_some() {
        return None;
    }
    let expr = d.child_by_field_name("value")?;
    let mut sub = children(expr);
    let object = sub.next()?;
    if expr.kind() != "parenthesized_expression"
        || object.kind() != "object"
        || sub.next().is_some()
    {
        return None;
    }
    let mut remaining = MAX_VALUES;
    value(object, &text, 0, &mut remaining)
}

fn name(s: &str) -> bool {
    fn part(s: &str) -> bool {
        !s.is_empty()
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    }
    s.len() <= 128
        && if let Some(scoped) = s.strip_prefix('@') {
            scoped
                .split_once('/')
                .is_some_and(|(a, b)| part(a) && part(b))
        } else {
            part(s)
        }
}
fn path(s: &str, parent: bool) -> bool {
    !s.is_empty()
        && s.len() <= 2048
        && s.split('/').count() <= 64
        && s.split('/').all(|c| {
            (c == "." || parent && c == "..")
                || !c.is_empty()
                    && !c.starts_with('.')
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
}
fn allowed_dir(s: &str) -> bool {
    let mut prefix = std::path::PathBuf::new();
    s.split('/').filter(|p| !p.is_empty()).all(|piece| {
        let allowed = !crate::corpus::hard_scope_dir(&prefix, piece);
        prefix.push(piece);
        allowed
    })
}
#[derive(Default)]
struct Manifest {
    name: String,
    main: Option<String>,
    dependencies: BTreeMap<String, String>,
}
impl Manifest {
    fn parse(bytes: &[u8]) -> Option<Self> {
        let d = document(std::str::from_utf8(bytes).ok()?)?;
        let n = d.get("name")?.as_str().filter(|s| name(s))?.to_owned();
        let main = d
            .get("main")
            .and_then(Value::as_str)
            .filter(|s| path(s, false) && (s.ends_with(".ets") || s.ends_with(".ts")))
            .map(str::to_owned);
        let mut dependencies = BTreeMap::new();
        if let Some(dep) = d.get("dependencies") {
            let dep = dep.as_object()?;
            if dep.len() > MAX_DEPENDENCIES {
                return None;
            }
            for (key, val) in dep {
                if let Some(local) = val
                    .as_str()
                    .and_then(|s| s.strip_prefix("file:"))
                    .filter(|s| path(s, true))
                {
                    if name(key) {
                        dependencies.insert(key.clone(), local.to_owned());
                    }
                }
            }
        }
        Some(Self {
            name: n,
            main,
            dependencies,
        })
    }
}
enum Entry {
    Missing,
    Poisoned,
    Valid(Manifest),
}
#[cfg(unix)]
fn held(root: &Dir, location: &str) -> anyhow::Result<Dir> {
    use rustix::fs::{openat, Mode, OFlags};
    let mut dir = root.try_clone()?;
    for piece in location.split('/').filter(|p| !p.is_empty()) {
        let fd = openat(
            &dir,
            piece,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        dir = Dir::from_std_file(std::fs::File::from(fd));
    }
    Ok(dir)
}
#[cfg(unix)]
fn checked_manifest(root: &Dir, location: &str, budget: &mut usize) -> anyhow::Result<Entry> {
    use crate::corpus::{read_project_leaf, ProjectLeaf};
    use std::os::unix::fs::MetadataExt;
    let dir = held(root, location)?;
    let metadata = dir.try_clone()?.into_std_file().metadata()?;
    if *budget == 0 {
        return Ok(Entry::Poisoned);
    }
    let bytes = read_project_leaf(
        &dir,
        ProjectLeaf::OhPackage,
        MAX_MANIFEST.min(*budget as u64),
        || {},
    )?;
    let live = held(root, location)?.into_std_file().metadata()?;
    anyhow::ensure!(
        (live.dev(), live.ino()) == (metadata.dev(), metadata.ino()),
        "OHPM manifest directory changed"
    );
    let Some(bytes) = bytes else {
        return Ok(Entry::Missing);
    };
    anyhow::ensure!(
        bytes.len() <= *budget,
        "OHPM manifest byte budget exhausted"
    );
    *budget -= bytes.len();
    Ok(Manifest::parse(&bytes)
        .map(Entry::Valid)
        .unwrap_or(Entry::Poisoned))
}
#[cfg(not(unix))]
fn checked_manifest(root: &Dir, at: &str, _: &mut usize) -> anyhow::Result<Entry> {
    // Preserve ordinary projects on platforms not yet equipped with the
    // held directory chain; never read or infer through an OHPM manifest.
    match root.symlink_metadata(Path::new(at).join("oh-package.json5")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Entry::Missing),
        _ => Ok(Entry::Poisoned),
    }
}

#[derive(Default, Serialize)]
pub(super) struct Scope {
    /// Presence with None means nearest authority is malformed or unavailable:
    /// do not fall through to a sibling package or parent manifest.
    owners: BTreeMap<String, Option<String>>,
    entries: BTreeMap<String, BTreeMap<String, String>>,
}
impl Scope {
    pub fn is_empty(&self) -> bool {
        self.owners.is_empty()
    }
    pub fn load(root: &Dir, known: &BTreeSet<String>) -> Self {
        Self::load_bounded(root, known, MAX_DIRS, MAX_TOTAL)
    }
    fn load_bounded(
        root: &Dir,
        known: &BTreeSet<String>,
        max_dirs: usize,
        mut budget: usize,
    ) -> Self {
        let mut out = Self::default();
        let mut manifests = BTreeMap::<String, Entry>::new();
        for file in known {
            for at in Path::new(file).ancestors().skip(1) {
                let Some(at) = at.to_str() else {
                    out.owners.insert(file.clone(), None);
                    break;
                };
                if manifests.len() >= max_dirs && !manifests.contains_key(at) {
                    out.owners.insert(file.clone(), None);
                    break;
                }
                let entry = manifests.entry(at.into()).or_insert_with(|| {
                    checked_manifest(root, at, &mut budget).unwrap_or(Entry::Poisoned)
                });
                match entry {
                    Entry::Missing => continue,
                    Entry::Poisoned => {
                        out.owners.insert(file.clone(), None);
                        break;
                    }
                    Entry::Valid(_) => {
                        out.owners.insert(file.clone(), Some(at.into()));
                        break;
                    }
                }
            }
        }
        for (dir, entry) in &manifests {
            let Entry::Valid(doc) = entry else { continue };
            let mut links = BTreeMap::new();
            for (name, dep) in &doc.dependencies {
                let target = joined(dir, dep);
                let Some(target) = target.filter(|p| allowed_dir(p)) else {
                    continue;
                };
                let Some(Entry::Valid(pkg)) = manifests.get(&target) else {
                    continue;
                };
                if name != &pkg.name || target == *dir {
                    continue;
                }
                let Some(main) = pkg.main.as_deref().and_then(|p| joined(&target, p)) else {
                    continue;
                };
                // Exact admitted file and nearest selected manifest; never
                // assume an unindexed nested package has the same owner.
                if out.owners.get(&main) == Some(&Some(target)) {
                    links.insert(name.clone(), main);
                }
            }
            out.entries.insert(dir.clone(), links);
        }
        out
    }
    /// None means ordinary (non-OHPM) source; Some(None) means a known failure.
    pub fn module(
        &self,
        from: &str,
        spec: &str,
        known: &BTreeSet<String>,
    ) -> Option<Option<String>> {
        let scope = self.owners.get(from)?;
        if spec.starts_with('.') {
            let Some(scope) = scope else { return None }; // lexical relative use is not a bare package claim
            let parent = from.rsplit_once('/').map_or("", |p| p.0);
            let Some(base) = joined(parent, spec) else {
                return Some(None);
            };
            let mut matches = BTreeSet::new();
            for candidate in std::iter::once(base.clone()).chain(
                [".ets", ".ts", ".js"]
                    .into_iter()
                    .map(|ext| format!("{base}{ext}")),
            ) {
                if known.contains(&candidate)
                    && self.owners.get(&candidate) == Some(&Some(scope.clone()))
                {
                    matches.insert(candidate);
                }
            }
            return Some((matches.len() == 1).then(|| matches.pop_first().unwrap()));
        }
        Some(
            scope
                .as_ref()
                .and_then(|s| self.entries.get(s))
                .and_then(|m| m.get(spec))
                .cloned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_only_json5_authority_rejects_duplicate_and_executable_keys() {
        let good = br#"{ // comments
            name: 'data', main: "src/entry.ets",
            dependencies: {'@team/data':'file:../data', remote:"1.2.3",},
            extras: { values: [true,null,4,], enabled: false, },
        }"#;
        let m = Manifest::parse(good).unwrap();
        assert_eq!(m.name, "data");
        assert_eq!(m.main.as_deref(), Some("src/entry.ets"));
        assert_eq!(
            m.dependencies,
            BTreeMap::from([("@team/data".into(), "../data".into())])
        );
        for bad in [
            "{name:'a',name:'b'}",
            "{name:'a',dependencies:{data:'file:../one',data:'file:../two'}}",
            "{name:'a',dependencies:{data:'file:../one'},dependencies:{}}",
            r#"{name:'a',"n\u0061me":"b"}"#,
            "{name:'a', ...other}",
            "{name:'a', ['main']:'Index.ets'}",
            "{name:'a',main:compute()}",
            "{name:'a',get main(){return 'Index.ets'}}",
            "{name:'a',extras:[,true]}",
            "{name:'a'}); extra(); ({}",
            "{name:'a',dependencies: []}",
            "{name:'../scope'}",
            "{name:'a',main:'Index.ets' // incomplete",
        ] {
            assert!(Manifest::parse(bad.as_bytes()).is_none(), "{bad}");
        }
        let m=Manifest::parse(b"{name:'a',main:'../entry.ets',dependencies:{data:'file:/outside',remote:'https://remote',alias:'file:../../inside'}}").unwrap();
        assert!(m.main.is_none());
        assert_eq!(
            m.dependencies,
            BTreeMap::from([("alias".into(), "../../inside".into())])
        );
    }

    #[cfg(unix)]
    #[test]
    fn nearest_manifest_scopes_and_exact_admitted_entries() {
        use cap_std::ambient_authority;
        use std::{fs, os::unix::fs::symlink};
        let d = tempfile::tempdir().unwrap();
        let put = |p: &str, s: &str| {
            let at = d.path().join(p);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, s).unwrap();
        };
        let consumer = "feature/goods/src/Use.ts";
        let target = "core/data/Index.ets";
        let body = "core/data/Model.ets";
        let other = "other/data/Index.ets";
        for f in [consumer, target, body, other, "outside/Extra.ts"] {
            put(f, "export class X {}");
        }
        let mut known = BTreeSet::from([
            consumer.into(),
            target.into(),
            body.into(),
            other.into(),
            "outside/Extra.ts".into(),
        ]);
        let goods = "feature/goods/oh-package.json5";
        let data = "core/data/oh-package.json5";
        let good = "{name:'goods',dependencies:{data:'file:../../core/data'}}";
        put(goods, good);
        put(data, "{name:'data',main:'Index.ets'}");
        put(
            "other/data/oh-package.json5",
            "{name:'data',main:'Index.ets'}",
        );
        let root = Dir::open_ambient_dir(d.path(), ambient_authority()).unwrap();
        let load = |known: &BTreeSet<String>| Scope::load(&root, known);
        assert_eq!(
            load(&known).module(consumer, "data", &known),
            Some(Some(target.into()))
        );
        assert_eq!(load(&known).module(consumer, "other", &known), Some(None));
        assert_eq!(
            load(&known).module("outside/Extra.ts", "data", &known),
            None
        );
        assert_eq!(
            load(&known).module(target, "./Model", &known),
            Some(Some(body.into()))
        );
        assert_eq!(
            load(&known).module(target, "../../other/data/Index.ets", &known),
            Some(None)
        );
        put("core/data/Model.ts", "export class X {}");
        known.insert("core/data/Model.ts".into());
        assert_eq!(load(&known).module(target, "./Model", &known), Some(None));
        known.remove("core/data/Model.ts");
        // Entry must remain actually admitted, not merely present on disk.
        known.remove(target);
        assert_eq!(load(&known).module(consumer, "data", &known), Some(None));
        known.insert(target.into());
        for malformed in [
            "{name:'goods',dependencies:{data:'file:../../../outside'}}",
            "{name:'goods',dependencies:{data:'https://outside'}}",
            "{name:'goods',dependencies:{data:'file:../../other/data',data:'file:../../core/data'}}",
            "{name:'goods'}",
        ] {
            put(goods,malformed);
            assert_eq!(load(&known).module(consumer,"data",&known),Some(None));
        }
        put(goods, good);
        put(data, "{name:'renamed',main:'Index.ets'}");
        assert_eq!(load(&known).module(consumer, "data", &known), Some(None));
        put(data, "{name:'data',main:'Missing.ets'}");
        assert_eq!(load(&known).module(consumer, "data", &known), Some(None));
        put(data, "{name:'data',main:'Index.ets'}");
        let nested = "feature/goods/src/oh-package.json5";
        put(nested, "{bad");
        assert_eq!(load(&known).module(consumer, "data", &known), Some(None));
        fs::remove_file(d.path().join(nested)).unwrap();
        symlink(d.path().join(goods), d.path().join(nested)).unwrap();
        assert_eq!(load(&known).module(consumer, "data", &known), Some(None));
        fs::remove_file(d.path().join(nested)).unwrap();
        assert_eq!(
            load(&known).module(consumer, "data", &known),
            Some(Some(target.into()))
        );
        assert!(checked_manifest(&root, "core/data", &mut 1).is_err());
        // A selected source path may have been replaced between admission
        // and manifest lookup. Do not inherit a root package through a symlink.
        put(
            "oh-package.json5",
            "{name:'root',dependencies:{data:'file:core/data'}}",
        );
        fs::create_dir(d.path().join("real")).unwrap();
        symlink(d.path().join("real"), d.path().join("redirected")).unwrap();
        known.insert("redirected/Use.ts".into());
        assert_eq!(
            load(&known).module("redirected/Use.ts", "data", &known),
            Some(None)
        );
        let limited = Scope::load_bounded(&root, &known, 1, MAX_TOTAL);
        assert!(limited.owners.values().any(Option::is_none));
        assert_eq!(limited.module(consumer, "data", &known), Some(None));
    }
}
