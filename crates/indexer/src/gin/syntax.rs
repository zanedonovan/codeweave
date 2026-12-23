use super::*;
#[derive(Default)]
pub(super) struct Import {
    pub path: String,
    pub explicit: bool,
}
pub(super) type Imports = BTreeMap<String, Import>;
fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn field<'a>(n: Ast<'a>, k: &str) -> Option<Ast<'a>> {
    n.child_by_field_name(k)
}
fn text<'s>(n: Ast, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn val<'s>(n: Ast, k: &str, s: &'s str) -> Option<&'s str> {
    Some(text(field(n, k)?, s))
}
fn only(n: Ast<'_>) -> Option<Ast<'_>> {
    let mut ch = kids(n);
    let one = ch.next()?;
    ch.next().is_none().then_some(one)
}
fn lit<'s>(n: Ast, s: &'s str) -> Option<&'s str> {
    if !matches!(
        n.kind(),
        "interpreted_string_literal" | "raw_string_literal"
    ) {
        return None;
    }
    let s = text(n, s);
    let v = s.get(1..s.len().checked_sub(1)?)?;
    (v.len() <= 1024 && !v.contains(['\\', '\n', '\r', '\0'])).then_some(v)
}
fn selector<'a, 's>(n: Ast<'a>, s: &'s str) -> Option<(Ast<'a>, &'s str)> {
    (n.kind() == "selector_expression").then_some(())?;
    Some((field(n, "operand")?, val(n, "field", s)?))
}
fn pointer(n: Ast<'_>) -> Option<Ast<'_>> {
    (n.kind() == "pointer_type").then_some(())?;
    only(n)
}
fn classify<'s>(n: Ast, s: &'s str, im: &Imports) -> Option<(Origin, &'s str)> {
    match n.kind() {
        "type_identifier" => Some((Origin::Local, text(n, s))),
        "qualified_type" if im.get(val(n, "package", s)?).is_some_and(|m| m.path == GIN) => {
            Some((Origin::Canonical, val(n, "name", s)?))
        }
        _ => None,
    }
}
fn names(n: Ast<'_>) -> usize {
    (0..n.child_count())
        .filter(|i| n.field_name_for_child(*i as u32) == Some("name"))
        .count()
}
fn context(n: Ast, s: &str, im: &Imports) -> Option<Origin> {
    let ps = field(n, "parameters")?;
    let p = only(ps)?;
    if p.kind() != "parameter_declaration" || names(p) > 1 || field(n, "result").is_some() {
        return None;
    }
    let (origin, t) = classify(pointer(field(p, "type")?)?, s, im)?;
    (t == "Context").then_some(origin)
}
fn recv<'s>(n: Ast, s: &'s str) -> Option<(&'s str, &'s str)> {
    let p = only(field(n, "receiver")?)?;
    let t = pointer(field(p, "type")?)?;
    (t.kind() == "type_identifier").then_some((val(p, "name", s)?, text(t, s)))
}
fn chain_ast(body: Ast, recv: &str, s: &str) -> bool {
    let mut shadowed = BTreeSet::new();
    use_vars(body, s, &mut shadowed);
    if shadowed.contains(recv) {
        return false;
    }
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        if n.kind() == "func_literal" {
            continue;
        }
        stack.extend(kids(n));
        // Go's grammar can parse c.handlers[c.index](c) as a generic type conversion.
        // c is the verified, unshadowed receiver value, not an imported package; match both
        // selectors and the argument structurally rather than trusting that ambiguous node kind.
        if n.kind() == "type_conversion_expression" {
            let qualified = |q: Ast<'_>, name: &str| {
                q.kind() == "qualified_type"
                    && val(q, "package", s) == Some(recv)
                    && val(q, "name", s) == Some(name)
            };
            let ok = field(n, "type")
                .filter(|g| g.kind() == "generic_type")
                .is_some_and(|g| {
                    field(g, "type").is_some_and(|q| qualified(q, "handlers"))
                        && field(g, "type_arguments")
                            .and_then(only)
                            .filter(|t| t.kind() == "type_elem")
                            .and_then(only)
                            .is_some_and(|q| qualified(q, "index"))
                });
            if ok
                && field(n, "operand")
                    .is_some_and(|q| q.kind() == "identifier" && text(q, s) == recv)
            {
                return true;
            }
        }
        if n.kind() != "call_expression" {
            continue;
        }
        let Some(idx) = field(n, "function").filter(|n| n.kind() == "index_expression") else {
            continue;
        };
        let same = |f: &str, k: &str| {
            field(idx, f)
                .and_then(|n| selector(n, s))
                .is_some_and(|(o, v)| o.kind() == "identifier" && text(o, s) == recv && v == k)
        };
        if same("operand", "handlers")
            && same("index", "index")
            && field(n, "arguments")
                .and_then(only)
                .is_some_and(|n| n.kind() == "identifier" && text(n, s) == recv)
        {
            return true;
        }
    }
    false
}
fn sig(n: Ast, method: &str, s: &str) -> bool {
    let Some(ps) = field(n, "parameters") else {
        return false;
    };
    let params = kids(ps).collect::<Vec<_>>();
    let Some((v, rest)) = params.split_last() else {
        return false;
    };
    if v.kind() != "variadic_parameter_declaration" || val(*v, "type", s) != Some("HandlerFunc") {
        return false;
    }
    match method {
        "Use" => rest.is_empty(),
        "Handle" => {
            rest.iter().map(|p| names(*p).max(1)).sum::<usize>() == 2
                && rest.iter().all(|p| val(*p, "type", s) == Some("string"))
        }
        _ => rest.len() == 1 && names(rest[0]) <= 1 && val(rest[0], "type", s) == Some("string"),
    }
}
fn verb(v: &str) -> bool {
    matches!(
        v,
        "GET"
            | "POST"
            | "PUT"
            | "PATCH"
            | "DELETE"
            | "HEAD"
            | "OPTIONS"
            | "Any"
            | "Handle"
            | "Use"
            | "Group"
    )
}
#[derive(Clone)]
struct Router {
    origin: Origin,
    typ: String,
    path: Option<String>,
}
fn path(base: &str, tail: &str) -> Option<String> {
    if !tail.starts_with('/')
        || tail.contains("//")
        || tail.split('/').any(|p| p == "." || p == "..")
    {
        return None;
    }
    Some(format!("{}{tail}", base.trim_end_matches('/')))
}
fn use_vars(n: Ast, s: &str, used: &mut BTreeSet<String>) {
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        stack.extend(kids(n));
        match n.kind() {
            "parameter_declaration"
            | "variadic_parameter_declaration"
            | "var_spec"
            | "const_spec"
            | "type_spec" => {
                for i in 0..n.child_count() {
                    if n.field_name_for_child(i as u32) == Some("name") {
                        if let Some(v) = n.child(i) {
                            used.insert(text(v, s).into());
                        }
                    }
                }
            }
            "short_var_declaration" | "assignment_statement" | "range_clause" => {
                if let Some(left) = field(n, "left") {
                    for id in kids(left).filter(|n| n.kind() == "identifier") {
                        used.insert(text(id, s).into());
                    }
                }
            }
            _ => (),
        }
    }
}
fn router(
    n: Ast,
    s: &str,
    im: &Imports,
    fields: &BTreeMap<String, Router>,
    bound: &BTreeSet<String>,
) -> Option<Router> {
    match n.kind() {
        "identifier" => fields.get(text(n, s)).cloned(),
        "unary_expression" if val(n, "operator", s) == Some("&") => {
            let t = field(n, "operand").filter(|n| n.kind() == "composite_literal")?;
            let ty = field(t, "type")?;
            let (origin, name) = classify(ty, s, im)?;
            // The imported SDK initializes its RouterGroup in New/Default.
            // A canonical composite Engine literal is not constructor evidence.
            if name != "Engine"
                || origin == Origin::Canonical
                || bound.contains(name)
                || field(ty, "package").is_some_and(|q| bound.contains(text(q, s)))
            {
                return None;
            }
            Some(Router {
                origin,
                typ: "Engine".into(),
                path: Some(String::new()),
            })
        }
        "call_expression" => {
            let (who, op) = selector(field(n, "function")?, s)?;
            if who.kind() != "identifier" {
                return None;
            }
            let who = text(who, s);
            let args = field(n, "arguments")?;
            if !bound.contains(who)
                && im.get(who).is_some_and(|i| i.path == GIN)
                && matches!(op, "New" | "Default")
                && kids(args).next().is_none()
            {
                return Some(Router {
                    origin: Origin::Canonical,
                    typ: "Engine".into(),
                    path: Some(String::new()),
                });
            }
            if op != "Group" {
                return None;
            }
            let r = fields.get(who)?;
            // Only the documented canonical Group returns a RouterGroup. A local
            // structural fixture may have a same-named unrelated return type.
            if r.origin != Origin::Canonical {
                return None;
            }
            let part = lit(kids(args).next()?, s)?;
            path("", part)?;
            Some(Router {
                origin: r.origin,
                typ: "RouterGroup".into(),
                path: r.path.as_deref().and_then(|b| path(b, part)),
            })
        }
        _ => None,
    }
}
pub(super) fn scan(file: &GraphFile, s: &str, root: Ast, pkg: &str) -> Option<File> {
    if root.has_error() {
        return None;
    }
    let mut f = File {
        pkg: pkg.into(),
        ..Default::default()
    };
    for d in kids(root).filter(|n| n.kind() == "import_declaration") {
        let mut st = vec![d];
        while let Some(n) = st.pop() {
            if n.kind() != "import_spec" {
                st.extend(kids(n));
                continue;
            }
            let p = lit(field(n, "path")?, s)?;
            let a = val(n, "name", s);
            if a == Some(".") {
                return None;
            }
            if a == Some("_") {
                continue;
            }
            let id = a.or_else(|| p.rsplit('/').next())?;
            if f.imports
                .insert(
                    id.into(),
                    Import {
                        path: p.into(),
                        explicit: a.is_some(),
                    },
                )
                .is_some()
            {
                return None;
            }
        }
    }
    let mut nodes = BTreeMap::<(&str, &str, u32), Vec<&str>>::new();
    for n in &file.nodes {
        if matches!(n.kind.as_str(), "function" | "method") {
            nodes
                .entry((&n.kind, &n.name, n.start_line))
                .or_default()
                .push(&n.id)
        }
    }
    for d in kids(root) {
        if d.kind() == "type_declaration" && pkg == "gin" {
            for t in kids(d).filter(|t| t.kind() == "type_spec") {
                let name = val(t, "name", s)?;
                let ty = field(t, "type")?;
                let valid = match name {
                    "Engine" | "RouterGroup" => ty.kind() == "struct_type",
                    "HandlerFunc" => {
                        ty.kind() == "function_type"
                            && context(ty, s, &f.imports) == Some(Origin::Local)
                    }
                    "HandlersChain" => {
                        ty.kind() == "slice_type" && val(ty, "element", s) == Some("HandlerFunc")
                    }
                    "Context" => {
                        let fields = kids(ty).find(|n| n.kind() == "field_declaration_list");
                        let typed = |name: &str, t: &str| {
                            fields.is_some_and(|fs| {
                                kids(fs).any(|p| {
                                    val(p, "name", s) == Some(name) && val(p, "type", s) == Some(t)
                                })
                            })
                        };
                        typed("handlers", "HandlersChain")
                            && ["int8", "int", "int16", "int32", "int64"]
                                .iter()
                                .any(|t| typed("index", t))
                    }
                    _ => continue,
                };
                f.markers.entry(name.into()).or_default().push(valid);
            }
        }
        let (kind, owner) = match d.kind() {
            "function_declaration" => ("function", None),
            "method_declaration" => ("method", recv(d, s)),
            _ => continue,
        };
        let Some(name) = val(d, "name", s) else {
            continue;
        };
        let line = d.start_position().row as u32 + 1;
        let Some([id]) = nodes.get(&(kind, name, line)).map(Vec::as_slice) else {
            continue;
        };
        if kind == "function" {
            f.functions.entry(name.into()).or_default().push(Function {
                id: (*id).into(),
                context: context(d, s, &f.imports),
            });
        }
        if let Some((variable, ty)) = owner {
            if pkg == "gin" && ty == "Context" && name == "Next" {
                let found = field(d, "parameters").is_some_and(|n| kids(n).next().is_none())
                    && field(d, "result").is_none()
                    && field(d, "body").is_some_and(|b| chain_ast(b, variable, s));
                f.drivers.push(found.then(|| ((*id).into(), line)));
            }
            if matches!(ty, "Engine" | "RouterGroup") && verb(name) {
                f.methods
                    .entry((ty.into(), name.into()))
                    .or_default()
                    .push(sig(d, name, s).then(|| (*id).into()));
            }
        }
        if pkg == "gin" || f.imports.values().any(|i| i.path == GIN) {
            if let Some(body) = field(d, "body") {
                statements(file, s, d, body, id, &mut f);
            }
        }
    }
    Some(f)
}
fn statements(file: &GraphFile, s: &str, d: Ast, body: Ast, id: &str, f: &mut File) {
    let mut bound = BTreeSet::new();
    use_vars(d, s, &mut bound);
    let mut routers = BTreeMap::new();
    if let Some(params) = field(d, "parameters") {
        for p in kids(params) {
            let Some(name) = val(p, "name", s) else {
                continue;
            };
            let Some((origin, t)) = field(p, "type")
                .and_then(pointer)
                .and_then(|t| classify(t, s, &f.imports))
            else {
                continue;
            };
            if matches!(t, "Engine" | "RouterGroup") && names(p) == 1 {
                routers.insert(
                    name.into(),
                    Router {
                        origin,
                        typ: t.into(),
                        path: None,
                    },
                );
            }
        }
    }
    for line in kids(body) {
        match line.kind() {
            "short_var_declaration" | "assignment_statement" => {
                let Some(lhs) = field(line, "left") else {
                    continue;
                };
                let rhs = field(line, "right").and_then(only);
                let r = rhs.and_then(|n| router(n, s, &f.imports, &routers, &bound));
                if r.is_some() {
                    if let Some(call) = rhs.filter(|n| n.kind() == "call_expression") {
                        register(file, s, id, call, &routers, &bound, f);
                    }
                }
                let names: Vec<_> = kids(lhs)
                    .filter(|n| n.kind() == "identifier")
                    .map(|n| text(n, s))
                    .collect();
                for name in &names {
                    routers.remove(*name);
                }
                if let ([name], Some(r)) = (names.as_slice(), r) {
                    routers.insert((*name).into(), r);
                }
            }
            "expression_statement" => {
                let Some(call) = only(line).filter(|n| n.kind() == "call_expression") else {
                    continue;
                };
                register(file, s, id, call, &routers, &bound, f);
            }
            // Nested reassignment can invalidate later static receiver identity.
            _ => {
                let mut modified = BTreeSet::new();
                use_vars(line, s, &mut modified);
                for k in modified {
                    routers.remove(&k);
                }
            }
        }
    }
}

