//! Conservative SwiftPM declarations. Neither Package.swift nor repository code is executed.
use super::web::{kids, parse, text};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
type Scope = (String, String);
#[derive(Default)]
pub(crate) struct SwiftWrappers {
    groups: BTreeMap<Scope, Vec<(String, Option<Unit>)>>,
}
#[derive(Default)]
struct Unit {
    types: Vec<Ty>,
    uses: Vec<Use>,
}
struct Ty {
    name: String,
    id: String,
    wrapper: bool,
}
struct Use {
    src: String,
    wrap: String,
    site: (u32, u32),
    arg: Option<(String, (u32, u32))>,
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
    let mut u = Unit::default();
    for c in kids(root) {
        if c.kind() != "class_declaration" {
            return None;
        }
        let is_struct = (0..c.child_count())
            .filter_map(|i| c.child(i))
            .any(|x| x.kind() == "struct");
        if !is_struct {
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
        for k in kids(c) {
            match k.kind() {
                "class_body" | "type_identifier" => (),
                "type_parameters" => generic = true,
                "modifiers" => {
                    for m in kids(k) {
                        match (m.kind(), text(m, s)) {
                            ("attribute", "@propertyWrapper") => wrapper = true,
                            ("visibility_modifier", "public" | "internal") => (),
                            _ => return None,
                        }
                    }
                }
                _ => return None,
            }
        }
        if generic && !wrapper {
            return None;
        }
        let mut rows = f.nodes.iter().filter(|x| {
            x.name == nm
                && x.kind == "struct"
                && x.start_line <= site(n, s).0
                && x.end_line >= site(n, s).0
        });
        let id = rows.next()?.id.clone();
        if rows.next().is_some() {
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
            let arg = match a.as_slice() {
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
            u.uses.push(Use {
                src: id.clone(),
                wrap: text(ty, s).into(),
                site: site(ty, s),
                arg,
            });
        }
        u.types.push(Ty {
            name: nm.into(),
            id,
            wrapper: wrapper && has_value,
        });
    }
    Some(u)
}
impl SwiftWrappers {
    pub(crate) fn scan(&mut self, f: &GraphFile, s: &str) {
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
                    parse_unit(f, s)
                },
            ));
    }
    pub(crate) fn links(
        &self,
        dir: &cap_std::fs::Dir,
        covered: &BTreeSet<&str>,
    ) -> anyhow::Result<BTreeMap<String, Vec<Edge>>> {
        let mut out: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
        let mut manifests = BTreeMap::new();
        for ((root, target), units) in &self.groups {
            if units.len() > 256
                || units
                    .iter()
                    .any(|(p, u)| u.is_none() || covered.contains(p.as_str()))
            {
                continue;
            }
            if !manifests.contains_key(root) {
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
            if !manifests[root]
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
            for (p, u) in units {
                for a in &u.as_ref().unwrap().uses {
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
                        out.entry(p.clone()).or_default().push(Edge{source:a.src.clone(),target:ty.id.clone(),kind:"references".into(),line:Some(pos.0),column:Some(pos.1),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"swiftpm-wrapper-type","basis":basis,"target":target,"runtimeVerified":false})});
                    }
                }
            }
        }
        Ok(out)
    }
}
