//! Local Scala object factories / true case-class apply. A plain class is
//! insufficient for versionless source: Scala 2 and Scala 3 disagree.
mod dialect;
mod local;
use super::factory_sites::*;
use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;
const BASIS: &str = "scala-local-declared-factory-result";
type Identity = (String, String);
#[derive(Default)]
struct Proof {
    unique: Vec<Identity>,
    absent: Vec<Identity>,
    needs_scala3: bool,
}
#[derive(Default)]
pub(super) struct Bridge {
    defs: BTreeMap<(String, String), usize>,
    uncertain: BTreeSet<String>,
    may_need_setting: bool,
    conflicting_directive: bool,
    version: Option<String>,
    proposed: BTreeMap<String, Vec<(Proof, Edge)>>,
}
fn is_type(n: Node) -> bool {
    matches!(
        n.kind(),
        "class_definition"
            | "object_definition"
            | "trait_definition"
            | "enum_definition"
            | "type_definition"
    )
}
fn named<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    atom(n, "name", s)
}
fn direct<'t>(n: Node<'t>, k: &'static str) -> impl Iterator<Item = Node<'t>> {
    children(n).filter(move |c| c.kind() == k)
}
fn clean(n: Node) -> bool {
    !children(n).any(|c| {
        matches!(
            c.kind(),
            "modifiers" | "access_modifier" | "type_parameters" | "annotation"
        )
    })
}
fn same_member<'t>(t: Node<'t>, name: &str, s: &str) -> Option<Node<'t>> {
    let body = t.child_by_field_name("body")?;
    let m = exact_one(children(body).filter(|n| {
        if matches!(n.kind(), "val_definition" | "var_definition") {
            return atom(*n, "pattern", s) == Some(name);
        }
        named(*n, s) == Some(name)
    }))?;
    (m.kind() == "function_definition"
        && clean(m)
        && m.child_by_field_name("body").is_some()
        && exact_one(direct(m, "parameters")).is_some_and(|p| children(p).next().is_none()))
    .then_some(m)
}
fn has_member(t: Node, name: &str, s: &str) -> bool {
    t.child_by_field_name("body").is_some_and(|b| {
        children(b).any(|n| named(n, s) == Some(name) || atom(n, "pattern", s) == Some(name))
    })
}
fn parent<'a>(n: Node<'a>) -> Option<Node<'a>> {
    let p = exact_one(direct(n, "extends_clause"))?;
    let t = exact_one(children(p))?;
    (t.kind() == "type_identifier").then_some(t)
}
fn budgeted_names<'s>(root: Node, s: &'s str) -> Option<BTreeSet<&'s str>> {
    let mut blocked = BTreeSet::new();
    let mut queue = vec![root];
    let mut budget = 200_000;
    while let Some(n) = queue.pop() {
        if budget == 0 {
            return None;
        }
        budget -= 1;
        match n.kind() {
            "import_declaration"
            | "export_declaration"
            | "extension_definition"
            | "given_definition"
            | "macro_definition" => return None,
            "val_definition" | "var_definition" | "val_declaration" | "var_declaration" => {
                let p = n
                    .child_by_field_name("pattern")
                    .or_else(|| n.child_by_field_name("name"))?;
                if p.kind() != "identifier" {
                    return None;
                }
                blocked.insert(text(p, s));
            }
            "parameter" | "class_parameter" | "function_definition" | "function_declaration" => {
                if let Some(v) = named(n, s) {
                    blocked.insert(v);
                }
            }
            "type_parameters" | "lambda_expression" | "case_clause" | "enumerators" => return None,
            _ if is_type(n) && n.parent() != Some(root) => {
                if let Some(v) = named(n, s) {
                    blocked.insert(v);
                }
            }
            _ => {}
        }
        queue.extend(children(n));
    }
    Some(blocked)
}
struct Unit<'t, 'g> {
    s: &'t str,
    package: &'t str,
    types: BTreeMap<&'t str, Vec<Node<'t>>>,
    blocked: BTreeSet<&'t str>,
    sites: Sites<'g>,
}
impl<'t, 'g> Unit<'t, 'g> {
    fn resolve(&self, name: &str, proof: &mut Proof) -> Option<Node<'t>> {
        if self.blocked.contains(name) {
            return None;
        }
        let [t] = self.types.get(name)?.as_slice() else {
            return None;
        };
        if !clean(*t) {
            return None;
        }
        self.sites.id(*t, self.s)?;
        proof.unique.push((self.package.into(), name.into()));
        Some(*t)
    }
    fn construct(&self, c: Node, args: Node) -> Option<bool> {
        // A non-case class additionally requires a proven Scala 3 dialect.
        // Both forms require matching visible Int parameters and absence of companion/shadow.
        if c.kind() != "class_definition" || direct(c, "class_parameters").count() != 1 {
            return None;
        }
        let params = c.child_by_field_name("class_parameters")?;
        let ps: Vec<_> = children(params).collect();
        let xs: Vec<_> = children(args).collect();
        if xs.len() != ps.len()
            || c.child_by_field_name("body")
                .is_some_and(|b| children(b).any(|m| named(m, self.s) == Some("this")))
        {
            return None;
        }
        for (p, x) in ps.into_iter().zip(xs) {
            if p.kind() != "class_parameter"
                || !clean(p)
                || p.child_by_field_name("default_value").is_some()
                || atom(p, "type", self.s) != Some("Int")
                || x.kind() != "integer_literal"
            {
                return None;
            }
            // Avoid Long literals/out-of-range/named arguments: only plain non-negative Int spelling.
            if !text(x, self.s).bytes().all(|b| b.is_ascii_digit())
                || text(x, self.s).parse::<i32>().is_err()
            {
                return None;
            }
        }
        Some(!(0..c.child_count()).any(|i| c.child(i).is_some_and(|x| x.kind() == "case")))
    }
    fn bind(&self, n: Node, r: &Reference) -> Option<(Proof, Edge)> {
        let f = n.child_by_field_name("function")?;
        let args = n.child_by_field_name("arguments")?;
        if f.kind() != "field_expression" || children(args).next().is_some() {
            return None;
        }
        let inner = f.child_by_field_name("value")?;
        let member = atom(f, "field", self.s)?;
        if inner.kind() != "call_expression" {
            return None;
        }
        let fun = inner.child_by_field_name("function")?;
        if r.reference_name != format!("{}().{member}", text(fun, self.s)) {
            return None;
        }
        let caller = method(n, "function_definition")?;
        if self.sites.id(caller, self.s)? != r.from_node_id {
            return None;
        }
        let owner = caller.parent()?.parent()?;
        let mut proof = Proof::default();
        if self.resolve(named(owner, self.s)?, &mut proof)? != owner
            || owner.child_by_field_name("extend").is_some()
        {
            return None;
        }
        let inner_args = inner.child_by_field_name("arguments")?;
        let mut ty = match fun.kind() {
            "field_expression" => {
                let recv = fun.child_by_field_name("value")?;
                if recv.kind() != "identifier" || children(inner_args).next().is_some() {
                    return None;
                }
                let obj = self.resolve(text(recv, self.s), &mut proof)?;
                if obj.kind() != "object_definition" || obj.child_by_field_name("extend").is_some()
                {
                    return None;
                }
                let factory = same_member(obj, atom(fun, "field", self.s)?, self.s)?;
                self.sites.id(factory, self.s)?;
                let ret = factory.child_by_field_name("return_type")?;
                if ret.kind() != "type_identifier" {
                    return None;
                }
                self.resolve(text(ret, self.s), &mut proof)?
            }
            "identifier" => {
                let c = self.resolve(text(fun, self.s), &mut proof)?;
                proof.needs_scala3 = self.construct(c, inner_args)?;
                if self.blocked.contains("Int") {
                    return None;
                }
                proof.absent.push((self.package.into(), "Int".into()));
                c
            }
            _ => return None,
        };
        if !matches!(ty.kind(), "class_definition" | "trait_definition") {
            return None;
        }
        for _ in 0..16 {
            if has_member(ty, member, self.s) {
                let m = same_member(ty, member, self.s)?;
                return Some((proof, edge(r, self.sites.id(m, self.s)?, BASIS)));
            }
            let p = parent(ty)?;
            let nm = text(p, self.s);
            if proof.unique.contains(&(self.package.into(), nm.into())) {
                return None;
            }
            ty = self.resolve(nm, &mut proof)?;
            if !matches!(ty.kind(), "class_definition" | "trait_definition") {
                return None;
            }
        }
        None
    }
}
impl Bridge {
    pub fn scan(&mut self, f: &GraphFile, s: &str) {
        if f.language != "scala" {
            return;
        }
        if !f.path.contains('/')
            && s.lines().any(|l| {
                let v = l.trim_start();
                v.starts_with("//>") || v.starts_with("// using ")
            })
        {
            self.conflicting_directive = true;
        }
        let t = tree("scala", s);
        let package = t.as_ref().and_then(|t| {
            let names: Vec<_> = direct(t.root_node(), "package_clause").collect();
            match names.as_slice() {
                [] => Some(""),
                [n] if n.child_by_field_name("body").is_none() => atom(*n, "name", s),
                _ => None,
            }
        });
        let (Some(t), Some(pkg)) = (t.as_ref(), package) else {
            self.uncertain
                .extend(f.nodes.iter().map(|n| n.name.clone()));
            return;
        };
        let root = t.root_node();
        let mut types = BTreeMap::<_, Vec<_>>::new();
        for n in children(root) {
            if is_type(n) {
                if let Some(v) = named(n, s) {
                    *self.defs.entry((pkg.into(), v.into())).or_default() += 1;
                    types.entry(v).or_default().push(n);
                }
            } else if matches!(
                n.kind(),
                "function_definition"
                    | "function_declaration"
                    | "val_definition"
                    | "var_definition"
            ) {
                if let Some(v) = named(n, s).or_else(|| atom(n, "pattern", s)) {
                    *self.defs.entry((pkg.into(), v.into())).or_default() += 1;
                }
            }
        }
        let Some(blocked) = budgeted_names(root, s) else {
            return;
        };
        let unit = Unit {
            s,
            package: pkg,
            types,
            blocked,
            sites: Sites::new(f, s),
        };
        unit.sites
            .calls(f, s, root, "call_expression", false, |n, r| {
                if let Some(pair) = local::bind(&unit, n, r) {
                    self.proposed.entry(f.path.clone()).or_default().push(pair);
                }
            });
        unit.sites.chains(f, s, root, "call_expression", |n, r| {
            if let Some(e) = unit.bind(n, r) {
                if e.0.needs_scala3 {
                    if f.path.contains('/') {
                        return;
                    }
                    self.may_need_setting = true;
                }
                self.proposed.entry(f.path.clone()).or_default().push(e)
            }
        });
    }
    /// Return the effective version as a derivation input for metadata-only warm edits.
    pub fn dialect(&mut self, dir: &cap_std::fs::Dir) -> anyhow::Result<Vec<u8>> {
        if self.may_need_setting && !self.conflicting_directive {
            self.version = dialect::version(dir)?;
        }
        Ok(self.version.as_deref().unwrap_or("").as_bytes().to_vec())
    }
    pub fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        self.proposed
            .into_iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
            .map(|(p, ps)| {
                (
                    p,
                    ps.into_iter()
                        .filter(|(proof, _)| {
                            (!proof.needs_scala3 || self.version.is_some())
                                && proof.absent.iter().all(|k| {
                                    !self.uncertain.contains(&k.1) && !self.defs.contains_key(k)
                                })
                                && proof.unique.iter().all(|k| {
                                    !self.uncertain.contains(&k.1) && self.defs.get(k) == Some(&1)
                                })
                        })
                        .map(|(proof, mut e)| {
                            if proof.needs_scala3 {
                                e.metadata["scalaVersion"] = serde_json::json!(self.version);
                                e.metadata["sourceSetting"] = "build.sbt:scalaVersion".into();
                            }
                            e
                        })
                        .collect(),
                )
            })
            .collect()
    }
}
