use super::*;
pub(super) type Imports = BTreeMap<String, String>;
pub(super) fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
pub(super) fn f<'a>(n: Node<'a>, key: &str) -> Option<Node<'a>> {
    n.child_by_field_name(key)
}
pub(super) fn child<'a>(n: Node<'a>, key: &str) -> Option<Node<'a>> {
    children(n).find(|c| c.kind() == key)
}
pub(super) fn text<'s>(n: Node, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
pub(super) fn atom(n: Node, s: &str) -> Option<String> {
    matches!(
        n.kind(),
        "identifier" | "type_identifier" | "package_identifier" | "field_identifier"
    )
    .then(|| text(n, s).to_owned())
}
pub(super) fn each(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        let n = stack.pop()?;
        stack.extend(children(n));
        Some(n)
    })
}
pub(super) fn literal(n: Node, s: &str) -> Option<String> {
    if n.kind() != "interpreted_string_literal" {
        return None;
    }
    let val = text(n, s).strip_prefix('"')?.strip_suffix('"')?;
    (!val.contains('\\')).then(|| val.to_owned())
}
pub(super) fn one(n: Node<'_>) -> Option<Node<'_>> {
    let mut ks = children(n);
    let v = ks.next()?;
    ks.next().is_none().then_some(v)
}
pub(super) fn row(g: &GraphFile, k: &str, name: &str, decl: Node) -> Option<Row> {
    let mut rs = g.nodes.iter().filter(|r| {
        r.kind == k
            && r.name == name
            && r.start_line == decl.start_position().row as u32 + 1
            && r.end_line == decl.end_position().row as u32 + 1
    });
    let r = rs.next()?;
    rs.next().is_none().then(|| r.clone())
}
fn imports(root: Node, s: &str) -> Option<Imports> {
    let mut result = Imports::new();
    for spec in children(root)
        .filter(|n| n.kind() == "import_declaration")
        .flat_map(each)
        .filter(|n| n.kind() == "import_spec")
    {
        let path = literal(f(spec, "path")?, s)?;
        let alias = f(spec, "name")
            .map(|n| text(n, s))
            .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(""));
        if alias == "." {
            return None;
        }
        if alias != "_" && result.insert(alias.to_owned(), path).is_some() {
            return None;
        }
    }
    Some(result)
}
pub(super) fn ty(mut n: Node, s: &str, imports: &Imports) -> Option<Type> {
    let pointer = n.kind() == "pointer_type";
    if pointer {
        n = one(n)?
    }
    let (package, name) = match n.kind() {
        "type_identifier" => (None, atom(n, s)?),
        "qualified_type" => {
            let p = f(n, "package")?;
            let name = f(n, "name")?;
            (Some(imports.get(text(p, s))?.clone()), atom(name, s)?)
        }
        _ => return None,
    };
    Some(Type {
        package,
        name,
        pointer,
    })
}
fn params(n: Node, s: &str, imports: &Imports) -> Option<Vec<Type>> {
    if n.kind() != "parameter_list" {
        return None;
    }
    children(n)
        .map(|p| {
            if p.kind() != "parameter_declaration"
                || p.children_by_field_name("name", &mut p.walk()).count() > 1
            {
                return None;
            }
            ty(f(p, "type")?, s, imports)
        })
        .collect()
}
pub(super) fn unary(n: Node, s: &str, imports: &Imports) -> Option<(Type, Type)> {
    let params_ = params(f(n, "parameters")?, s, imports)?;
    let result = params(f(n, "result")?, s, imports)?;
    let [ctx, req] = params_.as_slice() else {
        return None;
    };
    let [resp, err] = result.as_slice() else {
        return None;
    };
    (!ctx.pointer
        && ctx.package.as_deref() == Some("context")
        && ctx.name == "Context"
        && req.pointer
        && resp.pointer
        && !err.pointer
        && err.name == "error"
        && err.package.is_none())
    .then(|| (req.clone(), resp.clone()))
}
pub(super) fn tokens(n: Node, s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut stack = vec![n];
    while let Some(v) = stack.pop() {
        if v.is_extra() {
            continue;
        }
        if v.child_count() == 0
            || matches!(
                v.kind(),
                "interpreted_string_literal" | "raw_string_literal"
            )
        {
            out.push(text(v, s).into());
            continue;
        }
        for i in (0..v.child_count()).rev() {
            if let Some(c) = v.child(i) {
                stack.push(c)
            }
        }
    }
    out
}
pub(super) fn word_tokens(s: &str) -> Vec<String> {
    // Used only for our finite source templates; join punctuation as Go tokens.
    let mut out = vec![];
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c.is_whitespace() {
            continue;
        }
        if c.is_ascii_alphanumeric() || c == '_' {
            let end = loop {
                match it.peek() {
                    Some((_, c)) if c.is_ascii_alphanumeric() || *c == '_' => {
                        it.next();
                    }
                    Some((end, _)) => break *end,
                    None => break s.len(),
                }
            };
            out.push(s[i..end].to_owned());
        } else if matches!(s.as_bytes().get(i..i + 2), Some(b":=" | b"==" | b"!=")) {
            it.next();
            out.push(s[i..i + 2].to_owned())
        } else {
            out.push(c.to_string());
        }
    }
    out
}
pub(super) fn scan(g: &GraphFile, s: &str, root: Node, pkg: &str) -> File {
    let mut doc = File {
        pkg: pkg.into(),
        ..Default::default()
    };
    let name = g
        .path
        .rsplit('/')
        .next()
        .unwrap_or(&g.path)
        .trim_end_matches(".go");
    const TARGETS: &[&str] = &[
        "linux",
        "darwin",
        "windows",
        "freebsd",
        "openbsd",
        "netbsd",
        "android",
        "ios",
        "solaris",
        "aix",
        "plan9",
        "dragonfly",
        "illumos",
        "js",
        "wasip1",
        "386",
        "amd64",
        "arm",
        "arm64",
        "loong64",
        "mips",
        "mipsle",
        "mips64",
        "mips64le",
        "ppc64",
        "ppc64le",
        "riscv64",
        "s390x",
        "wasm",
    ];
    doc.conditional = s
        .lines()
        .take_while(|l| !l.trim_start().starts_with("package "))
        .any(|l| l.starts_with("//go:build") || l.starts_with("// +build"))
        || name
            .rsplit_once('_')
            .is_some_and(|(_, v)| TARGETS.contains(&v));
    let imports = imports(root, s);
    // Inspect the syntax tree rather than raw words (comments and string literals
    // are not uses). Unresolvable qualifier => unknown, never evidence of stability.
    if s.contains("_ServiceDesc") {
        for n in each(root).filter(|n| matches!(n.kind(), "identifier" | "field_identifier")) {
            let name = text(n, s);
            if !name.ends_with("_ServiceDesc") {
                continue;
            }
            let owner = if let Some(im) = &imports {
                if n.kind() == "identifier" {
                    DescriptorOwner::Local
                } else {
                    n.parent()
                        .filter(|p| p.kind() == "selector_expression")
                        .and_then(|p| f(p, "operand"))
                        .and_then(|op| im.get(text(op, s)))
                        .cloned()
                        .map(DescriptorOwner::Import)
                        .unwrap_or(DescriptorOwner::Unknown)
                }
            } else {
                DescriptorOwner::Unknown
            };
            doc.descriptor_uses
                .push((owner, name.into(), n.start_byte()));
        }
    }
    let Some(imports) = imports else {
        doc.conditional = true;
        return doc;
    };
    doc.shadows_builtin = children(root)
        .flat_map(|top| {
            if top.kind() == "function_declaration" {
                vec![top]
            } else if matches!(
                top.kind(),
                "var_declaration" | "const_declaration" | "type_declaration"
            ) {
                children(top)
                    .filter(|d| {
                        matches!(
                            d.kind(),
                            "var_spec" | "const_spec" | "type_spec" | "type_alias"
                        )
                    })
                    .collect()
            } else {
                vec![]
            }
        })
        .any(|d| {
            d.children_by_field_name("name", &mut d.walk())
                .any(|n| matches!(text(n, s), "new" | "error" | "nil"))
        });
    let mut symbols = BTreeMap::<(&str, u32, u32), Option<&String>>::new();
    for r in g.nodes.iter().filter(|r| r.kind == "method") {
        symbols
            .entry((&r.name, r.start_line, r.end_line))
            .and_modify(|id| *id = None)
            .or_insert(Some(&r.id));
    }
    for top in children(root) {
        match top.kind() {
            "type_declaration" => {
                for def in children(top).filter(|n| matches!(n.kind(), "type_spec" | "type_alias"))
                {
                    let Some(name) = f(def, "name").and_then(|n| atom(n, s)) else {
                        continue;
                    };
                    *doc.types.entry(name.clone()).or_default() += 1;
                    if let Some(fields) = f(def, "type")
                        .filter(|n| n.kind() == "struct_type")
                        .and_then(|n| child(n, "field_declaration_list"))
                    {
                        if f(def, "type_parameters").is_some() {
                            continue;
                        }
                        let embedded = children(fields)
                            .filter(|n| n.kind() == "field_declaration" && f(*n, "name").is_none())
                            .filter(|n| !tokens(*n, s).iter().any(|v| v == "*"))
                            .filter_map(|n| ty(f(n, "type")?, s, &imports))
                            .collect();
                        doc.structs.insert(name, embedded);
                    }
                }
            }
            "method_declaration" => {
                let Some(receiver) = f(top, "receiver")
                    .and_then(one)
                    .and_then(|p| f(p, "type"))
                    .and_then(|p| ty(p, s, &imports))
                else {
                    continue;
                };
                let Some(name) = f(top, "name").and_then(|n| atom(n, s)) else {
                    continue;
                };
                let sym = symbols
                    .get(&(
                        name.as_str(),
                        top.start_position().row as u32 + 1,
                        top.end_position().row as u32 + 1,
                    ))
                    .copied()
                    .flatten()
                    .cloned();
                doc.methods.push(Method {
                    owner: receiver.name,
                    name,
                    signature: unary(top, s, &imports),
                    row_id: sym,
                });
            }
            "function_declaration" => {
                if let Some(site) = registration(top, s, &imports) {
                    doc.sites.push(site)
                }
            }
            _ => (),
        }
    }
    if g.path.ends_with("_grpc.pb.go")
        && s.starts_with("// Code generated by protoc-gen-go-grpc. DO NOT EDIT.")
    {
        doc.services = super::generated::service(root, s, g, &imports);
    }
    doc
}
// Only an address of an empty, explicitly named struct literal. No factory
// evaluation, aliases of arbitrary values, interfaces, or DI inference.
fn allocated_server(n: Node, s: &str, imports: &Imports) -> Option<Type> {
    if n.kind() != "unary_expression" || f(n, "operator")?.kind() != "&" {
        return None;
    }
    let comp = one(n).filter(|n| n.kind() == "composite_literal")?;
    if children(f(comp, "body")?).next().is_some() {
        return None;
    }
    let concrete = ty(f(comp, "type")?, s, imports)?;
    (!concrete.pointer).then_some(concrete)
}

