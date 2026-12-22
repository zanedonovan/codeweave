use super::*;
use crate::factory_sites::{children as kids, exact_one, text};
use tree_sitter::Node;
#[derive(Clone)]
enum Expr {
    Declared(String),
    Static(String, String),
    Free(String),
    Member(Box<Expr>, String, bool),
    Unique(String),
    Bound(Box<Expr>, Option<String>, Shape),
}
fn id<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    matches!(
        n.kind(),
        "identifier" | "type_identifier" | "field_identifier" | "namespace_identifier"
    )
    .then(|| text(n, s))
}
fn fld<'n>(n: Node<'n>, k: &str) -> Option<Node<'n>> {
    n.child_by_field_name(k)
}
fn arg_kind(n: Node, s: &str) -> Option<Vec<Arg>> {
    kids(n)
        .map(|a| {
            (a.kind() == "string_literal"
                && text(a, s).starts_with('"')
                && kids(a).all(|p| p.kind() == "string_content"))
            .then_some(Arg::StringRef)
        })
        .collect()
}
type Locals = Map<String, Expr>;
fn expr(n: Node, s: &str, locals: &Locals) -> Option<Expr> {
    if n.kind() == "identifier" {
        return locals.get(text(n, s)).cloned();
    }
    if n.kind() != "call_expression" || kids(fld(n, "arguments")?).next().is_some() {
        return None;
    }
    let head = fld(n, "function")?;
    match head.kind() {
        "identifier" => {
            let k = id(head, s)?;
            (!locals.contains_key(k)).then(|| Expr::Free(k.into()))
        }
        "qualified_identifier" => {
            let c = id(fld(head, "scope")?, s)?;
            if locals.contains_key(c) {
                return None;
            }
            let v = fld(head, "name")?;
            if c == "std"
                && v.kind() == "template_function"
                && id(fld(v, "name")?, s) == Some("make_unique")
            {
                let d = exact_one(kids(fld(v, "arguments")?))?;
                if d.kind() != "type_descriptor" || kids(d).count() != 1 {
                    return None;
                }
                let t = id(fld(d, "type")?, s)?;
                if locals.contains_key(t) {
                    return None;
                }
                return Some(Expr::Unique(t.into()));
            }
            Some(Expr::Static(c.into(), id(v, s)?.into()))
        }
        "field_expression" => {
            let var = fld(head, "argument")?;
            if var.kind() != "identifier" {
                return None;
            }
            let base = locals.get(id(var, s)?)?;
            // Never copy an unbounded chain through successive auto declarations.
            if !matches!(base, Expr::Declared(_)) {
                return None;
            }
            Some(Expr::Member(
                Box::new(base.clone()),
                id(fld(head, "field")?, s)?.into(),
                text(fld(head, "operator")?, s) == "->",
            ))
        }
        _ => None,
    }
}
/// A tiny straight-line proof, not dataflow across arbitrary C++ syntax. Each
/// variable is introduced once and anchored to a single typed initializer.
fn bind(n: Node, s: &str, locals: &mut Locals) -> Option<()> {
    if locals.len() >= 256 {
        return None;
    }
    let typ = fld(n, "type")?;
    let decl = fld(n, "declarator")?;
    if kids(n).count() != 2 {
        return None;
    }
    if decl.kind() == "identifier" {
        let t = id(typ, s)?;
        if locals.contains_key(t) {
            return None;
        }
        if locals
            .insert(id(decl, s)?.into(), Expr::Declared(t.into()))
            .is_some()
        {
            return None;
        }
        return Some(());
    }
    if decl.kind() != "init_declarator" {
        return None;
    }
    let lhs = fld(decl, "declarator")?;
    let (name, shape) = match lhs.kind() {
        "identifier" => (id(lhs, s)?, Shape::Value),
        "reference_declarator"
            if text(lhs, s).trim_start().starts_with('&')
                && !text(lhs, s).trim_start().starts_with("&&") =>
        {
            (id(exact_one(kids(lhs))?, s)?, Shape::Reference)
        }
        _ => return None,
    };
    if locals.contains_key(name) {
        return None;
    }
    let annotation = if typ.kind() == "placeholder_type_specifier" && text(typ, s) == "auto" {
        None
    } else {
        let t = id(typ, s)?;
        if locals.contains_key(t) {
            return None;
        }
        Some(t.into())
    };
    let val = expr(fld(decl, "value")?, s, locals)?;
    if matches!(val, Expr::Bound(..) | Expr::Declared(_)) {
        return None;
    }
    locals.insert(name.into(), Expr::Bound(Box::new(val), annotation, shape));
    Some(())
}
pub(super) struct Call {
    pub(super) from: String,
    pub(super) method: String,
    pub(super) line: u32,
    pub(super) col: u32,
    recv: Expr,
    arrow: bool,
    args: Vec<Arg>,
}
pub(super) fn calls(f: &GraphFile, root: Node, s: &str) -> Vec<Call> {
    let mut sites: Map<_, Vec<_>> = Map::new();
    for (i, b) in crate::lexical::reference_positions(
        s,
        f.references
            .iter()
            .enumerate()
            .filter(|(_, r)| r.reference_kind == "calls"),
    ) {
        sites.entry(b).or_default().push(&f.references[i]);
    }
    let mut anchors: Map<_, Vec<_>> = Map::new();
    for (i, b) in crate::lexical::positioned_offsets(
        s,
        f.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.kind == "function")
            .map(|(i, n)| (i, n.start_line, n.start_column)),
    ) {
        let n = &f.nodes[i];
        anchors
            .entry((b, n.qualified_name.as_str()))
            .or_default()
            .push(n);
    }
    let mut out = vec![];
    for fun in kids(root).filter(|n| n.kind() == "function_definition") {
        let Some(d) = fld(fun, "declarator").filter(|d| d.kind() == "function_declarator") else {
            continue;
        };
        let Some(n) = fld(d, "declarator").filter(|n| n.kind() == "identifier") else {
            continue;
        };
        if fld(d, "parameters").is_none_or(|q| kids(q).next().is_some()) {
            continue;
        }
        let Some(owner) = anchors
            .get(&(fun.start_byte(), text(n, s)))
            .and_then(|v| one(v))
        else {
            continue;
        };
        let mut locals = Map::new();
        let Some(body) = fld(fun, "body") else {
            continue;
        };
        for a in kids(body) {
            match a.kind() {
                "declaration" => {
                    if bind(a, s, &mut locals).is_none() {
                        break;
                    }
                }
                "expression_statement" => {
                    let Some(call) = exact_one(kids(a)).filter(|n| n.kind() == "call_expression")
                    else {
                        break;
                    };
                    let Some((recv, m, arrow, args)) = (|| {
                        let sel = fld(call, "function")?;
                        if sel.kind() != "field_expression" {
                            return None;
                        }
                        let recv = expr(fld(sel, "argument")?, s, &locals)?;
                        let op = text(fld(sel, "operator")?, s);
                        if !matches!(op, "." | "->") {
                            return None;
                        };
                        Some((
                            recv,
                            id(fld(sel, "field")?, s)?,
                            op == "->",
                            arg_kind(fld(call, "arguments")?, s)?,
                        ))
                    })() else {
                        break;
                    };
                    if let Some(v) = sites.get(&call.start_byte()) {
                        let suf = format!(".{m}");
                        if let Some(r) = exact_one(v.iter().filter(|r| {
                            r.from_node_id == owner.id && r.reference_name.ends_with(&suf)
                        })) {
                            out.push(Call {
                                from: r.from_node_id.clone(),
                                method: m.into(),
                                line: r.line,
                                col: r.column,
                                recv,
                                args,
                                arrow,
                            });
                        }
                    }
                    // Arbitrary code can reassign an escaped local. Retain only the witnessed
                    // first expression in a straight-line block.
                    break;
                }
                _ => break,
            }
        }
    }
    out
}
fn member<'h>(h: &'h Header, c: &str, m: &str, static_: bool) -> Option<&'h Decl> {
    let d = one(h.classes.get(c)?.get(m)?)?;
    (d.public && d.static_ == static_).then_some(d)
}
fn access(t: &Ty, arrow: bool) -> bool {
    matches!(t.shape, Shape::Pointer | Shape::Unique) == arrow
}
impl Expr {
    fn resolve<'b>(&self, h: &Header, body: &impl Fn(&str, &Sig) -> Option<&'b str>) -> Option<Ty> {
        let (q, d) = match self {
            Expr::Declared(c) => {
                h.classes.get(c)?;
                return Some(Ty {
                    name: c.clone(),
                    shape: Shape::Value,
                });
            }
            Expr::Unique(c) => {
                h.classes.get(c)?;
                return h.standards.contains("memory").then(|| Ty {
                    name: c.clone(),
                    shape: Shape::Unique,
                });
            }
            Expr::Bound(e, want, shape) => {
                let mut t = e.resolve(h, body)?;
                if want.as_ref().is_some_and(|x| {
                    x != &t.name || matches!(t.shape, Shape::Pointer | Shape::Unique)
                }) {
                    return None;
                }
                if *shape == Shape::Reference && t.shape != Shape::Reference {
                    return None;
                }
                if *shape == Shape::Value && t.shape == Shape::Reference {
                    t.shape = Shape::Value
                }
                return Some(t);
            }
            Expr::Free(f) => (f.clone(), one(h.free.get(f)?)?),
            Expr::Static(c, f) => (format!("{c}::{f}"), member(h, c, f, true)?),
            Expr::Member(e, m, arrow) => {
                let t = e.resolve(h, body)?;
                if !access(&t, *arrow) {
                    return None;
                }
                (format!("{}::{m}", t.name), member(h, &t.name, m, false)?)
            }
        };
        if !d.sig.args.is_empty() {
            return None;
        }
        body(&q, &d.sig)?;
        h.classes.get(&d.sig.result.name)?;
        Some(d.sig.result.clone())
    }
}
impl Call {
    pub(super) fn target<'h, 'b>(
        &self,
        h: &'h Header,
        body: &impl Fn(&str, &Sig) -> Option<&'b str>,
    ) -> Option<(&'h Decl, String, bool)> {
        if matches!(self.recv, Expr::Declared(_)) {
            return None;
        }
        let t = self.recv.resolve(h, body)?;
        if !access(&t, self.arrow) {
            return None;
        }
        let d = member(h, &t.name, &self.method, false)?;
        let string = self.args.contains(&Arg::StringRef);
        if d.sig.args != self.args || (string && !h.standards.contains("string")) {
            return None;
        }
        Some((d, t.name, string || t.shape == Shape::Unique))
    }
}
