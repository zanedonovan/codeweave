//! Conservative SwiftPM declarations. Neither Package.swift nor repository code is executed.
use super::web::{kids, parse, text};
use cg_core::{Edge, GraphFile};
use crate::corpus::held_names::{self, Kind, Observation};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
type Scope = (String, String);
#[derive(Default)]
pub(crate) struct SwiftWrappers {
    groups: BTreeMap<Scope, Vec<(String, Option<Unit>)>>,
    root_manifest: Option<(BTreeSet<String>, Observation)>,
}
#[derive(Default)]
struct Unit {
    types: Vec<Ty>,
    uses: Vec<Use>,
    stamp: Option<Observation>,
    class_compatible: bool,
}
struct Ty {
    name: String,
    id: String,
    wrapper: bool,
    final_class: bool,
    generic: bool,
    owner_anchor: bool,
}
struct Use {
    src: String,
    wrap: String,
    site: (u32, u32),
    arg: Option<(String, (u32, u32))>,
    raw_anchor: bool,
}
fn name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn children<const N: usize>(n: Node<'_>) -> Option<[Node<'_>; N]> {
    kids(n).collect::<Vec<_>>().try_into().ok()
}
fn literal<'a>(n: Node<'_>, src: &'a str) -> Option<&'a str> {
    let [v] = children(n)?;
    let s = text(v, src);
    (n.kind() == "line_string_literal" && v.kind() == "line_str_text" && name(s)).then_some(s)
}
fn args<'n>(n: Node<'n>, callee: &str, src: &str) -> Option<Vec<Node<'n>>> {
    let [f, s] = children(n)?;
    let [a] = children(s)?;
    (n.kind() == "call_expression"
        && text(f, src) == callee
        && a.kind() == "value_arguments"
        && a.named_child_count() <= 128)
        .then(|| kids(a).collect())
}
fn arg<'n>(a: Node<'n>, label: &str, src: &str) -> Option<Node<'n>> {
    (a.kind() == "value_argument" && text(a.child_by_field_name("name")?, src) == label)
        .then(|| a.child_by_field_name("value"))
        .flatten()
}
fn manifest(b: &[u8]) -> Option<BTreeSet<String>> {
    if b.len() > 65536 {
        return None;
    }
    let s = std::str::from_utf8(b).ok()?;
    if !matches!(
        s.lines().next(),
        Some("// swift-tools-version: 5.9" | "// swift-tools-version: 6.0")
    ) {
        return None;
    }
    let t = parse("swift", s)?;
    let [im, p] = children(t.root_node())?;
    if im.kind() != "import_declaration"
        || text(im, s) != "import PackageDescription"
        || p.kind() != "property_declaration"
        || text(p.child_by_field_name("name")?, s) != "package"
        || kids(p).next().map(|n| text(n, s)) != Some("let")
    {
        return None;
    }
    let a = args(p.child_by_field_name("value")?, "Package", s)?;
    let [pkg, targets] = a.as_slice() else {
        return None;
    };
    literal(arg(*pkg, "name", s)?, s)?;
    let arr = arg(*targets, "targets", s)?;
    if arr.kind() != "array_literal" || arr.named_child_count() > 128 {
        return None;
    }
    let mut names = BTreeSet::new();
    for call in kids(arr) {
        let a = args(call, ".target", s)?;
        let [n] = a.as_slice() else { return None };
        if !names.insert(literal(arg(*n, "name", s)?, s)?.to_owned()) {
            return None;
        }
    }
    Some(names)
}
fn site(n: Node<'_>, s: &str) -> (u32, u32) {
    let p = n.start_position();
    let b = n.start_byte();
    (
        p.row as u32 + 1,
        s[b - p.column..b].encode_utf16().count() as u32,
    )
}
fn parse_unit(f: &GraphFile, s: &str) -> Option<Unit> {
    if s.len() > 262144 {
        return None;
    }
    let t = parse("swift", s)?;
    let root = t.root_node();
    if root.named_child_count() > 128 {
        return None;
    }
    let mut u = Unit { class_compatible: true, ..Default::default() };
    // Index the raw provenance once; repeated source anchors do not trigger
    // a scan of all references for each attribute.
    let mut anchors = BTreeMap::<(String, String, String, u32, u32), (usize, bool)>::new();
    for r in &f.references {
        let v = anchors.entry((r.from_node_id.clone(), r.reference_kind.clone(), r.reference_name.clone(), r.line, r.column)).or_insert((0, true));
        v.0 += 1;
        v.1 &= r.source_file_path.as_ref().is_none_or(|p| p == &f.path)
            && r.scip_symbol.is_none() && r.candidates.is_empty();
    }
    for c in kids(root) {
        if c.kind() != "class_declaration" {
            return None;
        }
        let is_struct = (0..c.child_count())
            .filter_map(|i| c.child(i))
            .any(|x| x.kind() == "struct");
        let final_class = !is_struct
            && c.child_by_field_name("declaration_kind").is_some_and(|k| k.kind() == "class");
        if !is_struct && !final_class {
            return None;
        }
        let n = c.child_by_field_name("name")?;
        let nm = text(n, s);
        if !name(nm) {
            return None;
        }
        let body = c.child_by_field_name("body")?;
        if body.named_child_count() > 256 {
            return None;
        }
        let mut wrapper = false;
        let mut generic = false;
        let mut final_modifier = false;
        for k in kids(c) {
            match k.kind() {
                "class_body" | "type_identifier" => (),
                "type_parameters" => generic = true,
                "inheritance_modifier" if final_class && !final_modifier && text(k, s) == "final" => {
                    final_modifier = true;
                }
                "modifiers" => {
                    for m in kids(k) {
                        match (m.kind(), text(m, s)) {
                            ("attribute", "@propertyWrapper") => wrapper = true,
                            ("visibility_modifier", "public" | "internal") => (),
                            ("inheritance_modifier", "final") if final_class && !final_modifier => {
                                final_modifier = true;
                            }
                            _ => return None,
                        }
                    }
                }
                _ => return None,
            }
        }
        if (generic && !wrapper)
            || (final_class && (!final_modifier || wrapper || generic || n.kind() != "type_identifier"))
        {
            return None;
        }
        let mut rows = f.nodes.iter().filter(|x| {
            x.name == nm
                && x.kind == (if final_class { "class" } else { "struct" })
                && x.start_line <= site(n, s).0
                && x.end_line >= site(n, s).0
        });
        let row = rows.next()?;
        let id = row.id.clone();
        if rows.next().is_some() {
            return None;
        }
        let end = c.end_position();
        let end_byte = c.end_byte();
        let end_column = s[end_byte - end.column..end_byte].encode_utf16().count() as u32;
        let mut owners = f.nodes.iter().filter(|x| x.kind == "file");
        let owner_anchor = owners.next().is_some_and(|owner|
            owner.file_path == f.path && owner.scip_symbol.is_none()
            && row.file_path == f.path && row.qualified_name == nm
            && row.scip_symbol.is_none()
            && (row.start_line, row.start_column) == site(c, s)
            && row.end_line == end.row as u32 + 1 && row.end_column == end_column
            && f.edges.iter().filter(|e| e.kind == "contains"
                && e.source == owner.id && e.target == id
                && e.provenance == "tree-sitter").count() == 1
        ) && owners.next().is_none();
        if final_class && !owner_anchor {
            return None;
        }
        let mut has_value = false;
        for prop in kids(body) {
            if prop.kind() == "init_declaration" && wrapper {
                continue;
            }
            if prop.kind() != "property_declaration" {
                return None;
            }
            let pname = prop.child_by_field_name("name")?;
            if !name(text(pname, s)) {
                return None;
            }
            // Strict class-target consumers cannot hide another type spelling
            // in a multi-binding declaration, or a class/struct-local value
            // named like an admitted type. The original struct path ignores
            // this additional eligibility observation.
            let mut cursor = prop.walk();
            u.class_compatible &= prop.children_by_field_name("name", &mut cursor).count() == 1
                && text(pname, s).as_bytes()[0].is_ascii_lowercase();
            has_value |= text(pname, s) == "wrappedValue";
            let Some(mods) = kids(prop).find(|m| m.kind() == "modifiers") else {
                continue;
            };
            let attrs = kids(mods)
                .filter(|m| m.kind() == "attribute")
                .collect::<Vec<_>>();
            let [attr] = attrs.as_slice() else { continue };
            let a = kids(*attr).collect::<Vec<_>>();
            let ty = *a.first()?;
            if ty.kind() != "user_type" || !name(text(ty, s)) {
                continue;
            }
            let arg: Option<(String, (u32, u32))> = match a.as_slice() {
                [_] => None,
                [_, label, met]
                    if text(*label, s) == "through" && met.kind() == "navigation_expression" =>
                {
                    let x = met.child_by_field_name("target")?;
                    let end = met
                        .child_by_field_name("suffix")?
                        .child_by_field_name("suffix")?;
                    if x.kind() != "simple_identifier"
                        || !name(text(x, s))
                        || text(end, s) != "self"
                    {
                        continue;
                    }
                    Some((text(x, s).into(), site(x, s)))
                }
                _ => continue,
            };
            let anchor = |kind: &str, n: &str, pos: (u32, u32)| {
                anchors.get(&(id.clone(), kind.into(), n.into(), pos.0, pos.1)) == Some(&(1, true))
            };
            let raw_anchor = anchor("decorates", text(ty, s), site(*attr, s))
                && arg.as_ref().is_none_or(|(n, pos)| anchor("references", n, *pos));
            u.uses.push(Use {
                src: id.clone(),
                wrap: text(ty, s).into(),
                site: site(ty, s),
                arg,
                raw_anchor,
            });
        }
        u.types.push(Ty {
            name: nm.into(),
            id,
            wrapper: wrapper && has_value,
            final_class,
            generic,
            owner_anchor,
        });
    }
    Some(u)
}
#[derive(Default)]
pub(crate) struct Prepared {
    pub(crate) edges: BTreeMap<String, Vec<Edge>>,
    stamps: Vec<(String, Kind, Observation)>,
}
impl Prepared {
    pub(crate) fn recheck(&self, dir: &cap_std::fs::Dir) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.stamps.iter().all(|(p, k, before)| held_names::observe(dir, p, *k) == *before),
            "SwiftPM class target authority changed before publication; retry"
        );
        Ok(())
    }
}

