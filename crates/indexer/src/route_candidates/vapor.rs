//! Inspect only direct lexical Vapor declarations. A path with a dynamic
//! component is not a shorter path. Unrelated receivers never become routes.
use super::{
    web::{candidate, kids, parse, site, text},
    Candidates,
};
use anyhow::Result;
use std::collections::BTreeMap;
use tree_sitter::Node;
#[derive(Clone)]
struct Receiver<'a> {
    name: &'a str,
    verb: &'a str,
    args: Vec<Node<'a>>,
    closure: Option<Node<'a>>,
}
fn call<'a>(n: Node<'a>, src: &'a str) -> Option<Receiver<'a>> {
    if n.kind() != "call_expression" {
        return None;
    }
    let mut p = kids(n);
    let nav = p.next()?;
    let tail = p.next()?;
    if p.next().is_some() || nav.kind() != "navigation_expression" || tail.kind() != "call_suffix" {
        return None;
    }
    let target = nav.child_by_field_name("target")?;
    let member = nav
        .child_by_field_name("suffix")?
        .child_by_field_name("suffix")?;
    if target.kind() != "simple_identifier" || member.kind() != "simple_identifier" {
        return None;
    }
    let mut items = kids(tail);
    let args = kids(items.next().filter(|v| v.kind() == "value_arguments")?).collect::<Vec<_>>();
    let closure = items.next();
    if items.next().is_some() || closure.is_some_and(|c| c.kind() != "lambda_literal") {
        return None;
    }
    Some(Receiver {
        name: text(target, src),
        verb: text(member, src),
        args,
        closure,
    })
}
fn segments(args: &[Node<'_>], src: &str, mut prefix: String) -> Option<String> {
    for a in args {
        let n = a.child_by_field_name("value")?;
        if a.child_by_field_name("name").is_some() || n.kind() != "line_string_literal" {
            return None;
        }
        let mut p = kids(n);
        let part = p.next()?.text_kind(src)?;
        if p.next().is_some()
            || part.is_empty()
            || !part
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b':' | b'_' | b'-'))
        {
            return None;
        }
        prefix.push('/');
        prefix.push_str(part);
        if prefix.len() > 1024 {
            return None;
        }
    }
    Some(prefix)
}
trait DirectText {
    fn text_kind<'a>(&self, s: &'a str) -> Option<&'a str>;
}
impl DirectText for Node<'_> {
    fn text_kind<'a>(&self, s: &'a str) -> Option<&'a str> {
        (self.kind() == "line_str_text").then(|| text(*self, s))
    }
}
fn handler<'a>(a: Node<'a>, src: &str) -> Option<Node<'a>> {
    if text(a.child_by_field_name("name")?, src) != "use" {
        return None;
    }
    let n = a.child_by_field_name("value")?;
    match n.kind() {
        "simple_identifier" => Some(n),
        "navigation_expression" if n.child_by_field_name("target")?.kind() == "self_expression" => {
            n.child_by_field_name("suffix")?
                .child_by_field_name("suffix")
        }
        _ => None,
    }
}
pub(super) fn inspect(path: &str, src: &str, out: &mut Candidates) -> Result<()> {
    if path.ends_with(".swift") {
        if let Some(t) = parse("swift", src) {
            block(
                t.root_node(),
                src,
                path,
                BTreeMap::from([
                    ("app".into(), String::new()),
                    ("router".into(), String::new()),
                ]),
                out,
                0,
            )?
        }
    }
    Ok(())
}
fn block(
    n: Node<'_>,
    src: &str,
    path: &str,
    mut names: BTreeMap<String, String>,
    out: &mut Candidates,
    depth: usize,
) -> Result<()> {
    if depth > 16 || n.named_child_count() > 4096 {
        return Ok(());
    }
    for st in kids(n) {
        if st.kind() == "function_declaration" {
            let mut env = BTreeMap::new();
            for a in kids(st).filter(|n| n.kind() == "parameter") {
                let p = kids(a).collect::<Vec<_>>();
                if let [id, ty] = p.as_slice() {
                    if id.kind() == "simple_identifier" && text(*ty, src) == "RoutesBuilder" {
                        env.insert(text(*id, src).into(), String::new());
                    }
                }
            }
            if let Some(b) = st
                .child_by_field_name("body")
                .and_then(|b| kids(b).find(|n| n.kind() == "statements"))
            {
                block(b, src, path, env, out, depth + 1)?
            }
            continue;
        }
        if st.kind() == "property_declaration" {
            let Some(name) = st
                .child_by_field_name("name")
                .and_then(|n| n.child_by_field_name("bound_identifier"))
                .map(|x| text(x, src))
            else {
                names.clear();
                continue;
            };
            let prefix = st
                .child_by_field_name("value")
                .and_then(|v| call(v, src))
                .filter(|r| r.verb == "grouped" && !r.args.is_empty() && r.closure.is_none())
                .and_then(|r| segments(&r.args, src, names.get(r.name)?.clone()));
            names.remove(name);
            if kids(st).any(|n| n.kind() == "value_binding_pattern" && text(n, src) == "let") {
                if let Some(p) = prefix {
                    names.insert(name.into(), p);
                }
            }
            continue;
        }
        let Some(c) = call(st, src) else { continue };
        let Some(prefix) = names.get(c.name).cloned() else {
            continue;
        };
        if c.verb == "group" {
            if let Some((p, l)) = segments(&c.args, src, prefix).zip(c.closure) {
                let params = l
                    .child_by_field_name("type")
                    .and_then(|x| kids(x).find(|n| n.kind() == "lambda_function_type_parameters"));
                let id = params
                    .filter(|x| kids(*x).count() == 1)
                    .and_then(|x| kids(x).next())
                    .and_then(|x| x.child_by_field_name("name"));
                if let (Some(id), Some(body)) = (id, kids(l).find(|n| n.kind() == "statements")) {
                    let mut e = names.clone();
                    e.insert(text(id, src).into(), p);
                    block(body, src, path, e, out, depth + 1)?
                }
            }
        } else if matches!(
            c.verb,
            "get" | "post" | "put" | "patch" | "delete" | "options" | "head"
        ) && c.closure.is_none()
        {
            if let Some((&a, parts)) = c.args.split_last() {
                if let (Some(h), Some(p)) = (handler(a, src), segments(parts, src, prefix)) {
                    candidate(
                        out,
                        site(
                            "vapor",
                            path,
                            "swift",
                            src,
                            st,
                            format!(
                                "{} {}",
                                c.verb.to_ascii_uppercase(),
                                if p.is_empty() { "/".into() } else { p }
                            ),
                        ),
                        Some(h),
                        src,
                    )?
                }
            }
        }
    }
    Ok(())
}
