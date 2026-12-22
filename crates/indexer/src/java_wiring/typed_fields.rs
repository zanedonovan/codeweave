//! Navigation to a declared receiver method, not dependency injection or observed
//! virtual dispatch. No build tool/classpath evaluation or path-proximity lookup.
use super::{edge, java::Symbols, kids, point, text, Ast, Edge, GraphFile, Unit};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
#[derive(Default)]
pub(super) struct Fields {
    units: BTreeMap<String, Declarations>,
}
struct Declarations {
    /// Conventional source forest: siblings under a common parent, never a nearest-name guess.
    forest: String,
    fq: String,
    pkg: String,
    targets: BTreeMap<String, String>,
    sites: Vec<(String, String, String, u32, u32)>,
}
fn named<'s>(n: Ast<'_>, src: &'s str) -> Option<&'s str> {
    Some(text(n.child_by_field_name("name")?, src))
}
fn modifiers(n: Ast<'_>, x: &str) -> bool {
    kids(n).find(|v| v.kind() == "modifiers").is_some_and(|v| {
        (0..v.child_count())
            .filter_map(|i| v.child(i))
            .any(|k| k.kind() == x)
    })
}
fn forest(path: &str, pkg: &str, cls: &str) -> Option<String> {
    let tail = format!("src/main/java/{}/{}.java", pkg.replace('.', "/"), cls);
    if path == tail {
        return Some(String::new());
    }
    let module = Path::new(path.strip_suffix(&tail)?.strip_suffix('/')?);
    module.file_name()?.to_str()?;
    Some(module.parent()?.to_str()?.into())
}
fn ordinary(t: Ast<'_>) -> bool {
    !["static", "native", "abstract", "private", "protected"]
        .iter()
        .any(|m| modifiers(t, m))
        && t.child_by_field_name("type_parameters").is_none()
        && t.child_by_field_name("body").is_some()
}
fn string_arg(m: Ast<'_>, u: &Unit, string_shadow: bool) -> bool {
    let Some(par) = m.child_by_field_name("parameters") else {
        return false;
    };
    let mut xs = kids(par);
    let Some(p) = xs.next() else { return false };
    if xs.next().is_some()
        || p.kind() != "formal_parameter"
        || p.child_by_field_name("dimensions").is_some()
    {
        return false;
    }
    let Some(t) = p.child_by_field_name("type") else {
        return false;
    };
    match (t.kind(), text(t, u.src)) {
        ("scoped_type_identifier", "java.lang.String") => true,
        ("type_identifier", "String") => {
            !string_shadow
                && u.imports
                    .get("String")
                    .is_none_or(|s| *s == "java.lang.String")
        }
        _ => false,
    }
}
fn invocation<'s>(m: Ast<'_>, src: &'s str) -> Option<(&'s str, &'s str, u32, u32)> {
    if !ordinary(m) || kids(m.child_by_field_name("parameters")?).next().is_some() {
        return None;
    }
    let mut b = kids(m.child_by_field_name("body")?);
    let ret = b.next()?;
    if ret.kind() != "return_statement" || b.next().is_some() {
        return None;
    }
    let call = kids(ret).next()?;
    if call.kind() != "method_invocation" || call.child_by_field_name("type_arguments").is_some() {
        return None;
    }
    let args: Vec<_> = kids(call.child_by_field_name("arguments")?).collect();
    if !matches!(args.as_slice(),[a] if a.kind()=="string_literal") {
        return None;
    }
    let o = call.child_by_field_name("object")?;
    let field = match o.kind() {
        "identifier" => o,
        "field_access" if o.child_by_field_name("object")?.kind() == "this" => {
            o.child_by_field_name("field")?
        }
        _ => return None,
    };
    let name = call.child_by_field_name("name")?;
    let (l, c) = point(name, src);
    Some((text(field, src), text(name, src), l, c))
}
impl Fields {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Ast<'_>, src: &str, syms: &Symbols) {
        let Some(u) = Unit::new(root, src) else {
            return;
        };
        let declarations: Vec<_> = kids(root)
            .filter(|n| !matches!(n.kind(), "package_declaration" | "import_declaration"))
            .collect();
        let [class] = declarations.as_slice() else {
            return;
        };
        if class.kind() != "class_declaration"
            || !modifiers(*class, "public")
            || ["type_parameters", "superclass", "interfaces"]
                .iter()
                .any(|k| class.child_by_field_name(k).is_some())
        {
            return;
        }
        let (Some(cls), Some(body)) = (named(*class, src), class.child_by_field_name("body"))
        else {
            return;
        };
        let Some(forest) = forest(&f.path, u.package, cls) else {
            return;
        };
        let q = format!("{}::{cls}", u.package);
        if syms.at("class", &q, *class).is_none() || u.imports.contains_key(cls) {
            return;
        }
        // Nested/inherited names and generic declarations can shadow a simple type.
        let mut stack = vec![body];
        while let Some(n) = stack.pop() {
            if matches!(
                n.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "record_declaration"
                    | "annotation_type_declaration"
                    | "enum_declaration"
                    | "type_parameter"
            ) {
                return;
            }
            stack.extend(kids(n));
        }
        let mut x = Declarations {
            forest,
            fq: format!("{}.{cls}", u.package),
            pkg: u.package.into(),
            targets: BTreeMap::new(),
            sites: vec![],
        };
        let mut fields = BTreeMap::<&str, Vec<Option<&str>>>::new();
        let mut counts = BTreeMap::<&str, usize>::new();
        for m in kids(body) {
            if m.kind() == "method_declaration" {
                if let Some(name) = named(m, src) {
                    *counts.entry(name).or_default() += 1
                }
            }
            if m.kind() == "field_declaration" {
                let Some(t) = m.child_by_field_name("type") else {
                    continue;
                };
                for v in kids(m).filter(|v| v.kind() == "variable_declarator") {
                    if let Some(nm) = named(v, src) {
                        let fq = (modifiers(m, "private")
                            && !modifiers(m, "static")
                            && t.kind() == "type_identifier"
                            && v.child_by_field_name("dimensions").is_none())
                        .then(|| u.imports.get(text(t, src)).copied())
                        .flatten();
                        fields.entry(nm).or_default().push(fq)
                    }
                }
            }
        }
        for m in kids(body).filter(|n| n.kind() == "method_declaration") {
            let Some(name) = named(m, src) else { continue };
            if counts.get(name) != Some(&1) {
                continue;
            }
            let Some(node) = syms.at("method", &format!("{q}::{name}"), m) else {
                continue;
            };
            if ordinary(m) && modifiers(m, "public") && string_arg(m, &u, cls == "String") {
                x.targets.insert(name.into(), node.id.clone());
            }
            if let Some((field, member, l, c)) = invocation(m, src) {
                if let Some([Some(target)]) = fields.get(field).map(Vec::as_slice) {
                    x.sites
                        .push((node.id.clone(), (*target).into(), member.into(), l, c))
                }
            }
        }
        self.units.insert(f.path.clone(), x);
    }
    pub(super) fn apply(
        &self,
        files: &[GraphFile],
        projects: &BTreeMap<String, String>,
        unmarked: &BTreeSet<String>,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::new();
        let mut declared = BTreeMap::<String, usize>::new();
        for n in files
            .iter()
            .filter(|f| f.language == "java")
            .flat_map(|f| &f.nodes)
            .filter(|n| {
                matches!(
                    n.kind.as_str(),
                    "class" | "interface" | "enum" | "struct" | "type_alias"
                )
            })
        {
            if let Some((pkg, cls)) = n.qualified_name.split_once("::") {
                if crate::resolution::ident(cls) {
                    *declared.entry(format!("{pkg}.{cls}")).or_default() += 1;
                }
            }
        }
        let types: BTreeMap<_, _> = self
            .units
            .iter()
            .filter(|(_, u)| declared.get(&u.fq) == Some(&1))
            .map(|(p, u)| (u.fq.as_str(), (p, u)))
            .collect();
        for (src, u) in self
            .units
            .iter()
            .filter(|(p, u)| !covered.contains(p.as_str()) && declared.get(&u.fq) == Some(&1))
        {
            for (caller, t, name, line, col) in &u.sites {
                let Some(&(dst, ty)) = types.get(t.as_str()) else {
                    continue;
                };
                let same = match (projects.get(src), projects.get(dst)) {
                    (Some(a), Some(b)) => a == b,
                    (None, None) => {
                        unmarked.contains(src) && unmarked.contains(dst) && u.forest == ty.forest
                    }
                    _ => false,
                };
                if !same
                    || covered.contains(dst.as_str())
                    || declared.contains_key(&format!("{}.String", ty.pkg))
                {
                    continue;
                }
                if let Some(id) = ty.targets.get(name) {
                    let mut e = edge(
                        caller,
                        id,
                        "calls",
                        *line,
                        *col,
                        "java-explicit-field-member",
                    );
                    e.metadata["dispatch"] = "possible-virtual".into();
                    out.entry(src.clone()).or_insert_with(Vec::new).push(e);
                }
            }
        }
        out
    }
}