impl SwiftWrappers {
    pub(crate) fn scan(&mut self, f: &GraphFile, s: &str, stamp: Option<Observation>) {
        if f.path == "Package.swift" {
            self.root_manifest = stamp.and_then(|stamp| manifest(s.as_bytes()).map(|m| (m, stamp)));
            return;
        }
        let parts: Vec<_> = f.path.split('/').collect();
        let mut roots = parts
            .iter()
            .enumerate()
            .filter(|(_, part)| **part == "Sources")
            .map(|(i, _)| i);
        let Some(i) = roots.next() else { return };
        if i + 2 >= parts.len() || !name(parts[i + 1]) {
            return;
        }
        self.groups
            .entry((parts[..i].join("/"), parts[i + 1].into()))
            .or_default()
            .push((
                f.path.clone(),
                if roots.next().is_some() {
                    None
                } else {
                    parse_unit(f, s).map(|mut u| {
                        u.stamp = stamp;
                        u
                    })
                },
            ));
    }
    // A wholly separate certificate for the newly admitted class-containing
    // target. The legacy pure-struct manifest and resolution path is untouched.
    fn class_target(
        &self, dir: &cap_std::fs::Dir, root: &str, target: &str,
        units: &[(String, Option<Unit>)], covered: &BTreeSet<&str>,
    ) -> Option<Vec<(String, Kind, Observation)>> {
        // Only a root Package.swift and direct Sources/<target> members.
        if !root.is_empty() || covered.contains("Package.swift") {
            return None;
        }
        let (targets, manifest_stamp) = self.root_manifest.as_ref()?;
        if !targets.contains(target)
            || targets.iter().filter(|n| n.eq_ignore_ascii_case(target)).count() != 1
        {
            return None;
        }
        let (root_names, root_stamp) = held_names::directory_names(dir, "", 512)?;
        let exact = |names: &[String], expected: &str| {
            names.iter().filter(|n| n.eq_ignore_ascii_case(expected)).count() == 1
                && names.iter().any(|n| n == expected)
        };
        if !exact(&root_names, "Sources") || !exact(&root_names, "Package.swift")
            || root_names.iter().any(|n| n.to_ascii_lowercase().starts_with("package@swift-"))
        {
            return None;
        }
        let (target_names, sources_stamp) = held_names::directory_names(dir, "Sources", 512)?;
        if !exact(&target_names, target) {
            return None;
        }
        let parent = format!("Sources/{target}");
        let (names, directory_stamp) = held_names::directory_names(dir, &parent, 256)?;
        let paths: BTreeSet<_> = names.iter().map(|n| format!("{parent}/{n}")).collect();
        if paths != units.iter().map(|(p, _)| p.clone()).collect::<BTreeSet<_>>()
            || paths.len() != units.len()
            || paths.iter().map(|p| p.to_ascii_lowercase()).collect::<BTreeSet<_>>().len() != paths.len()
            || paths.iter().any(|p| !held_names::swift_source_path(p))
        {
            return None;
        }
        let mut stamps = vec![
            ("".into(), Kind::Directory, root_stamp),
            ("Sources".into(), Kind::Directory, sources_stamp),
            (parent, Kind::Directory, directory_stamp),
            ("Package.swift".into(), Kind::SwiftSource, manifest_stamp.clone()),
        ];
        for (p, unit) in units {
            let unit = unit.as_ref()?;
            if !unit.class_compatible
                || !unit.types.iter().all(|t| t.owner_anchor && t.name.as_bytes()[0].is_ascii_uppercase())
            {
                return None;
            }
            stamps.push((p.clone(), Kind::SwiftSource, unit.stamp.clone()?));
        }
        stamps.iter().all(|(p, k, b)| held_names::observe(dir, p, *k) == *b).then_some(stamps)
    }

