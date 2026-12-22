//! Swift/Kotlin callback fields. Require a callable-typed field, an element invocation,
//! a closure-valued append, and an unambiguous owner or explicit local superclass chain.
use super::*;
type Scope = (String, String, String);
#[derive(Default)]
pub(super) struct Collections {
    classes: BTreeMap<Scope, Vec<Class>>,
    sites: Vec<Site>,
}
struct Class {
    file: String,
    base: Option<String>,
    fields: BTreeMap<String, bool>,
}
struct Site {
    owner: Scope,
    file: String,
    id: String,
    field: String,
    at: (u32, u32),
    dispatch: bool,
}
fn is(n: Node, kinds: &[&str]) -> bool {
    kinds.contains(&n.kind())
}
fn desc(n: Node, kind: &str) -> bool {
    let mut hit = false;
    visit(n, |c| hit |= c.kind() == kind);
    hit
}
fn single(n: Node) -> Option<Node> {
    let mut it = children(n);
    let first = it.next()?;
    it.next().is_none().then_some(first)
}
fn prefix<'s>(n: Node, src: &'s str) -> Option<&'s str> {
    let s = text(n, src);
    (n.kind() == "simple_identifier" && crate::resolution::ident(s)).then_some(s)
}
fn named<'s>(n: Node, src: &'s str) -> Option<&'s str> {
    let p = field(n, "name").or_else(|| first(n, "variable_declaration"))?;
    let name = if matches!(p.kind(), "pattern" | "variable_declaration") {
        children(p).find(|v| v.kind() == "simple_identifier")?
    } else {
        p
    };
    prefix(name, src)
}
fn nav<'a>(n: Node<'a>, src: &str) -> Option<(Node<'a>, Node<'a>)> {
    if n.kind() != "navigation_expression" {
        return None;
    }
    let target = field(n, "target").or_else(|| children(n).next())?;
    let suffix = field(n, "suffix").or_else(|| first(n, "navigation_suffix"))?;
    let ident = single(suffix)?;
    (ident.kind() == "simple_identifier" && !text(suffix, src).contains('?'))
        .then_some((target, ident))
}
fn receiver<'s>(n: Node, src: &'s str) -> Option<(&'s str, bool)> {
    if let Some(s) = prefix(n, src) {
        return Some((s, false));
    }
    let (owner, id) = nav(n, src)?;
    matches!(text(owner, src), "self" | "this").then(|| (text(id, src), true))
}
fn member_call<'a, 's>(n: Node<'a>, src: &'s str) -> Option<(Node<'a>, &'s str, Node<'a>)> {
    if n.kind() != "call_expression" {
        return None;
    }
    let mut ch = children(n);
    let callee = ch.next()?;
    let suffix = ch.next()?;
    if suffix.kind() != "call_suffix" || ch.next().is_some() {
        return None;
    }
    let (target, method) = nav(callee, src)?;
    Some((target, text(method, src), suffix))
}
fn lambda(suffix: Node) -> Option<Node> {
    let first = single(suffix)?;
    match first.kind() {
        "lambda_literal" => Some(first),
        "annotated_lambda" => single(first).filter(|n| n.kind() == "lambda_literal"),
        _ => None,
    }
}
fn statement(l: Node) -> Option<Node> {
    single(first(l, "statements")?)
}
fn invoked(n: Node, token: &str, src: &str) -> bool {
    if n.kind() != "call_expression" {
        return false;
    }
    let mut it = children(n);
    let Some(item) = it.next() else { return false };
    let Some(suffix) = it.next() else {
        return false;
    };
    item.kind() == "simple_identifier"
        && text(item, src) == token
        && it.next().is_none()
        && first(suffix, "value_arguments").is_some()
}
fn closure_append(s: Node, known: &BTreeSet<String>, src: &str) -> bool {
    if lambda(s).is_some() {
        return true;
    }
    let Some(args) = first(s, "value_arguments") else {
        return false;
    };
    let Some(v) = single(args).filter(|a| a.kind() == "value_argument") else {
        return false;
    };
    let Some(value) = field(v, "value").or_else(|| single(v)) else {
        return false;
    };
    value.kind() == "lambda_literal" || prefix(value, src).is_some_and(|s| known.contains(s))
}
fn method_name<'s>(n: Node, src: &'s str) -> Option<&'s str> {
    let id = field(n, "name").or_else(|| first(n, "simple_identifier"))?;
    prefix(id, src)
}
fn simple_type(n: Node, src: &str) -> Option<String> {
    let mut ids = Vec::new();
    visit(n, |x| {
        if x.kind() == "type_identifier" {
            ids.push(text(x, src));
        }
    });
    if let [s] = ids.as_slice() {
        return crate::resolution::ident(s).then(|| s.to_string());
    }
    None
}
fn owned_nodes(n: Node, mut f: impl FnMut(Node)) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        f(n);
        if !is(
            n,
            &[
                "lambda_literal",
                "function_declaration",
                "class_declaration",
                "object_literal",
            ],
        ) {
            stack.extend(children(n));
        }
    }
}
fn class_scope(file: &GraphFile, root: Node, src: &str) -> String {
    let dir = Path::new(&file.path)
        .parent()
        .and_then(Path::to_str)
        .unwrap_or("");
    let package = first(root, "package_header")
        .map(|n| text(n, src))
        .unwrap_or("");
    format!("{dir}\0{package}")
}
use std::path::Path;
impl Collections {
    pub(super) fn scan(&mut self, file: &GraphFile, src: &str, root: Node) {
        let scope = class_scope(file, root, src);
        for cl in children(root).filter(|n| n.kind() == "class_declaration") {
            let Some(cn) = field(cl, "name").or_else(|| first(cl, "type_identifier")) else {
                continue;
            };
            let name = text(cn, src);
            let key = (file.language.clone(), scope.clone(), name.into());
            let Some(body) = field(cl, "body").or_else(|| first(cl, "class_body")) else {
                continue;
            };
            let bases = children(cl)
                .filter(|n| is(*n, &["inheritance_specifier", "delegation_specifier"]))
                .collect::<Vec<_>>();
            let base = match bases.as_slice() {
                [one] => simple_type(*one, src),
                _ => None,
            };
            let mut fields = BTreeMap::new();
            for v in children(body).filter(|n| n.kind() == "property_declaration") {
                let Some(id) = named(v, src) else { continue };
                let ty = first(v, "type_annotation").or_else(|| first(v, "variable_declaration"));
                let callable = ty.is_some_and(|t| {
                    (desc(t, "array_type") || desc(t, "user_type")) && desc(t, "function_type")
                });
                if fields.insert(id.into(), callable).is_some() {
                    fields.insert(id.into(), false);
                }
            }
            self.classes.entry(key.clone()).or_default().push(Class {
                file: file.path.clone(),
                base,
                fields,
            });
            for fun in children(body).filter(|n| n.kind() == "function_declaration") {
                let Some(name) = method_name(fun, src) else {
                    continue;
                };
                let Some(n) = method(file, &key.2, name, point(fun, src).0) else {
                    continue;
                };
                let Some(b) = field(fun, "body").or_else(|| first(fun, "function_body")) else {
                    continue;
                };
                let mut known = BTreeSet::new();
                let mut shadow = BTreeSet::new();
                let mut params = children(fun)
                    .filter(|n| n.kind() == "parameter")
                    .collect::<Vec<_>>();
                if let Some(ps) = first(fun, "function_value_parameters") {
                    params.extend(children(ps).filter(|n| n.kind() == "parameter"));
                }
                for p in params {
                    let id = children(p)
                        .filter(|n| n.kind() == "simple_identifier")
                        .last();
                    if let Some(id) = id {
                        let name = text(id, src);
                        shadow.insert(name.to_string());
                        if desc(p, "function_type") {
                            known.insert(name.to_string());
                        }
                    }
                }
                owned_nodes(b, |site| {
                    if site.kind() == "property_declaration" {
                        if let Some(id) = named(site, src) {
                            let value = field(site, "value").or_else(|| children(site).last());
                            if value.is_some_and(|v| v.kind() == "lambda_literal") {
                                known.insert(id.into());
                            }
                            if value.is_none_or(|v| text(v, src) != id) {
                                shadow.insert(id.to_string());
                            }
                        }
                    }
                });
                owned_nodes(b, |site| {
                    let Some((recv, m, suf)) = member_call(site, src) else {
                        return;
                    };
                    let Some((field, explicit)) = receiver(recv, src) else {
                        return;
                    };
                    if !explicit && shadow.contains(field) {
                        return;
                    }
                    let implicit = if file.language == "swift" { "$0" } else { "it" };
                    let dispatch = match m {
                        "forEach"
                            if lambda(suf)
                                .and_then(statement)
                                .is_some_and(|call| invoked(call, implicit, src)) =>
                        {
                            true
                        }
                        "append" | "add" if closure_append(suf, &known, src) => false,
                        "write"
                            if lambda(suf)
                                .and_then(statement)
                                .and_then(|call| member_call(call, src))
                                .is_some_and(|(r, m, s)| {
                                    text(r, src) == implicit
                                        && matches!(m, "append" | "add")
                                        && closure_append(s, &known, src)
                                }) =>
                        {
                            false
                        }
                        _ => return,
                    };
                    self.sites.push(Site {
                        owner: key.clone(),
                        file: file.path.clone(),
                        id: n.id.clone(),
                        field: field.into(),
                        at: point(site, src),
                        dispatch,
                    });
                });
            }
        }
    }
    fn defining_field(&self, site: &Site, covered: &BTreeSet<&str>) -> Option<Scope> {
        let mut owner = site.owner.clone();
        let mut seen = BTreeSet::new();
        while seen.len() < 32 && seen.insert(owner.clone()) {
            let [cl] = self.classes.get(&owner)?.as_slice() else {
                return None;
            };
            if covered.contains(cl.file.as_str()) {
                return None;
            }
            if let Some(callable) = cl.fields.get(&site.field) {
                return callable.then_some(owner);
            }
            owner.2 = cl.base.clone()?;
        }
        None
    }
    pub(super) fn apply(self, covered: &BTreeSet<&str>, out: &mut BTreeMap<String, Vec<Edge>>) {
        let mut producers: BTreeMap<_, Vec<&Site>> = BTreeMap::new();
        let mut dispatch = Vec::new();
        for s in &self.sites {
            if covered.contains(s.file.as_str()) {
                continue;
            }
            let Some(c) = self.defining_field(s, covered) else {
                continue;
            };
            let key = (c, s.field.as_str());
            if s.dispatch {
                dispatch.push((key, s));
            } else {
                producers.entry(key).or_default().push(s);
            }
        }
        for (key, s) in dispatch {
            let Some(regs) = producers.get(&key) else {
                continue;
            };
            if regs.len() > 64 {
                continue;
            }
            let mut seen = BTreeSet::new();
            for r in regs {
                if r.id != s.id && seen.insert(&r.id) {
                    emit(
                        out,
                        &s.file,
                        &s.id,
                        &r.id,
                        s.at,
                        serde_json::json!({"synthesizedBy":"closure-collection","field":s.field,"registeredAt":format!("{}:{}",r.file,r.at.0)}),
                    );
                }
            }
        }
    }
}
