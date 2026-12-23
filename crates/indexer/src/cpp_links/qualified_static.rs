//! Direct named namespace/class calls with aggregate integer literals. This is a
//! source-level proof, not an overload resolver or a model of compiler flags.
use super::{
    emit,
    scan::{field, kids, point, text},
    Unit,
};
use crate::{
    cpp_includes::directive,
    factory_sites::exact_one,
    member_evidence::Anchors,
    resolution::{ident, norm},
};
use cg_core::{Edge, GraphFile};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use tree_sitter::Node;

#[derive(Clone, PartialEq, Eq)]
struct Sig {
    qname: String,
    input: String,
    result: String,
}
struct Decl {
    sig: Sig,
    width: usize,
}
struct Def {
    sig: Sig,
    id: String,
}
struct Site {
    qname: String,
    width: usize,
    from: String,
    line: u32,
    column: u32,
}
#[derive(Default)]
pub(super) struct Facts {
    decls: Vec<Decl>,
    defs: Vec<Def>,
    calls: Vec<Site>,
    header: Option<String>,
}
// Retain punctuation, drop only actual tree-sitter comment extras. This
// admits a small grammar without normalizing qualifiers, defaults or casts.
fn words<'s>(n: Node, s: &'s str) -> Option<Vec<&'s str>> {
    if n.end_byte() - n.start_byte() > 4096 {
        return None;
    }
    let mut out = vec![];
    let mut todo = vec![n];
    while let Some(t) = todo.pop() {
        if t.is_extra() {
            continue;
        }
        if t.child_count() == 0 {
            out.push(text(t, s));
        } else {
            for j in (0..t.child_count()).rev() {
                todo.push(t.child(j)?);
            }
        }
        if out.len() + todo.len() > 256 {
            return None;
        }
    }
    Some(out)
}
fn ns<'a, 's>(n: Node<'a>, s: &'s str) -> Option<(&'s str, Node<'a>)> {
    (n.kind() == "namespace_definition").then_some(())?;
    let name = field(n, "name")?;
    let body = field(n, "body")?;
    (name.kind() == "namespace_identifier" && kids(n).eq([name, body]))
        .then(|| (text(name, s), body))
}
fn header(n: Node, s: &str) -> Option<Vec<Decl>> {
    let (space, body) = ns(n, s)?;
    let c = exact_one(kids(body))?;
    if c.kind() != "class_specifier" {
        return None;
    }
    let cn = field(c, "name")?;
    let cb = field(c, "body")?;
    if !kids(c).eq([cn, cb]) {
        return None;
    }
    let class = text(cn, s);
    let mut public = false;
    let mut aggregates = BTreeMap::new();
    let mut methods = BTreeMap::new();
    for x in kids(cb) {
        if x.kind() == "access_specifier" {
            public = text(x, s) == "public";
            continue;
        }
        if x.kind() != "field_declaration" || !public {
            return None;
        }
        let ty = field(x, "type")?;
        if ty.kind() == "struct_specifier" {
            let name = field(ty, "name")?;
            let fields = field(ty, "body")?;
            if !kids(ty).eq([name, fields]) || !kids(x).eq([ty]) {
                return None;
            }
            let mut seen = BTreeSet::new();
            for f in kids(fields) {
                let w = words(f, s)?;
                let ["int", key, ";"] = w.as_slice() else {
                    return None;
                };
                if !ident(key) || !seen.insert(*key) {
                    return None;
                }
            }
            if aggregates.insert(text(name, s), seen.len()).is_some() {
                return None;
            }
        } else {
            let w = words(x, s)?;
            let ["static", res, method, "(", "const", input, "&", param, ")", ";"] = w.as_slice()
            else {
                return None;
            };
            if ![res, method, input, param].iter().all(|v| ident(v))
                || methods.insert(*method, (*input, *res)).is_some()
            {
                return None;
            }
        }
    }
    methods
        .into_iter()
        .map(|(name, (input, result))| {
            aggregates.get(result)?;
            Some(Decl {
                sig: Sig {
                    qname: format!("{space}::{class}::{name}"),
                    input: input.into(),
                    result: result.into(),
                },
                width: *aggregates.get(input)?,
            })
        })
        .collect()
}
fn definition(n: Node, s: &str, space: &str, a: &Anchors) -> Option<Def> {
    if n.kind() != "function_definition" {
        return None;
    }
    let ty = field(n, "type")?;
    let d = field(n, "declarator")?;
    let b = field(n, "body")?;
    if !kids(n).eq([ty, d, b]) {
        return None;
    }
    let t = words(ty, s)?;
    let w = words(d, s)?;
    let [owner, "::", result] = t.as_slice() else {
        return None;
    };
    let [class, "::", method, "(", "const", input, "&", param, ")"] = w.as_slice() else {
        return None;
    };
    if owner != class
        || ![class, method, input, result, param]
            .iter()
            .all(|v| ident(v))
    {
        return None;
    }
    let qname = format!("{space}::{class}::{method}");
    let target = a.symbol(n, "method", method)?;
    (target.qualified_name == qname).then(|| Def {
        sig: Sig {
            qname,
            input: (*input).into(),
            result: (*result).into(),
        },
        id: target.id.clone(),
    })
}
// Inspect only the first initializer/return/expression of a simple nullary
// free function. Earlier aliases, local classes, lambdas and shadowing cannot
// silently change the target of an apparently qualified call.
fn call(n: Node, s: &str, a: &Anchors) -> Option<Site> {
    if n.kind() != "function_definition" {
        return None;
    }
    let ty = field(n, "type")?;
    let fun = field(n, "declarator")?;
    let body = field(n, "body")?;
    if !kids(n).eq([ty, fun, body]) || ty.kind() != "primitive_type" {
        return None;
    }
    let w = words(fun, s)?;
    let [caller, "(", ")"] = w.as_slice() else {
        return None;
    };
    let owner = a.symbol(n, "function", caller)?;
    let stmt = kids(body).next()?;
    let mut local = None;
    let call = match stmt.kind() {
        "declaration" => {
            let d = field(stmt, "declarator")?;
            let ty = field(stmt, "type")?;
            if ty.kind() != "placeholder_type_specifier"
                || text(ty, s) != "auto"
                || !kids(stmt)
                    .filter(|x| !(x.kind() == "type_qualifier" && text(*x, s) == "const"))
                    .eq([ty, d])
            {
                return None;
            }
            let name = field(d, "declarator")?;
            if name.kind() != "identifier" {
                return None;
            }
            local = Some(text(name, s));
            field(d, "value")?
        }
        "return_statement" | "expression_statement" => exact_one(kids(stmt))?,
        _ => return None,
    };
    if call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function")?;
    let w = words(callee, s)?;
    let [space, "::", class, "::", method] = w.as_slice() else {
        return None;
    };
    if ![space, class, method].iter().all(|v| ident(v)) || local == Some(*space) {
        return None;
    }
    let init = exact_one(kids(field(call, "arguments")?))?;
    if init.kind() != "initializer_list" {
        return None;
    }
    let mut width = 0;
    for lit in kids(init) {
        let t = text(lit, s);
        if lit.kind() != "number_literal"
            || t.len() > 10
            || !t.bytes().all(|v| v.is_ascii_digit())
            || t.len() > 1 && t.starts_with('0')
            || t.parse::<i32>().is_err()
        {
            return None;
        }
        width += 1;
    }
    let (line, column) = point(callee, s);
    Some(Site {
        qname: format!("{space}::{class}::{method}"),
        width,
        from: owner.id.clone(),
        line,
        column,
    })
}
pub(super) fn facts(g: &GraphFile, s: &str, root: Node) -> Facts {
    let mut f = Facts::default();
    if root.has_error() || !g.diagnostics.is_empty() {
        return f;
    }
    let mut direct = kids(root);
    let Some(first) = direct.next() else { return f };
    let head = if first.kind() == "preproc_call"
        && text(first, s)
            .split_ascii_whitespace()
            .eq(["#pragma", "once"])
    {
        direct.next()
    } else {
        Some(first)
    };
    let Some(head) = head else { return f };
    if head.kind() == "namespace_definition" && direct.next().is_none() {
        f.decls = header(head, s).unwrap_or_default();
        return f;
    }
    let Some(i) = directive(head, s).filter(|i| i.quoted) else {
        return f;
    };
    let Some(header) = Path::new(&g.path)
        .parent()
        .and_then(|p| norm(&p.join(i.spelling)))
    else {
        return f;
    };
    f.header = Some(header);
    let Some(n) = exact_one(kids(root).skip(1)) else {
        return f;
    };
    let a = Anchors::new(g, s);
    if let Some((space, b)) = ns(n, s) {
        if let Some(d) = exact_one(kids(b)).and_then(|d| definition(d, s, space, &a)) {
            f.defs.push(d)
        }
    } else if let Some(c) = call(n, s, &a) {
        f.calls.push(c)
    }
    f
}
pub(super) fn apply(
    units: &BTreeMap<String, Unit>,
    counts: &BTreeMap<String, usize>,
    covered: &BTreeSet<&str>,
    headers: &BTreeSet<(String, String)>,
    out: &mut BTreeMap<String, Vec<Edge>>,
) {
    let mut bodies = BTreeMap::new();
    for (p, u) in units {
        if covered.contains(p.as_str())
            || !u
                .qualified
                .header
                .as_ref()
                .is_some_and(|h| headers.contains(&(p.clone(), h.clone())))
        {
            continue;
        }
        if let Some(h) = u.qualified.header.as_deref() {
            for d in &u.qualified.defs {
                bodies.insert((h, d.sig.qname.as_str()), d);
            }
        }
    }
    for (p, u) in units {
        let Some(h) = u.qualified.header.as_deref() else {
            continue;
        };
        if covered.contains(p.as_str())
            || covered.contains(h)
            || !headers.contains(&(p.clone(), h.to_owned()))
        {
            continue;
        }
        let Some(header) = units.get(h) else { continue };
        for c in &u.qualified.calls {
            if counts.get(&c.qname) != Some(&1) {
                continue;
            }
            let Some(d) = bodies.get(&(h, c.qname.as_str())) else {
                continue;
            };
            if !header
                .qualified
                .decls
                .iter()
                .any(|v| v.sig == d.sig && c.width <= v.width)
            {
                continue;
            }
            emit(
                out,
                p,
                &c.from,
                &d.id,
                ("calls", c.line, c.column),
                serde_json::json!({"evidence":"cpp-qualified-static-aggregate","header":h,"runtimeVerified":false}),
            );
        }
    }
}
