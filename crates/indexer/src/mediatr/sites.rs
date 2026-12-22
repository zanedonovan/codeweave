//! Method-local bindings are witnessed at the dispatch expression (including the lexical block).
use super::*;
type Env = BTreeMap<String, Vec<Binding>>;
struct Binding {
    ty: Option<Ty>,
    scope: std::ops::Range<usize>,
    declared: usize,
    local: bool,
}
fn bind(
    env: &mut Env,
    name: &str,
    ty: Option<Ty>,
    scope: std::ops::Range<usize>,
    at: usize,
    local: bool,
) {
    env.entry(name.into()).or_default().push(Binding {
        ty,
        scope,
        declared: at,
        local,
    });
}
fn target<'a>(
    env: &'a Env,
    id: &str,
    pos: usize,
    explicit_self: bool,
    banned: &BTreeSet<String>,
) -> Option<&'a Ty> {
    if banned.contains(id) {
        return None;
    }
    let group = env.get(id)?;
    let near = group
        .iter()
        .filter(|b| b.local && b.scope.contains(&pos) && !explicit_self)
        .collect::<Vec<_>>();
    let chosen = if near.is_empty() {
        group.iter().filter(|b| !b.local).collect::<Vec<_>>()
    } else {
        near
    };
    let [one] = &chosen[..] else { return None };
    (one.declared <= pos).then_some(one.ty.as_ref()?)
}
fn typed_new(n: N<'_>, src: &str) -> Option<Ty> {
    (n.kind() == "object_creation_expression").then_some(())?;
    Ty::from(f(n, "type")?, src)
}
fn receiver<'a>(n: N<'_>, s: &'a str) -> Option<(&'a str, bool)> {
    if n.kind() == "identifier" {
        return Some((t(n, s), false));
    }
    if n.kind() == "member_access_expression" && t(f(n, "expression")?, s) == "this" {
        let name = f(n, "name")?;
        return (name.kind() == "identifier").then(|| (t(name, s), true));
    }
    None
}
fn block(n: N<'_>) -> Option<N<'_>> {
    let mut p = n;
    while let Some(up) = p.parent() {
        if up.kind() == "block" {
            return Some(up);
        }
        p = up
    }
    None
}
fn nonlocal(n: N<'_>) -> bool {
    matches!(
        n.kind(),
        "lambda_expression"
            | "anonymous_method_expression"
            | "local_function_statement"
            | "class_declaration"
            | "record_declaration"
    )
}
pub(super) fn collect(
    unit: &mut Unit,
    gr: &GraphFile,
    src: &str,
    ctx: &Names,
    class: N<'_>,
    method: N<'_>,
    id: &str,
) {
    let Some(body) = f(method, "body") else {
        return;
    };
    let mut env = Env::new();
    let range = method.byte_range();
    let Some(class_body) = f(class, "body") else {
        return;
    };
    for field in kids(class_body).filter(|n| n.kind() == "field_declaration") {
        for declaration in kids(field).filter(|n| n.kind() == "variable_declaration") {
            let ty = f(declaration, "type").and_then(|n| Ty::from(n, src));
            for var in kids(declaration).filter(|n| n.kind() == "variable_declarator") {
                if let Some(name) = f(var, "name") {
                    bind(&mut env, t(name, src), ty.clone(), range.clone(), 0, false)
                }
            }
        }
    }
    if let Some(params) = f(method, "parameters") {
        for p in kids(params).filter(|n| n.kind() == "parameter") {
            if let Some(name) = f(p, "name") {
                bind(
                    &mut env,
                    t(name, src),
                    f(p, "type").and_then(|n| Ty::from(n, src)),
                    range.clone(),
                    0,
                    true,
                )
            }
        }
    }
    let mut stack = vec![body];
    let mut calls = vec![];
    let mut banned = BTreeSet::new();
    while let Some(n) = stack.pop() {
        if nonlocal(n) {
            continue;
        }
        stack.extend(kids(n));
        if n.kind() == "assignment_expression" {
            if let Some(left) = f(n, "left").and_then(|p| receiver(p, src)) {
                banned.insert(left.0.to_owned());
            }
        }
        // Pattern variables, catch bindings, loop iteration, and ref/out can shadow
        // or mutate a bound type. They aren't evaluated by this small resolver.
        if matches!(
            n.kind(),
            "declaration_pattern"
                | "catch_declaration"
                | "foreach_statement"
                | "declaration_expression"
        ) {
            for name in ["name", "left"] {
                if let Some(v) = f(n, name) {
                    banned.insert(t(v, src).into());
                }
            }
        }
        if n.kind() == "argument"
            && (0..n.child_count())
                .filter_map(|i| n.child(i))
                .any(|v| matches!(v.kind(), "ref" | "out"))
        {
            for v in kids(n).filter(|v| v.kind() == "identifier") {
                banned.insert(t(v, src).into());
            }
        }
        if n.kind() == "variable_declarator" {
            let Some(name) = f(n, "name") else { continue };
            let Some(parent) = n.parent().filter(|p| p.kind() == "variable_declaration") else {
                continue;
            };
            let Some(ty) = f(parent, "type") else {
                continue;
            };
            let val = if t(ty, src) == "var" {
                kids(n).find_map(|v| typed_new(v, src))
            } else {
                Ty::from(ty, src)
            };
            let scope = block(n)
                .map(|p| p.byte_range())
                .unwrap_or_else(|| range.clone());
            bind(&mut env, t(name, src), val, scope, n.end_byte(), true);
        }
        if n.kind() == "invocation_expression" {
            calls.push(n)
        }
    }
    for call in calls {
        let Some(fun) = f(call, "function").filter(|v| v.kind() == "member_access_expression")
        else {
            continue;
        };
        let Some(method_name) = f(fun, "name").filter(|v| v.kind() == "identifier") else {
            continue;
        };
        let op = match t(method_name, src) {
            "Send" => Op::Send,
            "Publish" => Op::Publish,
            _ => continue,
        };
        let Some((r, explicit)) = f(fun, "expression").and_then(|v| receiver(v, src)) else {
            continue;
        };
        let Some(recv) = target(&env, r, call.start_byte(), explicit, &banned) else {
            continue;
        };
        let Some(args) = f(call, "arguments") else {
            continue;
        };
        let argv = kids(args).collect::<Vec<_>>();
        if argv.is_empty() || argv.len() > 2 || argv.iter().any(|a| f(*a, "name").is_some()) {
            continue;
        }
        let mut a = kids(argv[0]);
        let Some(arg) = a.next() else { continue };
        if a.next().is_some() {
            continue;
        }
        let ty = typed_new(arg, src).or_else(|| {
            let (var, exp) = receiver(arg, src)?;
            target(&env, var, call.start_byte(), exp, &banned).cloned()
        });
        let Some(msg) = ty else { continue };
        let (line, col) = position(call, src);
        unit.sites.push(Site {
            path: gr.path.clone(),
            id: id.into(),
            ctx: ctx.clone(),
            op,
            recv: recv.clone(),
            msg,
            line,
            col,
        });
    }
}
