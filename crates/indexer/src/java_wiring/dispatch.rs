//! An explicit Java nominal contract is navigation evidence, not execution.
//! Work from the full current declaration census on every sync: a stable method
//! name after its class drops `implements` is no longer an implementation.
use super::java::Symbols;
use super::{kids, point, text, Ast};
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(super) struct Declarations {
    units: BTreeMap<String, Unit>,
}

#[derive(Default)]
struct Unit {
    // Includes unsupported declarations, otherwise a duplicate may look unique.
    names: Vec<String>,
    package: String,
    decl: Option<Decl>,
}
struct Decl {
    name: String,
    is_interface: bool,
    base: Option<String>,
    members: BTreeMap<String, Option<Member>>,
}
struct Member {
    node: String,
    returns: String,
    line: u32,
    col: u32,
}
fn nominal(k: &str) -> bool {
    matches!(
        k,
        "interface_declaration"
            | "class_declaration"
            | "record_declaration"
            | "enum_declaration"
            | "annotation_type_declaration"
    )
}
fn dotted(s: &str) -> bool {
    s.split('.').all(crate::resolution::ident)
}
fn fq(pkg: &str, name: &str) -> String {
    if pkg.is_empty() {
        name.to_owned()
    } else {
        format!("{pkg}.{name}")
    }
}
fn modifiers(n: Ast<'_>, src: &str, allowed: &[&str]) -> Option<BTreeSet<String>> {
    let Some(m) = kids(n).find(|c| c.kind() == "modifiers") else {
        return Some(BTreeSet::new());
    };
    let mut flags = BTreeSet::new();
    for i in 0..m.child_count() {
        let c = m.child(i)?;
        if c.is_extra() {
            continue;
        }
        let flag = text(c, src);
        if !allowed.contains(&flag) || !flags.insert(flag.to_string()) {
            return None;
        }
    }
    Some(flags)
}
fn scoped(n: Ast<'_>, src: &str, pkg: &str, imports: &BTreeMap<&str, &str>) -> Option<String> {
    if !matches!(n.kind(), "type_identifier" | "scoped_type_identifier") {
        return None;
    }
    let s = text(n, src);
    if !dotted(s) {
        return None;
    }
    Some(if s.contains('.') {
        s.into()
    } else if let Some(full) = imports.get(s) {
        (*full).into()
    } else {
        fq(pkg, s)
    })
}
fn result(n: Ast<'_>, src: &str, pkg: &str, imports: &BTreeMap<&str, &str>) -> Option<String> {
    match n.kind() {
        "void_type" | "integral_type" | "floating_point_type" | "boolean_type" => {
            Some(text(n, src).into())
        }
        // Same scope sees the same unqualified type. Across packages require
        // actual spelled identical FQN or explicit imports, not java.lang guesses.
        _ => scoped(n, src, pkg, imports),
    }
}
fn member(
    symbols: &Symbols,
    n: Ast,
    src: &str,
    is_iface: bool,
    pkg: &str,
    imports: &BTreeMap<&str, &str>,
    q: &str,
) -> Option<Member> {
    let flags = modifiers(
        n,
        src,
        if is_iface {
            &["public", "abstract"]
        } else {
            &["public", "final", "@Override", "@java.lang.Override"]
        },
    )?;
    if !is_iface && !flags.contains("public") {
        return None;
    }
    if n.child_by_field_name("body").is_none() != is_iface
        || n.child_by_field_name("type_parameters").is_some()
        || kids(n).any(|x| matches!(x.kind(), "dimensions" | "throws"))
        || kids(n.child_by_field_name("parameters")?).next().is_some()
    {
        return None;
    }
    let name = n.child_by_field_name("name")?;
    let node = symbols.at("method", &format!("{q}::{}", text(name, src)), n)?;
    let (line, col) = point(name, src);
    Some(Member {
        node: node.id.clone(),
        returns: result(n.child_by_field_name("type")?, src, pkg, imports)?,
        line,
        col,
    })
}
fn parse(
    f: &GraphFile,
    root: Ast,
    src: &str,
    u: &Unit,
    top: Ast,
    symbols: &Symbols,
) -> Option<Decl> {
    let pkg = &u.package;
    let mut imports = BTreeMap::new();
    for st in kids(root).filter(|x| x.kind() == "import_declaration") {
        let cs: Vec<_> = kids(st).collect();
        if cs.len() != 1
            || cs[0].kind() != "scoped_identifier"
            || (0..st.child_count())
                .filter_map(|i| st.child(i))
                .any(|x| x.kind() == "static")
        {
            return None;
        }
        let full = text(cs[0], src);
        let (_, name) = full.rsplit_once('.')?;
        if !dotted(full)
            || u.names.iter().any(|n| n == name)
            || imports.insert(name, full).is_some()
        {
            return None;
        }
    }
    let is_interface = top.kind() == "interface_declaration";
    if !is_interface && top.kind() != "class_declaration" {
        return None;
    }
    if !modifiers(
        top,
        src,
        if is_interface {
            &["public"]
        } else {
            &["public", "final"]
        },
    )?
    .contains("public")
        || kids(top).any(|n| {
            matches!(
                n.kind(),
                "type_parameters" | "superclass" | "extends_interfaces" | "permits"
            )
        })
    {
        return None;
    }
    let name = text(top.child_by_field_name("name")?, src);
    if Path::new(&f.path).file_stem()?.to_str()? != name || !crate::resolution::ident(name) {
        return None;
    }
    let q = if pkg.is_empty() {
        name.into()
    } else {
        format!("{pkg}::{name}")
    };
    symbols.at(if is_interface { "interface" } else { "class" }, &q, top)?;
    let body = top.child_by_field_name("body")?;
    if kids(body).any(|m| nominal(m.kind())) {
        return None;
    }
    let base = if is_interface {
        None
    } else {
        let list =
            kids(top.child_by_field_name("interfaces")?).find(|x| x.kind() == "type_list")?;
        let mut ts = kids(list);
        let ty = ts.next()?;
        if ts.next().is_some() {
            return None;
        }
        Some(scoped(ty, src, pkg, &imports)?)
    };
    let mut members = BTreeMap::new();
    for m in kids(body).filter(|x| x.kind() == "method_declaration") {
        let n = text(m.child_by_field_name("name")?, src).to_string();
        let data = member(symbols, m, src, is_interface, pkg, &imports, &q);
        members.entry(n).and_modify(|v| *v = None).or_insert(data);
    }
    Some(Decl {
        name: fq(pkg, name),
        is_interface,
        base,
        members,
    })
}

