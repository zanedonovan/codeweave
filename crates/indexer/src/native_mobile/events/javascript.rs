use super::*;
fn declaration(n: Node<'_>) -> Option<Node<'_>> {
    if n.kind() == "export_statement" {
        f(n, "declaration")
    } else {
        Some(n)
    }
}
fn function_row(g: &GraphFile, n: Node<'_>, src: &str) -> Option<String> {
    let name = f(n, "name")?;
    symbol(
        g,
        "function",
        t(name, src),
        n.start_position().row as u32 + 1,
        n.end_position().row as u32 + 1,
    )
    .map(|r| r.id.clone())
}
fn argument_event<'a>(n: Node<'a>, src: &str) -> Option<(String, Node<'a>)> {
    let args = f(n, "arguments")?;
    let mut it = kids(args);
    let literal = it.next().filter(|n| n.kind() == "string")?;
    let callback = it.next().filter(|n| n.kind() == "identifier")?;
    if it.next().is_some() {
        return None;
    }
    Some((string(literal, src)?, callback))
}
pub(in super::super) fn scan(
    u: &mut Unit,
    g: &GraphFile,
    src: &str,
    root: Node<'_>,
    m: &Module,
    unchanged: &impl Fn(&str, usize) -> bool,
) {
    if !src.contains("addListener") {
        return;
    }
    let mut emitters = BTreeMap::new();
    let mut callbacks = BTreeMap::new();
    let imported = |n: Node<'_>, key: &str| {
        n.kind() == "identifier"
            && unchanged(t(n, src), 0)
            && js::origin(m, t(n, src), "react-native", key)
    };
    for d in kids(root).filter_map(declaration) {
        if d.kind() == "function_declaration" {
            if let (Some(n), Some(row)) = (f(d, "name"), function_row(g, d, src)) {
                if unchanged(t(n, src), 1) {
                    callbacks.insert(t(n, src), row);
                }
            }
        }
        if d.kind() != "lexical_declaration" || !d.child(0).is_some_and(|x| x.kind() == "const") {
            continue;
        }
        for v in kids(d).filter(|v| v.kind() == "variable_declarator") {
            let (Some(n), Some(new)) = (
                f(v, "name").filter(|n| n.kind() == "identifier"),
                f(v, "value").filter(|n| n.kind() == "new_expression"),
            ) else {
                continue;
            };
            if !unchanged(t(n, src), 1)
                || !f(new, "constructor").is_some_and(|n| imported(n, "NativeEventEmitter"))
            {
                continue;
            }
            let Some((modules, module)) = f(new, "arguments")
                .and_then(only)
                .and_then(|v| js::pair(v, src))
            else {
                continue;
            };
            if imported(modules, "NativeModules") {
                emitters.insert(t(n, src), (module, v.end_byte()));
            }
        }
    }
    if emitters.is_empty() {
        return;
    }
    // Only top-level registrations, or the sole return statement of a top-level
    // named wrapper: don't equate arbitrary nested scopes with a callback.
    for d in kids(root).filter_map(declaration) {
        let (site, wrapper) = match d.kind() {
            "expression_statement" => (only(d), None),
            "function_declaration" => {
                let Some(ret) = f(d, "body")
                    .and_then(only)
                    .filter(|v| v.kind() == "return_statement")
                else {
                    continue;
                };
                (only(ret), Some(d))
            }
            _ => continue,
        };
        let Some(call) = site.filter(|v| v.kind() == "call_expression") else {
            continue;
        };
        let Some((recv, "addListener")) = f(call, "function").and_then(|v| js::pair(v, src)) else {
            continue;
        };
        if recv.kind() != "identifier" {
            continue;
        }
        let Some((module, end)) = emitters.get(t(recv, src)) else {
            continue;
        };
        if *end > call.start_byte() {
            continue;
        }
        let Some((event, callback)) = argument_event(call, src) else {
            continue;
        };
        let name = t(callback, src);
        let binding = if let Some(row) = callbacks.get(name) {
            Some(("possible_event_callback", row.clone()))
        } else if let Some(w) = wrapper {
            let param = f(w, "parameters")
                .and_then(only)
                .and_then(|n| match n.kind() {
                    "identifier" => Some(n),
                    "required_parameter" => f(n, "pattern").filter(|v| v.kind() == "identifier"),
                    _ => None,
                });
            if !param.is_some_and(|n| t(n, src) == name) || !unchanged(name, 1) {
                continue;
            }
            function_row(g, w, src).map(|row| ("possible_event_subscription", row))
        } else {
            None
        };
        if let Some((relation, target)) = binding {
            u.events.subscriptions.push(Subscription {
                module: (*module).into(),
                event,
                target,
                relation,
                site: at(call, src),
            });
        }
    }
}