// A bounded declaration-and-use proof in the same straight-line factory.
// There can be only one additional statement between creating the registrar
// and registering the service. In particular there is no intervening write,
// branch, call through an unknown helper, or local alias chain.
fn local_server(
    decl: Node,
    argument: Node,
    registrar: &str,
    s: &str,
    imports: &Imports,
) -> Option<Type> {
    let (name, value, declared) = match decl.kind() {
        "short_var_declaration" => {
            let left = f(decl, "left")?;
            let right = f(decl, "right")?;
            if !children(decl).eq([left, right]) {
                return None;
            }
            (one(left)?, one(right)?, None)
        }
        "var_declaration" => {
            let spec = one(decl).filter(|n| n.kind() == "var_spec")?;
            if spec.children_by_field_name("name", &mut spec.walk()).count() != 1 {
                return None;
            }
            let name = f(spec, "name")?;
            let declared = f(spec, "type");
            let values = f(spec, "value")?;
            if !children(spec).eq(
                std::iter::once(name).chain(declared).chain(std::iter::once(values)),
            ) {
                return None;
            }
            (name, one(values)?, declared)
        }
        _ => return None,
    };
    if name.kind() != "identifier" || argument.kind() != "identifier" {
        return None;
    }
    let name = text(name, s);
    if name != text(argument, s)
        || name == registrar
        || registrar == "_"
        || matches!(name, "_" | "new" | "error" | "nil")
        || imports.contains_key(name)
    {
        return None;
    }
    let concrete = allocated_server(value, s, imports)?;
    // The new binding form requires explicit imported concrete type
    // authority: an unqualified local type could be shadowed by the
    // preceding registrar binding. Leave the old inline profile separate.
    concrete.package.as_ref()?;
    if let Some(declared) = declared {
        // An explicitly typed binding must be exactly the allocated pointer
        // type, not a same-name alias or an interface-valued parameter.
        let mut expected = concrete.clone();
        expected.pointer = true;
        if ty(declared, s, imports)? != expected {
            return None;
        }
    }
    Some(concrete)
}

