//! One closed Kotlin form: default-package final classes, a unique direct
//! companion factory returning its owner, and an ordinary zero-argument member.
//! Compilers own overloads, imports, inheritance, aliases and type inference.
use super::{child, ident, kids, point, txt, Ast, BTreeMap, BTreeSet, Edge, GraphFile};
#[derive(Default)]
pub(super) struct Companion {
    names: BTreeMap<String, usize>,
    proposed: Vec<(String, Vec<String>, Edge)>,
}
fn named<'s>(n: Ast, kind: &str, s: &'s str) -> Option<&'s str> {
    let t = txt(child(n, kind)?, s);
    ident(t).then_some(t)
}
fn plain_class(n: Ast) -> bool {
    n.kind() == "class_declaration"
        && n.child(0).is_some_and(|x| x.kind() == "class")
        && kids(n).all(|x| matches!(x.kind(), "class_body" | "type_identifier"))
}
fn args(n: Ast<'_>) -> Option<Vec<Ast<'_>>> {
    if n.kind() != "call_expression" || n.named_child_count() != 2 {
        return None;
    }
    let c = child(n, "call_suffix")?;
    let a = child(c, "value_arguments")?;
    if c.named_child_count() != 1 {
        return None;
    }
    kids(a)
        .map(|p| {
            if p.kind() == "value_argument" && p.named_child_count() == 1 {
                p.named_child(0)
            } else {
                None
            }
        })
        .collect()
}
fn parts<'t, 's>(n: Ast<'t>, s: &'s str) -> Option<(Ast<'t>, &'s str)> {
    let nav = n.named_child(0)?;
    if nav.kind() != "navigation_expression" || nav.named_child_count() != 2 {
        return None;
    }
    let suffix = nav.named_child(1)?;
    if suffix.kind() != "navigation_suffix"
        || suffix.child_count() != 2
        || suffix.child(0)?.kind() != "."
    {
        return None;
    }
    Some((nav.named_child(0)?, named(suffix, "simple_identifier", s)?))
}
fn ctor<'s>(n: Ast, s: &'s str) -> Option<&'s str> {
    if !args(n)?.is_empty() {
        return None;
    }
    let name = n.named_child(0)?;
    (name.kind() == "simple_identifier" && ident(txt(name, s))).then(|| txt(name, s))
}
fn methods<'t>(body: Ast<'t>, name: &str, s: &str) -> Vec<Ast<'t>> {
    kids(body)
        .filter(|c| {
            c.kind() == "function_declaration" && named(*c, "simple_identifier", s) == Some(name)
        })
        .collect()
}
fn clean_fn(n: Ast) -> bool {
    kids(n).all(|c| {
        matches!(
            c.kind(),
            "simple_identifier" | "function_value_parameters" | "user_type" | "function_body"
        )
    }) && child(n, "function_body").is_some()
}
fn anchor<'a>(g: &'a GraphFile, n: Ast, s: &str, name: &str) -> Option<&'a str> {
    let pos = point(n, s);
    let mut a = g
        .nodes
        .iter()
        .filter(|x| x.kind == "method" && x.name == name && (x.start_line, x.start_column) == pos);
    let id = a.next()?.id.as_str();
    a.next().is_none().then_some(id)
}
impl Companion {
    pub(super) fn census(&mut self, g: &GraphFile) {
        for n in &g.nodes {
            if n.name == n.qualified_name
                && !matches!(n.kind.as_str(), "file" | "import" | "namespace")
            {
                *self.names.entry(n.name.clone()).or_default() += 1;
            }
        }
    }
    pub(super) fn scan(&mut self, g: &GraphFile, root: Ast, s: &str) {
        // Files with imports, extension declarations, properties, or top-level
        // functions can shadow a type/constructor. No inference in those files.
        if root.named_child_count() > 256 || g.nodes.len() > 2048 {
            return;
        }
        let mut classes = BTreeMap::new();
        for n in kids(root) {
            if !plain_class(n)
                || child(n, "class_body").is_some_and(|b| b.named_child_count() > 128)
            {
                return;
            }
            let Some(name) = named(n, "type_identifier", s) else {
                return;
            };
            if classes.insert(name, n).is_some() {
                return;
            }
        }
        for caller_class in classes.values().copied() {
            let Some(b) = child(caller_class, "class_body") else {
                continue;
            };
            if !kids(b).all(|x| x.kind() == "function_declaration") {
                continue;
            }
            for fun in kids(b).filter(|n| clean_fn(*n)) {
                let Some((required, edge)) = proposal(g, s, fun, b, &classes) else {
                    continue;
                };
                self.proposed.push((g.path.clone(), required, edge));
            }
        }
    }
    pub(super) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut out = BTreeMap::new();
        for (p, names, e) in self.proposed {
            if !covered.contains(p.as_str()) && names.iter().all(|n| self.names.get(n) == Some(&1))
            {
                out.entry(p).or_insert_with(Vec::new).push(e);
            }
        }
        out
    }
}
fn proposal(
    g: &GraphFile,
    s: &str,
    fun: Ast,
    caller_body: Ast,
    classes: &BTreeMap<&str, Ast>,
) -> Option<(Vec<String>, Edge)> {
    if child(fun, "function_value_parameters")?.named_child_count() != 0 {
        return None;
    }
    let body = child(fun, "function_body")?;
    if body.child(0)?.kind() != "{" || body.child_count() != 3 {
        return None;
    }
    let statements = child(body, "statements")?;
    if statements.named_child_count() != 1 {
        return None;
    }
    let outer = statements.named_child(0)?;
    if !args(outer)?.is_empty() {
        return None;
    }
    let (inner, leaf) = parts(outer, s)?;
    let (recv, factory) = parts(inner, s)?;
    if recv.kind() != "simple_identifier" {
        return None;
    }
    let class_name = txt(recv, s);
    let owner = *classes.get(class_name)?;
    let owner_body = child(owner, "class_body")?;
    let mut comp = kids(owner_body).filter(|p| p.kind() == "companion_object");
    let companion = comp.next()?;
    if comp.next().is_some()
        || companion.named_child_count() != 1
        || !kids(owner_body)
            .all(|x| matches!(x.kind(), "companion_object" | "function_declaration"))
    {
        return None;
    }
    let cb = child(companion, "class_body")?;
    if cb.named_child_count() > 128 || !kids(cb).all(|x| x.kind() == "function_declaration") {
        return None;
    }
    let mf = methods(cb, factory, s);
    let [f] = mf.as_slice() else {
        return None;
    };
    if !clean_fn(*f)
        || !methods(owner_body, factory, s).is_empty()
        || !methods(caller_body, class_name, s).is_empty()
    {
        return None;
    }
    let return_t = child(*f, "user_type")?;
    if txt(return_t, s) != class_name {
        return None;
    }
    let result = child(*f, "function_body")?;
    if result.child_count() != 2
        || result.child(0)?.kind() != "="
        || ctor(result.child(1)?, s)? != class_name
    {
        return None;
    }
    let fp = child(*f, "function_value_parameters")?;
    let actual = args(inner)?;
    if fp.named_child_count() != actual.len() || actual.len() > 1 {
        return None;
    }
    let mut required = vec![
        class_name.to_owned(),
        named(caller_body.parent()?, "type_identifier", s)?.into(),
    ];
    if let Some(a) = actual.first() {
        let constructor = ctor(*a, s)?;
        let arg_class = *classes.get(constructor)?;
        let p = fp.named_child(0)?;
        if p.kind() != "parameter"
            || p.named_child_count() != 2
            || txt(child(p, "user_type")?, s) != constructor
            || !methods(caller_body, constructor, s).is_empty()
            || child(arg_class, "class_body").is_some()
        {
            return None;
        }
        required.push(constructor.into());
    }
    let mt = methods(owner_body, leaf, s);
    let [target] = mt.as_slice() else {
        return None;
    };
    if !clean_fn(*target) || child(*target, "function_value_parameters")?.named_child_count() != 0 {
        return None;
    }
    let caller = named(fun, "simple_identifier", s)?;
    let (line, col) = point(outer, s);
    Some((
        required,
        Edge {
            source: anchor(g, fun, s, caller)?.to_owned(),
            target: anchor(g, *target, s, leaf)?.to_owned(),
            kind: "calls".into(),
            line: Some(line),
            column: Some(col),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"evidence":"kotlin-local-companion-result","receiverType":class_name,"factory":factory,"runtimeVerified":false}),
        },
    ))
}
