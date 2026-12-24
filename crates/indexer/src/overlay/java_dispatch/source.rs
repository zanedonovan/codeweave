//! Closed source inventory for compiler-derived Java dispatch, never a
//! standalone call resolver. Retains identifiers and declaration coordinates.
use super::super::java_names;
use crate::factory_sites::{children, text, tree};
use cg_core::GraphFile;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

pub(super) const FAMILY_LIMIT: usize = 32;
const MAX_FILE_TREE_NODES: usize = 32768;

#[derive(Clone, Debug)]
pub(super) struct Anchor {
    pub id: String,
    pub name: String,
    pub line: usize,
    pub byte_start: usize,
    pub byte_end: usize,
    pub utf16_column: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Ty {
    Primitive(String),
    Nominal(String),
}
#[derive(Clone, Debug)]
pub(super) struct Method {
    pub anchor: Anchor,
    pub params: Vec<Ty>,
    pub result: Ty,
}

#[derive(Default)]
pub(super) struct Family {
    pub members: Vec<Option<Method>>,
    pub overflow: bool,
}
impl Family {
    fn push(&mut self, member: Option<Method>) {
        if self.members.len() == FAMILY_LIMIT {
            self.overflow = true;
        } else {
            self.members.push(member);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Class,
    Interface,
    Other,
}

pub(super) struct Decl {
    pub name: String,
    pub fq: String,
    pub kind: Kind,
    pub public: bool,
    pub nominal: bool,
    pub eligible: bool,
    pub anchor: Option<Anchor>,
    // Include unsupported but identifiable type spellings for the veto census.
    pub bases: Vec<String>,
    pub opaque_bases: bool,
    pub families: BTreeMap<String, Family>,
    pub opaque_members: bool,
}
#[derive(Default)]
pub(super) struct Unit {
    pub package: String,
    pub imports: Option<BTreeMap<String, String>>,
    pub types: Vec<Decl>,
    pub opaque: bool,
}

fn word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && (s.as_bytes()[0].is_ascii_alphabetic() || s.starts_with('_'))
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn dotted(s: &str) -> bool {
    s.len() <= 1024 && s.split('.').all(word)
}
pub(super) fn fq(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.into()
    } else {
        format!("{package}.{name}")
    }
}
fn nominal_kind(k: &str) -> Option<Kind> {
    Some(match k {
        "class_declaration" => Kind::Class,
        "interface_declaration" => Kind::Interface,
        "record_declaration" | "enum_declaration" | "annotation_type_declaration" => Kind::Other,
        _ => return None,
    })
}
fn name<'s>(n: Node<'_>, s: &'s str) -> Option<&'s str> {
    let v = text(n.child_by_field_name("name")?, s);
    word(v).then_some(v)
}
fn modifiers(n: Node, s: &str) -> Option<BTreeSet<String>> {
    let Some(m) = children(n).find(|n| n.kind() == "modifiers") else {
        return Some(BTreeSet::new());
    };
    let mut out = BTreeSet::new();
    for i in 0..m.child_count() {
        let c = m.child(i)?;
        if c.is_extra() {
            continue;
        }
        let v = text(c, s);
        if v.len() > 256 || !out.insert(v.into()) {
            return None;
        }
    }
    Some(out)
}
fn package(root: Node, s: &str) -> Option<String> {
    let mut pkgs = children(root).filter(|n| n.kind() == "package_declaration");
    let Some(p) = pkgs.next() else {
        return Some(String::new());
    };
    if pkgs.next().is_some() {
        return None;
    }
    let mut cs = children(p);
    let id = cs.next()?;
    let v = text(id, s);
    (cs.next().is_none() && dotted(v) && matches!(id.kind(), "identifier" | "scoped_identifier"))
        .then(|| v.into())
}
fn imports(root: Node, s: &str, names: &BTreeSet<String>) -> Option<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for st in children(root).filter(|n| n.kind() == "import_declaration") {
        let mut cs = children(st);
        let id = cs.next()?;
        if cs.next().is_some()
            || id.kind() != "scoped_identifier"
            || (0..st.child_count())
                .filter_map(|i| st.child(i))
                .any(|x| x.kind() == "static")
        {
            return None;
        }
        let v = text(id, s);
        let name = v.rsplit_once('.')?.1;
        if !dotted(v) || names.contains(name) || map.insert(name.into(), v.into()).is_some() {
            return None;
        }
    }
    Some(map)
}

fn anchor(n: Node, shape: &str, s: &str, syntax: &java_names::Syntax) -> Option<Anchor> {
    let token = n
        .child_by_field_name("name")
        .filter(|n| n.kind() == "identifier")?;
    let word = text(token, s);
    if !word.is_ascii() || !self::word(word) {
        return None;
    }
    let (a, z) = (token.start_position(), token.end_position());
    if a.row != z.row || a.column >= z.column {
        return None;
    }
    let id = syntax.definition((a.row, a.column, z.column), word, word, shape)?;
    Some(Anchor {
        id: id.into(),
        name: word.into(),
        line: a.row,
        byte_start: a.column,
        byte_end: z.column,
        utf16_column: s[token.start_byte() - a.column..token.start_byte()]
            .encode_utf16()
            .count()
            .try_into()
            .ok()?,
    })
}
fn ty(n: Node, s: &str, returns: bool) -> Option<Ty> {
    let v = text(n, s);
    match n.kind() {
        "integral_type" | "floating_point_type" | "boolean_type" | "void_type"
            if matches!(
                v,
                "byte" | "short" | "int" | "long" | "char" | "float" | "double" | "boolean"
            ) || returns && v == "void" =>
        {
            Some(Ty::Primitive(v.into()))
        }
        "type_identifier" | "scoped_type_identifier" if dotted(v) => Some(Ty::Nominal(v.into())),
        _ => None,
    }
}
fn method(n: Node, kind: Kind, s: &str, syntax: &java_names::Syntax) -> Option<Method> {
    let flags = modifiers(n, s)?;
    let iface = kind == Kind::Interface;
    if !(if iface {
        flags
            .iter()
            .all(|v| matches!(v.as_str(), "public" | "abstract"))
    } else {
        flags.contains("public")
            && flags.iter().all(|v| {
                matches!(
                    v.as_str(),
                    "public" | "final" | "@Override" | "@java.lang.Override"
                )
            })
    }) || n.child_by_field_name("body").is_none() != iface
        || children(n).any(|x| matches!(x.kind(), "type_parameters" | "dimensions" | "throws"))
    {
        return None;
    }
    let mut params = Vec::new();
    for p in children(n.child_by_field_name("parameters")?) {
        if p.kind() != "formal_parameter"
            || params.len() >= 16
            || children(p).any(|x| x.kind() == "dimensions")
            || !modifiers(p, s)?.iter().all(|x| x == "final")
            || name(p, s).is_none()
        {
            return None;
        }
        params.push(ty(p.child_by_field_name("type")?, s, false)?);
    }
    Some(Method {
        anchor: anchor(n, "method", s, syntax)?,
        params,
        result: ty(n.child_by_field_name("type")?, s, true)?,
    })
}
fn base_spelling(n: Node, s: &str) -> Option<String> {
    if matches!(n.kind(), "type_identifier" | "scoped_type_identifier") {
        let v = text(n, s);
        return dotted(v).then(|| v.into());
    }
    // A generic declaration is ineligible, but its own visible base name
    // remains a veto against pretending only eligible candidates exist.
    if n.kind() == "generic_type" {
        return children(n)
            .find(|x| matches!(x.kind(), "type_identifier" | "scoped_type_identifier"))
            .and_then(|x| base_spelling(x, s));
    }
    None
}
fn declaration(
    n: Node,
    f: &GraphFile,
    package: &str,
    s: &str,
    syntax: &java_names::Syntax,
) -> Option<Decl> {
    let kind = nominal_kind(n.kind())?;
    let name = name(n, s)?;
    let body = n.child_by_field_name("body")?;
    let flags = modifiers(n, s);
    let public = flags.as_ref().is_some_and(|x| x.contains("public"));
    let id = anchor(n, "type", s, syntax);
    let nominal = matches!(kind, Kind::Class | Kind::Interface)
        && n.child_by_field_name("type_parameters").is_none()
        && id.is_some()
        && flags.as_ref().is_some_and(|x| {
            x.iter()
                .all(|v| matches!(v.as_str(), "public" | "final" | "abstract"))
        });
    let mut bases = Vec::new();
    let mut base_plain = true;
    let mut opaque_bases = false;
    if let Some(i) = n.child_by_field_name("interfaces") {
        if let Some(list) = children(i).find(|x| x.kind() == "type_list") {
            for b in children(list) {
                if !matches!(b.kind(), "type_identifier" | "scoped_type_identifier") {
                    base_plain = false;
                }
                match base_spelling(b, s) {
                    Some(v) => bases.push(v),
                    None => opaque_bases = true,
                }
            }
        } else {
            opaque_bases = true;
        }
    }
    let eligible = nominal
        && public
        && match kind {
            Kind::Interface => flags
                .as_ref()
                .is_some_and(|x| x.iter().all(|v| v == "public")),
            Kind::Class => flags
                .as_ref()
                .is_some_and(|x| x.iter().all(|v| matches!(v.as_str(), "public" | "final"))),
            Kind::Other => false,
        }
        && std::path::Path::new(&f.path)
            .file_stem()
            .and_then(|v| v.to_str())
            == Some(name)
        && !children(n).any(|x| {
            matches!(
                x.kind(),
                "type_parameters" | "superclass" | "extends_interfaces" | "permits"
            )
        })
        && !children(body).any(|x| nominal_kind(x.kind()).is_some())
        && !opaque_bases
        && base_plain
        && (if kind == Kind::Class {
            bases.len() == 1
        } else {
            bases.is_empty()
        });
    let mut families = BTreeMap::<String, Family>::new();
    let mut opaque_members = false;
    for m in children(body).filter(|x| x.kind() == "method_declaration") {
        if let Some(k) = self::name(m, s) {
            families
                .entry(k.into())
                .or_default()
                .push(method(m, kind, s, syntax));
        } else {
            opaque_members = true;
        }
    }
    Some(Decl {
        name: name.into(),
        fq: fq(package, name),
        kind,
        public,
        nominal,
        eligible,
        anchor: id,
        bases,
        opaque_bases,
        families,
        opaque_members,
    })
}
pub(super) fn inspect(f: &GraphFile, s: &str) -> Unit {
    if s.contains("\\u") || !f.diagnostics.is_empty() {
        return Unit {
            opaque: true,
            ..Default::default()
        };
    }
    let Some(t) = tree("java", s) else {
        return Unit {
            opaque: true,
            ..Default::default()
        };
    };
    let root = t.root_node();
    let mut stack = vec![root];
    let mut count = 0usize;
    while let Some(n) = stack.pop() {
        count += 1;
        if count > MAX_FILE_TREE_NODES {
            return Unit {
                opaque: true,
                ..Default::default()
            };
        }
        // Unsupported nested/local/anonymous implementations may contain a
        // competing direct implementer. Do not ignore them in a closed census.
        if (nominal_kind(n.kind()).is_some()
            && n.parent().is_some_and(|p| p.kind() != "program")
            && n.child_by_field_name("interfaces").is_some())
            || (n.kind() == "object_creation_expression"
                && children(n).any(|x| x.kind() == "class_body"))
        {
            return Unit {
                opaque: true,
                ..Default::default()
            };
        }
        stack.extend(children(n));
    }
    let Some(package) = package(root, s) else {
        return Unit {
            opaque: true,
            ..Default::default()
        };
    };
    let tops: Vec<_> = children(root)
        .filter(|n| nominal_kind(n.kind()).is_some())
        .collect();
    let Some(names) = tops
        .iter()
        .map(|n| name(*n, s).map(str::to_owned))
        .collect::<Option<BTreeSet<_>>>()
    else {
        return Unit {
            opaque: true,
            ..Default::default()
        };
    };
    let imports = imports(root, s, &names);
    let syntax = java_names::inspect(f, s);
    let mut types = Vec::new();
    for n in tops {
        let Some(d) = declaration(n, f, &package, s, &syntax) else {
            return Unit {
                opaque: true,
                ..Default::default()
            };
        };
        types.push(d);
    }
    Unit {
        package,
        imports,
        types,
        opaque: false,
    }
}