fn registration(n: Node, s: &str, imports: &Imports) -> Option<Site> {
    if f(n, "type_parameters").is_some() || children(f(n, "parameters")?).next().is_some() {
        return None;
    }
    let ret = ty(f(n, "result")?, s, imports)?;
    if !ret.pointer || ret.name != "Server" || ret.package.as_deref() != Some(GRPC) {
        return None;
    }
    let body = f(n, "body")?;
    let stmts = children(body).collect::<Vec<_>>();
    let (bind, local_decl, reg, ret) = match stmts.as_slice() {
        [bind, reg, ret] => (*bind, None, *reg, *ret),
        [bind, decl, reg, ret] => (*bind, Some(*decl), *reg, *ret),
        _ => return None,
    };
    let bind = tokens(bind, s);
    let [local, op, grpc, dot, new, open, close] = bind.as_slice() else {
        return None;
    };
    if op != ":="
        || dot != "."
        || new != "NewServer"
        || open != "("
        || close != ")"
        || imports.get(grpc).map(String::as_str) != Some(GRPC)
        || imports.contains_key(local)
    {
        return None;
    }
    let ret = tokens(ret, s);
    if ret != ["return", local] {
        return None;
    }
    // A go/defer statement can also contain one call node. It is not the
    // direct, ordered registration required by this factory profile.
    if reg.kind() != "expression_statement" {
        return None;
    }
    let call = one(reg)?;
    if call.kind() != "call_expression" {
        return None;
    }
    let func = f(call, "function")?;
    if func.kind() != "selector_expression" {
        return None;
    }
    let recv = atom(f(func, "operand")?, s)?;
    let module = imports.get(&recv)?.clone();
    let fun = atom(f(func, "field")?, s)?;
    let iface = fun.strip_prefix("Register")?.strip_suffix("Server")?;
    if iface.is_empty() {
        return None;
    }
    let args = children(f(call, "arguments")?).collect::<Vec<_>>();
    let [server, implarg] = args.as_slice() else {
        return None;
    };
    if atom(*server, s)?.as_str() != local {
        return None;
    }
    let concrete = if let Some(decl) = local_decl {
        local_server(decl, *implarg, local, s, imports)?
    } else {
        allocated_server(*implarg, s, imports)?
    };
    let pos = call.start_position();
    let b = call.start_byte();
    Some(Site {
        registrar_package: module,
        interface: format!("{iface}Server"),
        concrete,
        line: pos.row as u32 + 1,
        col: s[b - pos.column..b].encode_utf16().count() as u32,
    })
}