fn register(
    file: &GraphFile,
    s: &str,
    id: &str,
    call: Ast,
    routers: &BTreeMap<String, Router>,
    bound: &BTreeSet<String>,
    f: &mut File,
) {
    let Some((who, method)) = field(call, "function").and_then(|n| selector(n, s)) else {
        return;
    };
    if !verb(method) {
        return;
    }
    let Some(r) = router(who, s, &f.imports, routers, bound) else {
        return;
    };
    let Some(args) = field(call, "arguments") else {
        return;
    };
    let mut args = kids(args);
    let mut target = method;
    let route = if method == "Group" {
        if r.origin != Origin::Canonical
            || args
                .next()
                .and_then(|n| lit(n, s))
                .and_then(|p| path("", p))
                .is_none()
        {
            return;
        }
        None
    } else if method == "Use" {
        None
    } else {
        if method == "Handle" {
            let Some(v) = args
                .next()
                .and_then(|n| lit(n, s))
                .filter(|v| verb(v) && !matches!(*v, "Any" | "Group" | "Handle" | "Use"))
            else {
                return;
            };
            target = v;
        }
        let Some(decl) = args
            .next()
            .and_then(|n| lit(n, s))
            .filter(|p| path("", p).is_some())
        else {
            return;
        };
        let joined = r.path.as_deref().and_then(|b| path(b, decl));
        let mut node = crate::web_routes::route(
            file,
            s,
            call,
            "gin",
            target,
            joined.as_deref().unwrap_or(decl),
        );
        node.metadata["pathPrefixKnown"] = serde_json::json!(joined.is_some());
        node.metadata["declaredPath"] = serde_json::json!(decl);
        Some(node)
    };
    let handlers = args
        .map(|arg| {
            if arg.kind() == "identifier" && !bound.contains(text(arg, s)) {
                return Some((None, text(arg, s).into()));
            }
            let (base, h) = selector(arg, s)?;
            (base.kind() == "identifier" && !bound.contains(text(base, s)))
                .then(|| (Some(text(base, s).into()), h.into()))
        })
        .collect::<Vec<_>>();
    if handlers.is_empty() {
        return;
    }
    let pt = call.start_position();
    let col = s[call.start_byte() - pt.column..call.start_byte()]
        .encode_utf16()
        .count() as u32;
    f.sites.push(Site {
        origin: r.origin,
        router: r.typ,
        method: method.into(),
        caller: id.into(),
        route,
        handlers,
        line: pt.row as u32 + 1,
        col,
    });
}