impl Declarations {
    pub(super) fn scan(&mut self, f: &GraphFile, root: Ast, src: &str, symbols: &Symbols) {
        let pkg = kids(root)
            .find(|n| n.kind() == "package_declaration")
            .and_then(|n| kids(n).find(|x| matches!(x.kind(), "identifier" | "scoped_identifier")))
            .map_or("", |x| text(x, src));
        let tops: Vec<_> = kids(root).filter(|n| nominal(n.kind())).collect();
        let mut u = Unit {
            package: pkg.to_owned(),
            names: tops
                .iter()
                .filter_map(|n| n.child_by_field_name("name"))
                .map(|n| text(n, src).to_owned())
                .collect(),
            ..Unit::default()
        };
        if let [top] = tops.as_slice() {
            if pkg.is_empty() || dotted(pkg) {
                u.decl = parse(f, root, src, &u, *top, symbols);
            }
        }
        self.units.insert(f.path.clone(), u);
    }
    pub(super) fn apply(
        &self,
        scopes: &BTreeMap<String, String>,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        let scope = |p: &str, u: &Unit| {
            if !u.package.is_empty() {
                if let Some(sc) = scopes.get(p) {
                    return format!("project:{sc}");
                }
            }
            format!("dir:{}", p.rsplit_once('/').map_or("", |(dir, _)| dir))
        };
        let mut defs = BTreeMap::<(String, String), Vec<(&str, &Unit)>>::new();
        for (p, u) in &self.units {
            for n in &u.names {
                defs.entry((scope(p, u), fq(&u.package, n)))
                    .or_default()
                    .push((p, u));
            }
        }
        let mut out = BTreeMap::<String, Vec<Edge>>::new();
        for (p, u) in &self.units {
            let Some(d) = &u.decl else { continue };
            let Some(base) = &d.base else { continue };
            let sc = scope(p, u);
            if covered.contains(p.as_str())
                || defs.get(&(sc.clone(), d.name.clone())).map(Vec::len) != Some(1)
            {
                continue;
            }
            let Some([(path, iface)]) = defs.get(&(sc, base.clone())).map(Vec::as_slice) else {
                continue;
            };
            let Some(i) = iface
                .decl
                .as_ref()
                .filter(|i| i.is_interface && !covered.contains(*path))
            else {
                continue;
            };
            let mut candidates = Vec::new();
            for (name, contract) in &i.members {
                let (Some(a), Some(Some(b))) = (contract, d.members.get(name)) else {
                    break;
                };
                if a.returns != b.returns {
                    break;
                }
                candidates.push(Edge{source:a.node.clone(),target:b.node.clone(),kind:"calls".into(),line:Some(a.line),column:Some(a.col),provenance:"heuristic".into(),metadata:serde_json::json!({"synthesizedBy":"interface-impl","dispatch":"possible-virtual","evidence":"declared-direct-implements","runtimeVerified":false}),});
            }
            // Do not assert that a partial/incompatible implementation actually
            // implements a strict interface with missing/unsupported requirements.
            if !candidates.is_empty() && candidates.len() == i.members.len() {
                out.entry((*path).into()).or_default().extend(candidates);
            }
        }
        out
    }
}