    pub(crate) fn links(
        &self,
        dir: &cap_std::fs::Dir,
        covered: &BTreeSet<&str>,
    ) -> anyhow::Result<Prepared> {
        let mut out = Prepared::default();
        let mut manifests = BTreeMap::new();
        for ((root, target), units) in &self.groups {
            if units.len() > 256
                || units
                    .iter()
                    .any(|(p, u)| u.is_none() || covered.contains(p.as_str()))
            {
                continue;
            }
            let contains_class = units.iter().any(|(_, u)| u.as_ref().unwrap().types.iter().any(|t| t.final_class));
            let class_stamps = if contains_class {
                let Some(stamps) = self.class_target(dir, root, target, units, covered) else { continue };
                Some(stamps)
            } else { None };
            if !contains_class && !manifests.contains_key(root) {
                let n = std::cell::RefCell::new(None);
                let ok = super::probe_declaration(dir, root, "Package.swift", |bytes| {
                    n.replace(manifest(bytes));
                    n.borrow().is_some()
                })?;
                manifests.insert(
                    root,
                    if ok == Some(true) {
                        n.into_inner()
                    } else {
                        None
                    },
                );
            }
            if !contains_class && !manifests[root]
                .as_ref()
                .is_some_and(|targets| targets.contains(target))
            {
                continue;
            }
            let mut named: BTreeMap<&str, Vec<(&str, &Ty)>> = BTreeMap::new();
            for (p, u) in units {
                for ty in &u.as_ref().unwrap().types {
                    named.entry(&ty.name).or_default().push((p, ty))
                }
            }
            let mut added = false;
            for (p, u) in units {
                for a in &u.as_ref().unwrap().uses {
                    let source = u.as_ref().unwrap().types.iter().find(|t| t.id == a.src);
                    let source_class = source.is_some_and(|t| t.final_class);
                    let class_metatype = a.arg.as_ref().and_then(|(n, _)| named.get(n.as_str()))
                        .is_some_and(|rows| matches!(rows.as_slice(), [(_, t)] if t.final_class));
                    // A generic wrapper can provide a declaration, but its own
                    // uses may lexically refer to a type parameter named like
                    // an admitted class. Do not select any of its uses in the
                    // additional class profile; the legacy struct path is unchanged.
                    if contains_class && (source.is_none_or(|t| t.generic)
                        || !a.raw_anchor || !(source_class || class_metatype))
                    {
                        continue;
                    }
                    let Some([(_, wrapper)]) = named.get(a.wrap.as_str()).map(Vec::as_slice) else {
                        continue;
                    };
                    if !wrapper.wrapper {
                        continue;
                    }
                    for (n, pos, basis) in
                        std::iter::once((a.wrap.as_str(), a.site, "property-wrapper")).chain(
                            a.arg
                                .as_ref()
                                .map(|(x, pos)| (x.as_str(), *pos, "metatype-argument")),
                        )
                    {
                        let Some([(path, ty)]) = named.get(n).map(Vec::as_slice) else {
                            continue;
                        };
                        if *path == p || a.src == ty.id {
                            continue;
                        }
                        let mut metadata = serde_json::json!({"synthesizedBy":"swiftpm-wrapper-type","basis":basis,"target":target,"runtimeVerified":false});
                        if contains_class {
                            metadata["classTargetAuthority"] = serde_json::json!("held-direct-swiftpm-final-class");
                        }
                        out.edges.entry(p.clone()).or_default().push(Edge{source:a.src.clone(),target:ty.id.clone(),kind:"references".into(),line:Some(pos.0),column:Some(pos.1),provenance:"heuristic".into(),metadata});
                        added = true;
                    }
                }
            }
            if added {
                if let Some(stamps) = class_stamps {
                    out.stamps.extend(stamps);
                }
            }
        }
        Ok(out)
    }
}
