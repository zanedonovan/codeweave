use super::super::{c_arrays, c_tables::declarator};
use super::*;
/// All fields, positions and row data in this bridge are syntax-derived;
/// a nullable argument means "not a bare name", never an arbitrary expression.
pub(super) fn read(path: &str, g: Option<&GraphFile>, s: &str, t: Node) -> Option<Unit> {
    if s.len() > 512 * 1024 || t.has_error() {
        return None;
    }
    let mut u = Unit::default();
    let top = children(t);
    if top.len() > 8192 {
        return None;
    }
    if !s.contains('#') && !s.contains("struct") {
        return None;
    }
    let facts = cg_kernel::cfnptr::scan_file(s, &[]);
    let defs = c_arrays::typedefs(&top, s, &facts);
    if let Some(g) = g {
        for n in g.nodes.iter().filter(|n| n.kind == "function") {
            add(&mut u.funcs, n.name.clone(), n.id.clone());
        }
    }
    for n in top {
        match n.kind() {
            "preproc_def" | "preproc_function_def" => {
                let name = text(s, field(n, "name")?);
                let d = define(n, s).unwrap_or(Define::Opaque);
                u.events.push(Event::Define(name.into(), d));
            }
            "preproc_include" => {
                let p = field(n, "path")?;
                if p.kind() != "string_literal" {
                    return None;
                }
                let parts = children(p);
                if parts.len() != 1 || parts[0].kind() != "string_content" {
                    return None;
                }
                let p = local(path, text(s, parts[0]))?;
                u.events.push(Event::Include(p));
            }
            // Ambiguous macro state like #undef or platform flags would make
            // this otherwise precise source-level join speculative.
            k if k.starts_with("preproc_") => return None,
            "struct_specifier" | "declaration" => {
                let st = if n.kind() == "struct_specifier" {
                    Some(n)
                } else {
                    field(n, "type").filter(|x| x.kind() == "struct_specifier")
                };
                if let Some(st) = st {
                    if let Some(b) = field(st, "body") {
                        let tag = text(s, field(st, "name")?);
                        let mut fields = Vec::new();
                        for d in children(b).into_iter().filter(|x| x.kind() != "comment") {
                            if d.kind() != "field_declaration" {
                                return None;
                            }
                            let ty = field(d, "type")?;
                            let mut c = d.walk();
                            for decl in d.children_by_field_name("declarator", &mut c) {
                                let name = text(s, declarator(decl)?).to_owned();
                                let ptr = decl.kind() == "pointer_declarator";
                                let kind = if ty.kind() == "type_identifier"
                                    && defs.get(text(s, ty)).is_some_and(|p| {
                                        (*p && decl.kind() == "field_identifier") || (!*p && ptr)
                                    }) {
                                    FType::Callback
                                } else if ty.kind() == "struct_specifier" {
                                    FType::Nested(text(s, field(ty, "name")?).into(), ptr)
                                } else {
                                    FType::Data
                                };
                                fields.push((name, kind));
                            }
                        }
                        u.events.push(Event::Layout(tag.into(), fields));
                    }
                    if n.kind() == "declaration" {
                        if let Some(table) = table(n, st, s) {
                            u.events.push(table);
                        }
                    }
                }
            }
            "function_definition" => {
                if g.is_some() {
                    sites(n, s, &mut u);
                }
            }
            _ => (),
        }
    }
    // A named macro table must not be written to or escape, even through
    // an alias buried in another function in the same translation unit.
    traverse(t, |id| {
        if id.kind() != "identifier" || u.possible_escapes.len() > 8192 {
            return;
        }
        let Some(p) = id.parent() else { return };
        if matches!(
            p.kind(),
            "array_declarator" | "pointer_declarator" | "parameter_declaration"
        ) && field(p, "declarator") == Some(id)
        {
            return;
        }
        if p.kind() == "subscript_expression" && field(p, "argument") == Some(id) {
            let mut end = p;
            while let Some(next) = end.parent() {
                if next.kind() == "field_expression" && field(next, "argument") == Some(end)
                    || next.kind() == "parenthesized_expression" && next.named_child_count() == 1
                {
                    end = next;
                } else {
                    break;
                }
            }
            if end
                .parent()
                .is_some_and(|c| c.kind() == "call_expression" && field(c, "function") == Some(end))
            {
                return;
            }
        }
        u.possible_escapes.insert(text(s, id).to_owned());
    });
    if u.possible_escapes.len() > 8192 {
        return None;
    }
    Some(u)
}
fn define(n: Node, s: &str) -> Option<Define> {
    let Some(value) = field(n, "value") else {
        return Some(Define::Flag);
    };
    let val = text(s, value).trim();
    if n.kind() == "preproc_def" {
        return ident(val).then(|| Define::Alias(val.into()));
    }
    let ps = field(n, "parameters")?;
    let ps = children(ps)
        .into_iter()
        .map(|p| text(s, p))
        .collect::<Vec<_>>();
    if ps.is_empty()
        || ps.len() > 32
        || !ps.iter().all(|p| ident(p))
        || ps.iter().collect::<BTreeSet<_>>().len() != ps.len()
    {
        return None;
    }
    let braces = val.starts_with('{');
    let body = if braces {
        val.strip_prefix('{')?.strip_suffix('}')?
    } else {
        val
    };
    let projection = body
        .split(',')
        .map(|e| {
            let e = e.trim();
            if let Some(i) = ps.iter().position(|&p| p == e) {
                Some(Some(i))
            } else if e.bytes().all(|b| b.is_ascii_digit()) && !e.is_empty()
                || e.strip_prefix('#').is_some_and(|v| ps.contains(&v.trim()))
            {
                Some(None)
            } else {
                None
            }
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Define::Rows {
        arity: ps.len(),
        braces,
        projection,
    })
}
fn table(n: Node, st: Node, s: &str) -> Option<Event> {
    let ty = text(s, field(st, "name")?).to_owned();
    let init = field(n, "declarator").filter(|d| d.kind() == "init_declarator")?;
    let arr = field(init, "declarator").filter(|a| a.kind() == "array_declarator")?;
    let var = text(s, field(arr, "declarator")?).to_owned();
    let l = field(init, "value").filter(|v| v.kind() == "initializer_list")?;
    let mut rows = vec![];
    for mut r in children(l).into_iter().filter(|n| n.kind() != "comment") {
        let wrapped = r.kind() == "initializer_list";
        if wrapped {
            let vs = children(r);
            if vs.len() != 1 {
                return None;
            }
            r = vs[0];
        }
        if r.kind() != "call_expression" || rows.len() >= 300 {
            return None;
        }
        let f = field(r, "function").filter(|n| n.kind() == "identifier")?;
        let args = children(field(r, "arguments")?)
            .into_iter()
            .filter(|a| a.kind() != "comment")
            .map(|a| (a.kind() == "identifier").then(|| text(s, a).to_owned()))
            .collect();
        rows.push(Invocation {
            name: text(s, f).into(),
            wrapped,
            args,
        });
    }
    (!rows.is_empty()).then_some(Event::Table { ty, var, rows })
}
fn sites(n: Node, s: &str, u: &mut Unit) {
    let Some(fd) = field(n, "declarator") else {
        return;
    };
    let Some(name) = declarator(fd).map(|id| text(s, id)) else {
        return;
    };
    let Some(owner) = get(&u.funcs, name).cloned() else {
        return;
    };
    let Some(args) = field(fd, "parameters") else {
        return;
    };
    let Some(body) = field(n, "body") else { return };
    let mut receivers = Unique::new();
    let mut shadow = BTreeSet::new();
    for p in children(args)
        .into_iter()
        .filter(|p| p.kind() == "parameter_declaration")
    {
        let Some(d) = field(p, "declarator") else {
            continue;
        };
        let Some(id) = declarator(d).map(|v| text(s, v)) else {
            continue;
        };
        shadow.insert(id.to_owned());
        if let Some(tag) = field(p, "type")
            .filter(|x| x.kind() == "struct_specifier")
            .and_then(|st| field(st, "name"))
        {
            if matches!(d.kind(), "identifier" | "pointer_declarator") {
                add(
                    &mut receivers,
                    id.to_owned(),
                    (text(s, tag).to_owned(), d.kind() == "pointer_declarator"),
                );
            }
        }
    }
    traverse(body, |a| {
        if a.kind() == "declaration" {
            let mut cursor = a.walk();
            for d in a.children_by_field_name("declarator", &mut cursor) {
                if let Some(id) = declarator(d).map(|v| text(s, v)) {
                    shadow.insert(id.to_owned());
                    receivers.remove(id);
                }
            }
        }
    });
    traverse(body, |call| {
        if call.kind() != "call_expression" {
            return;
        }
        let Some(mut m) = field(call, "function") else {
            return;
        };
        if m.kind() == "parenthesized_expression" && m.named_child_count() == 1 {
            m = m.named_child(0).unwrap();
        }
        let mut chain = Vec::new();
        while m.kind() == "field_expression" {
            if chain.len() >= 8 {
                return;
            }
            let Some(member) = field(m, "field") else {
                return;
            };
            let Some(op) = field(m, "operator") else {
                return;
            };
            chain.push((text(s, member).to_owned(), text(s, op) == "->"));
            let Some(a) = field(m, "argument") else {
                return;
            };
            m = a;
        }
        if chain.is_empty() {
            return;
        }
        let root = if m.kind() == "identifier" {
            let Some((ty, p)) = get(&receivers, text(s, m)) else {
                return;
            };
            Receiver::Param(ty.clone(), *p)
        } else if m.kind() == "subscript_expression" {
            let Some(id) = field(m, "argument").filter(|a| a.kind() == "identifier") else {
                return;
            };
            if shadow.contains(text(s, id))
                || !field(m, "index").is_some_and(|i| i.kind() == "identifier")
            {
                return;
            }
            Receiver::Array(text(s, id).into())
        } else {
            return;
        };
        chain.reverse();
        let (line, col) = position(call, s);
        u.sites.push(Site {
            owner: owner.clone(),
            root,
            chain,
            line,
            col,
        });
    });
}
