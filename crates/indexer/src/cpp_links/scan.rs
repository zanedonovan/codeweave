use super::*;
use std::path::Path;
use tree_sitter::{Node, Parser};
pub(super) fn field<'n>(n: Node<'n>, f: &str) -> Option<Node<'n>> {
    n.child_by_field_name(f)
}
pub(super) fn kids(n: Node) -> impl Iterator<Item = Node> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
pub(super) fn text<'s>(n: Node, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
pub(super) fn point(n: Node, s: &str) -> (u32, u32) {
    let pref = &s[..n.start_byte()];
    (
        n.start_position().row as u32 + 1,
        pref.rsplit('\n')
            .next()
            .unwrap_or("")
            .encode_utf16()
            .count() as u32,
    )
}
fn ident(n: Node) -> bool {
    matches!(
        n.kind(),
        "identifier" | "field_identifier" | "type_identifier"
    )
}
fn leaves<'a>(n: Node<'a>) -> impl Iterator<Item = Node<'a>> {
    (0..n.child_count())
        .filter_map(move |i| n.child(i))
        .filter(|n| !n.is_extra())
}
fn simple_type(n: Node, s: &str) -> Option<String> {
    matches!(
        n.kind(),
        "primitive_type" | "type_identifier" | "sized_type_specifier"
    )
    .then(|| {
        text(n, s)
            .split_ascii_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    })
}
// Declared type spelling and pointer/reference wrappers matter; parameter
// variable names don't. Unknown declarator forms (arrays, fn types, default
// arguments, varargs) are not normalized by guessing.
pub(super) fn param(n: Node, s: &str) -> Option<String> {
    if n.kind() != "parameter_declaration" {
        return None;
    }
    let t = field(n, "type")?;
    let mut parts = vec![];
    for k in kids(n) {
        if k == t {
            parts.push(simple_type(t, s)?);
            continue;
        }
        if k.kind() == "type_qualifier" {
            parts.push(text(k, s).into());
            continue;
        }
        if Some(k) != field(n, "declarator") {
            return None;
        }
        match k.kind() {
            "identifier" => (),
            "pointer_declarator"
            | "abstract_pointer_declarator"
            | "reference_declarator"
            | "abstract_reference_declarator" => {
                let mut symbol = false;
                for leaf in leaves(k) {
                    if matches!(leaf.kind(), "*" | "&" | "&&" | "type_qualifier") {
                        parts.push(text(leaf, s).into());
                        symbol = true
                    } else if leaf.kind() != "identifier" {
                        return None;
                    }
                }
                if !symbol {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(parts.join(" "))
}
fn method_name(n: Node, s: &str) -> bool {
    ident(n) || (n.kind() == "operator_name" && matches!(text(n, s), "operator+" | "operator[]"))
}
fn sig(d: Node, s: &str) -> Option<(Option<String>, Signature)> {
    let f = field(d, "declarator").filter(|f| f.kind() == "function_declarator")?;
    let id = field(f, "declarator")?;
    let (own, name) = if id.kind() == "qualified_identifier" {
        let q = field(id, "scope")?.utf8_text(s.as_bytes()).ok()?;
        let n = field(id, "name").filter(|v| method_name(*v, s))?;
        if !q.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return None;
        }
        (Some(q.to_owned()), text(n, s))
    } else if method_name(id, s) {
        (None, text(id, s))
    } else {
        return None;
    };
    let args = field(f, "parameters")?;
    let mut params = kids(args)
        .map(|p| param(p, s))
        .collect::<Option<Vec<_>>>()?;
    if params == ["void"] {
        params.clear()
    }
    let mut suffix = vec![];
    for k in kids(f).filter(|k| *k != args && *k != id) {
        match k.kind() {
            "virtual_specifier" => (),
            "type_qualifier" | "ref_qualifier" | "noexcept" => suffix.push(text(k, s).to_owned()),
            _ => return None,
        }
    }
    let ty = field(d, "type")?;
    let mut result = String::new();
    for k in kids(d) {
        match k.kind() {
            "type_qualifier" => {
                result.push_str(text(k, s));
                result.push(' ');
            }
            _ if k == ty => result.push_str(&simple_type(ty, s)?),
            "storage_class_specifier" if text(k, s) == "static" => return None,
            _ => (),
        }
    }
    Some((
        own,
        Signature {
            name: name.into(),
            params,
            result,
            suffix,
        },
    ))
}
fn gdef(g: &GraphFile, class: &str, d: Node, s: &str, sig: &Signature) -> Option<Definition> {
    let q = format!("{class}::{}", sig.name);
    let (line, col) = point(d, s);
    let mut it = g.nodes.iter().filter(|n| {
        n.kind == "method"
            && n.qualified_name == q
            && n.start_line == line
            && n.end_line == d.end_position().row as u32 + 1
    });
    let n = it.next()?;
    it.next().is_none().then(|| Definition {
        id: n.id.clone(),
        class: class.into(),
        sig: sig.clone(),
        line,
        col,
    })
}
pub(super) fn unit(g: &GraphFile, s: &str) -> Option<Unit> {
    let mut p = Parser::new();
    p.set_language(&cg_kernel::grammar_for("cpp")?).ok()?;
    let t = p.parse(s, None)?;
    let t = if t.root_node().has_error() {
        cg_kernel::certified_cpp_member_tree(s)?
    } else {
        t
    };
    let fid = g.nodes.iter().find(|n| n.kind == "file")?.id.clone();
    let mut u = Unit {
        qualified: super::qualified_static::facts(g, s, t.root_node()),
        inline_sites: super::inline_sites::collect(g, s, t.root_node()),
        file_id: fid,
        contains_unmodelled_directives: kids(t.root_node()).any(|n| {
            n.kind().starts_with("preproc_")
                && !(n.kind() == "preproc_include"
                    && field(n, "path").is_some_and(|p| p.kind() == "string_literal"))
                && !(n.kind() == "preproc_call"
                    && text(n, s).split_ascii_whitespace().eq(["#pragma", "once"]))
        }),
        ..Default::default()
    };
    for n in kids(t.root_node()) {
        match n.kind() {
            "preproc_include" => {
                let h = field(n, "path")?;
                let mut parts = kids(h);
                let Some(name) = parts
                    .next()
                    .filter(|v| v.kind() == "string_content" && h.kind() == "string_literal")
                else {
                    continue;
                };
                if parts.next().is_some() {
                    continue;
                }
                let spelling = text(name, s);
                if spelling.starts_with('/') || spelling.contains(['\\', ':', '\0']) {
                    continue;
                }
                let base = Path::new(&g.path).parent()?;
                if let Some(path) = crate::resolution::norm(&base.join(spelling)) {
                    let (line, col) = point(n, s);
                    u.includes.push((path, line, col));
                }
            }
            "class_specifier" | "struct_specifier" => {
                if let Some(c) = class(&mut u, g, n, s) {
                    u.classes.push(c)
                }
            }
            "function_definition" => {
                if let Some((Some(owner), sig)) = sig(n, s) {
                    body(&mut u, g, n, s, &owner, &sig);
                } else if let Some(c) = super::parameter_call::collect(g, n, s) {
                    u.parameter_calls.push(c);
                }
            }
            _ => (),
        }
    }
    Some(u)
}
fn class(u: &mut Unit, g: &GraphFile, n: Node, s: &str) -> Option<Class> {
    let name = text(field(n, "name").filter(|x| ident(*x))?, s);
    let content = field(n, "body")?;
    let base = kids(n)
        .find(|n| n.kind() == "base_class_clause")
        .and_then(|b| {
            let mut bs = kids(b).filter(|n| n.kind() != "access_specifier");
            let v = bs.next().filter(|n| n.kind() == "type_identifier")?;
            bs.next().is_none().then(|| text(v, s).into())
        });
    let mut c = Class {
        name: name.into(),
        base,
        has_base_clause: kids(n).any(|n| n.kind() == "base_class_clause"),
        final_: leaves(n).any(|l| text(l, s) == "final"),
        fields: vec![],
        unknown_overloads: BTreeSet::new(),
        members: vec![],
    };
    let mut public = n.kind() == "struct_specifier";
    for d in kids(content) {
        if d.kind() == "access_specifier" {
            public = text(d, s) == "public";
            continue;
        }
        if matches!(d.kind(), "template_declaration" | "using_declaration")
            || d.kind().starts_with("preproc_")
        {
            // Uninspected overloads/imported methods invalidate name+arity selection.
            return None;
        }
        let mut cur = d.walk();
        let decls = d
            .children_by_field_name("declarator", &mut cur)
            .collect::<Vec<_>>();
        if decls.len() > 1 || sig(d, s).is_none() {
            for mut decl in decls {
                for _ in 0..24 {
                    if decl.kind() == "function_declarator" {
                        if let Some(id) = field(decl, "declarator").filter(|v| method_name(*v, s)) {
                            c.unknown_overloads.insert(text(id, s).into());
                        }
                        break;
                    }
                    if let Some(inner) = field(decl, "declarator") {
                        decl = inner
                    } else {
                        break;
                    }
                }
            }
        }
        if !matches!(d.kind(), "field_declaration" | "function_definition") {
            continue;
        }
        if let Some((None, signature)) = sig(d, s) {
            let mut count = 0;
            let mut cursor = d.walk();
            for _ in d.children_by_field_name("declarator", &mut cursor) {
                count += 1;
            }
            if count != 1 {
                continue;
            }
            let specifier = |name| {
                field(d, "declarator").is_some_and(|f| {
                    kids(f).any(|k| k.kind() == "virtual_specifier" && text(k, s) == name)
                })
            };
            let overridable = leaves(d).any(|l| text(l, s) == "virtual") && !specifier("final");
            let override_ = specifier("override");
            c.members.push(Declaration {
                sig: signature.clone(),
                public,
                overridable,
                override_,
            });
            if d.kind() == "function_definition" {
                body(u, g, d, s, name, &signature)
            }
        } else if let Some(ty) = field(d, "type").filter(|n| n.kind() == "type_identifier") {
            let mut cur = d.walk();
            for ptr in d
                .children_by_field_name("declarator", &mut cur)
                .filter(|p| p.kind() == "pointer_declarator")
            {
                if let Some(f) = field(ptr, "declarator").filter(|n| n.kind() == "field_identifier")
                {
                    c.fields.push((text(f, s).into(), text(ty, s).into()));
                }
            }
        }
    }
    Some(c)
}
fn body(u: &mut Unit, g: &GraphFile, n: Node, s: &str, owner: &str, sig: &Signature) {
    let Some(def) = gdef(g, owner, n, s, sig) else {
        return;
    };
    let mut locals = BTreeSet::new();
    let mut calls = vec![];
    let mut stack = vec![(n, 0usize)];
    let mut visited = 0;
    while let Some((x, depth)) = stack.pop() {
        visited += 1;
        if visited > 200_000 || depth > 96 {
            return;
        }
        if x != n
            && matches!(
                x.kind(),
                "lambda_expression"
                    | "class_specifier"
                    | "function_definition"
                    | "struct_specifier"
            )
        {
            continue;
        }
        if matches!(
            x.kind(),
            "parameter_declaration"
                | "declaration"
                | "init_capture"
                | "condition_clause"
                | "for_range_loop"
        ) {
            let mut cur = x.walk();
            for mut d in x.children_by_field_name("declarator", &mut cur) {
                loop {
                    if ident(d) {
                        locals.insert(text(d, s));
                        break;
                    }
                    if let Some(next) = field(d, "declarator").or_else(|| {
                        if d.kind() == "reference_declarator" {
                            kids(d).find(|n| ident(*n))
                        } else {
                            None
                        }
                    }) {
                        d = next
                    } else {
                        break;
                    }
                }
            }
        }
        if x.kind() == "call_expression" {
            if let Some(c) = call(x, s, &def) {
                calls.push(c);
            }
        }
        stack.extend(kids(x).map(|k| (k, depth + 1)));
    }
    u.calls.extend(
        calls
            .into_iter()
            .filter(|c| !locals.contains(c.field.as_str())),
    );
    u.definitions.push(def);
}
fn call(n: Node, s: &str, d: &Definition) -> Option<Call> {
    let f = field(n, "function").filter(|f| f.kind() == "field_expression")?;
    if text(field(f, "operator")?, s) != "->" {
        return None;
    }
    let obj = field(f, "argument").filter(|k| k.kind() == "identifier")?;
    let method = field(f, "field").filter(|k| k.kind() == "field_identifier")?;
    let args = field(n, "arguments")?;
    let arity = kids(args).count();
    let (line, col) = point(obj, s);
    Some(Call {
        from: d.id.clone(),
        owner: d.class.clone(),
        field: text(obj, s).into(),
        method: text(method, s).into(),
        arity,
        line,
        col,
    })
}
