//! SDK-authenticated direct State subclasses only. A successful setState marks a possible rebuild, not a synchronous call.
use super::*;

struct Import<'s> {
    prefix: Option<&'s str>,
    flutter: bool,
    show: Option<BTreeSet<&'s str>>,
    hide: BTreeSet<&'s str>,
}
fn imports<'s>(root: Node, s: &'s str) -> Option<Vec<Import<'s>>> {
    let mut out = vec![];
    for top in children(root) {
        if top.kind().contains("part") {
            return None;
        }
        if top.kind() != "import_or_export" {
            continue;
        }
        let Some(lib) = child(top, "library_import") else {
            continue;
        };
        let spec = child(lib, "import_specification")?;
        let config = child(spec, "configurable_uri")?;
        let uri = child(config, "uri")?;
        if children(config).count() != 1 {
            return None;
        }
        let raw = text(child(uri, "string_literal")?, s);
        let path = raw
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| raw.strip_prefix('\'')?.strip_suffix('\''))?;
        let prefix = child(spec, "identifier").map(|n| text(n, s));
        let mut i = Import {
            prefix,
            flutter: matches!(
                path,
                "package:flutter/material.dart"
                    | "package:flutter/widgets.dart"
                    | "package:flutter/cupertino.dart"
            ),
            show: None,
            hide: BTreeSet::new(),
        };
        for c in children(spec).filter(|c| c.kind() == "combinator") {
            let n = children(c).map(|id| text(id, s)).collect::<BTreeSet<_>>();
            match c.child(0)?.kind() {
                "show" => {
                    if i.show.replace(n).is_some() {
                        return None;
                    }
                }
                "hide" => i.hide.extend(n),
                _ => return None,
            }
        }
        out.push(i);
    }
    Some(out)
}
fn sdk(parts: &[Node], want: &str, im: &[Import], s: &str, local: &BTreeSet<&str>) -> bool {
    let (prefix, name) = match parts {
        [n] => (None, text(*n, s)),
        [p, n] => (Some(text(*p, s)), text(*n, s)),
        _ => return false,
    };
    if name != want || prefix.map_or_else(|| local.contains(name), |p| local.contains(p)) {
        return false;
    }
    let mut seen = false;
    for i in im.iter().filter(|i| {
        i.prefix == prefix
            && !i.hide.contains(name)
            && i.show.as_ref().is_none_or(|set| set.contains(name))
    }) {
        if !i.flutter {
            return false;
        }
        seen = true;
    }
    seen
}
fn ids<'a>(n: Node<'a>) -> Vec<Node<'a>> {
    children(n)
        .filter(|x| x.kind() == "type_identifier")
        .collect()
}
fn subclass(n: Node) -> Option<Node> {
    let sup = child(n, "superclass")?;
    if children(sup).any(|p| !matches!(p.kind(), "type_identifier" | "type_arguments")) {
        return None;
    }
    Some(sup)
}
fn class_name<'s>(n: Node, s: &'s str) -> Option<&'s str> {
    let id = field(n, "name").or_else(|| child(n, "identifier"))?;
    Some(text(id, s))
}
fn method_name<'s>(meth: Node, s: &'s str) -> Option<&'s str> {
    let sig = child(meth, "function_signature")?;
    Some(text(
        field(sig, "name").or_else(|| child(sig, "identifier"))?,
        s,
    ))
}
fn static_(meth: Node) -> bool {
    (0..meth.child_count())
        .filter_map(|i| meth.child(i))
        .any(|c| c.kind() == "static")
}
fn body(meth: Node) -> Option<Node> {
    meth.next_named_sibling()
        .filter(|n| n.kind() == "function_body")
}
fn shadow(n: Node, s: &str) -> bool {
    all(n)
        .filter(|p| p.kind() == "identifier" && text(*p, s) == "setState")
        .any(|id| {
            id.parent().is_some_and(|p| {
                matches!(
                    p.kind(),
                    "function_signature"
                        | "getter_signature"
                        | "setter_signature"
                        | "formal_parameter"
                        | "initialized_variable_definition"
                        | "initialized_identifier"
                        | "declared_identifier"
                        | "variable_pattern"
                        | "catch_clause"
                        | "identifier_list"
                )
            })
        })
}
fn rebuild_call<'a>(stmt: Node<'a>, allow_bare: bool, s: &str) -> Option<Node<'a>> {
    if stmt.kind() != "expression_statement" {
        return None;
    }
    let v = children(stmt).collect::<Vec<_>>();
    let (id, sel) = match v.as_slice() {
        [n, sel] if allow_bare && n.kind() == "identifier" => (*n, *sel),
        [this, member, sel] if this.kind() == "this" && member.kind() == "selector" => {
            let m = child(*member, "unconditional_assignable_selector")?;
            (child(m, "identifier")?, *sel)
        }
        _ => return None,
    };
    if text(id, s) != "setState" || sel.kind() != "selector" {
        return None;
    }
    let args = child(child(sel, "argument_part")?, "arguments")?;
    let args = children(args).collect::<Vec<_>>();
    let [arg] = args.as_slice() else { return None };
    let callback = child(*arg, "function_expression")?;
    if children(*arg).count() != 1
        || children(child(callback, "formal_parameter_list")?)
            .next()
            .is_some()
    {
        return None;
    }
    if (0..callback.child_count())
        .filter_map(|i| callback.child(i))
        .any(|n| matches!(n.kind(), "async" | "async*"))
        || child(callback, "function_expression_body").is_some_and(|b| {
            (0..b.child_count())
                .filter_map(|i| b.child(i))
                .any(|n| matches!(n.kind(), "async" | "async*"))
        })
    {
        return None;
    }
    Some(id)
}
pub(super) fn scan(root: Node, s: &str, g: &GraphFile) -> Vec<Edge> {
    let Some(imports) = imports(root, s) else {
        return vec![];
    };
    let classes = children(root)
        .filter(|q| q.kind() == "class_definition")
        .collect::<Vec<_>>();
    let mut local = BTreeSet::<&str>::new();
    for n in all(root).filter(|q| {
        matches!(
            q.kind(),
            "class_definition"
                | "enum_declaration"
                | "mixin_declaration"
                | "type_alias"
                | "type_parameter"
                | "extension_type_declaration"
        )
    }) {
        if let Some(name) =
            class_name(n, s).or_else(|| child(n, "type_identifier").map(|t| text(t, s)))
        {
            local.insert(name);
        }
    }
    let mut out = vec![];
    for owner in &classes {
        let Some(sup) = subclass(*owner) else {
            continue;
        };
        if !sdk(&ids(sup), "State", &imports, s, &local) {
            continue;
        }
        let Some(arg) = child(sup, "type_arguments") else {
            continue;
        };
        let arg = children(arg).collect::<Vec<_>>();
        let [page] = arg.as_slice() else { continue };
        if page.kind() != "type_identifier" {
            continue;
        }
        let pages = classes
            .iter()
            .copied()
            .filter(|q| class_name(*q, s) == Some(text(*page, s)))
            .collect::<Vec<_>>();
        let [page_def] = pages.as_slice() else {
            continue;
        };
        if !subclass(*page_def)
            .is_some_and(|sp| sdk(&ids(sp), "StatefulWidget", &imports, s, &local))
        {
            continue;
        }
        let Some(cls) = child(*owner, "class_body") else {
            continue;
        };
        // An actual override/member named setState displaces SDK identity; do not join by spelling.
        if children(cls)
            .filter(|n| matches!(n.kind(), "method_signature" | "declaration"))
            .any(|n| shadow(n, s))
        {
            continue;
        }
        let methods = children(cls)
            .filter(|n| n.kind() == "method_signature" && !static_(*n))
            .collect::<Vec<_>>();
        let builds = methods
            .iter()
            .copied()
            .filter(|n| method_name(*n, s) == Some("build"))
            .collect::<Vec<_>>();
        let [build] = builds.as_slice() else { continue };
        let Some(sig) = child(*build, "function_signature") else {
            continue;
        };
        // A nullable, generic, or function-shaped result is not the ordinary
        // Widget build(BuildContext) contract merely because it contains those names.
        if children(sig).any(|p| {
            !matches!(
                p.kind(),
                "type_identifier" | "identifier" | "formal_parameter_list"
            )
        }) {
            continue;
        }
        if !sdk(&ids(sig), "Widget", &imports, s, &local) {
            continue;
        }
        let Some(params) = child(sig, "formal_parameter_list") else {
            continue;
        };
        let params = children(params).collect::<Vec<_>>();
        let [ctx] = params.as_slice() else { continue };
        if ctx.kind() != "formal_parameter"
            || children(*ctx).any(|p| !matches!(p.kind(), "type_identifier" | "identifier"))
            || !sdk(&ids(*ctx), "BuildContext", &imports, s, &local)
        {
            continue;
        }
        let Some(target) = body(*build).and_then(|b| row(g, "method", "build", *build, b)) else {
            continue;
        };
        for method in methods {
            if method == *build {
                continue;
            }
            let (Some(b), Some(name)) = (body(method), method_name(method, s)) else {
                continue;
            };
            let Some(from) = row(g, "method", name, method, b) else {
                continue;
            };
            let bare = !shadow(method, s) && !shadow(b, s);
            let mut work = vec![b];
            while let Some(n) = work.pop() {
                if matches!(
                    n.kind(),
                    "local_function_declaration" | "function_expression"
                ) {
                    continue;
                }
                if let Some(id) = rebuild_call(n, bare, s) {
                    add(
                        &mut out,
                        from,
                        target,
                        id,
                        s,
                        serde_json::json!({"synthesizedBy":"flutter-build","via":"setState","dispatch":"possible-framework-rebuild","meaning":"the SDK marks this State dirty; build may run on a later frame"}),
                    );
                    break;
                }
                // Visit source order; one deterministic relation per caller/build pair.
                let kids = children(n).collect::<Vec<_>>();
                work.extend(kids.into_iter().rev());
            }
        }
    }
    out
}
