//! Publish only direct syntax bound to an imported stdlib package, never a
//! router-like method name. No subsystem assumes the registered code executed.
use super::*;
fn unshadowed(n: Ast<'_>, s: &str) -> bool {
    let Some(p) = n.parent() else { return false };
    match p.kind() {
        "selector_expression" => p.child_by_field_name("operand") == Some(n),
        "qualified_type" => p.child_by_field_name("package") == Some(n),
        "argument_list" => true,
        "function_declaration" => p.child_by_field_name("name") == Some(n),
        "import_spec" => {
            p.child_by_field_name("name") == Some(n) && field(p, "path", s) == Some("\"net/http\"")
        }
        _ => false,
    }
}
fn signature(n: Ast<'_>, s: &str, alias: &str) -> bool {
    if n.child_by_field_name("result").is_some()
        || n.child_by_field_name("type_parameters").is_some()
    {
        return false;
    }
    let Some(ps) = n.child_by_field_name("parameters") else {
        return false;
    };
    let params: Vec<_> = kids(ps).collect();
    let [w, r] = params.as_slice() else {
        return false;
    };
    if [w, r].iter().any(|p| {
        p.kind() != "parameter_declaration"
            || (0..p.child_count())
                .filter(|i| p.field_name_for_child(*i as u32) == Some("name"))
                .count()
                > 1
    }) {
        return false;
    }
    let qualified = |q: Ast<'_>, name: &str| {
        q.kind() == "qualified_type"
            && field(q, "package", s) == Some(alias)
            && field(q, "name", s) == Some(name)
    };
    w.child_by_field_name("type")
        .is_some_and(|q| qualified(q, "ResponseWriter"))
        && r.child_by_field_name("type")
            .filter(|q| q.kind() == "pointer_type")
            .and_then(|q| kids(q).next())
            .is_some_and(|q| qualified(q, "Request"))
}
fn in_direct_function(n: Ast<'_>) -> bool {
    let mut v = n.parent();
    for kind in [
        "expression_statement",
        "block",
        "function_declaration",
        "source_file",
    ] {
        let Some(cur) = v.filter(|a| a.kind() == kind) else {
            return false;
        };
        v = cur.parent();
    }
    true
}
pub(in crate::route_candidates) fn bound(f: &mut GraphFile, s: &str) -> Vec<Edge> {
    if !s.contains("net/http") || !s.contains("HandleFunc") || f.path.ends_with("_test.go") {
        return vec![];
    }
    let Some(t) = parser().and_then(|mut p| parse(&mut p, s)) else {
        return vec![];
    };
    let r = t.root_node();
    let mut top = kids(r);
    if !top.next().is_some_and(|n| n.kind() == "package_clause")
        || top.any(|n| n.kind() == "package_clause")
    {
        return vec![];
    }
    let mut imports = walk(r)
        .filter(|n| n.kind() == "import_spec" && field(*n, "path", s) == Some("\"net/http\""));
    let Some(import) = imports.next() else {
        return vec![];
    };
    if imports.next().is_some() {
        return vec![];
    }
    let alias = field(import, "name", s).unwrap_or("http");
    if matches!(alias, "_" | ".") {
        return vec![];
    }
    let mut blocked = BTreeSet::new();
    let mut unique = BTreeMap::<&str, Option<&str>>::new();
    let mut symbols = BTreeMap::<(&str, u32), Vec<&str>>::new();
    for n in f.nodes.iter().filter(|n| n.kind == "function") {
        symbols
            .entry((&n.name, n.start_line))
            .or_default()
            .push(&n.id);
    }
    for n in walk(r) {
        if n.kind() == "import_spec" && field(n, "name", s) == Some(".") {
            return vec![];
        }
        if matches!(
            n.kind(),
            "identifier" | "package_identifier" | "type_identifier"
        ) && !unshadowed(n, s)
        {
            blocked.insert(text(n, s));
        }
        if n.kind() == "import_spec"
            && n != import
            && field(n, "name", s).unwrap_or_else(|| {
                field(n, "path", s)
                    .unwrap_or("")
                    .trim_matches('"')
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
            }) == alias
        {
            return vec![];
        }
    }
    if blocked.contains(alias) {
        return vec![];
    }
    for n in kids(r).filter(|n| n.kind() == "function_declaration") {
        let Some(name) = field(n, "name", s) else {
            continue;
        };
        if name == alias {
            return vec![];
        }
        let id = symbols
            .get(&(name, n.start_position().row as u32 + 1))
            .and_then(|v| {
                if let [id] = v.as_slice() {
                    Some(*id)
                } else {
                    None
                }
            })
            .filter(|_| signature(n, s, alias));
        if unique.insert(name, id).is_some() {
            unique.insert(name, None);
        }
    }
    let mut joined = vec![];
    for n in walk(r).filter(|n| n.kind() == "call_expression" && in_direct_function(*n)) {
        let Some(v) = call(n, s) else { continue };
        let handler = text(v.handler, s);
        if text(v.recv, s) != alias || v.method != "HandleFunc" || blocked.contains(handler) {
            continue;
        }
        let Some(path) = v.label.strip_prefix("ANY ") else {
            continue;
        };
        // Plain paths only, no Go-version/GODEBUG-dependent method/wildcard semantics.
        if !path.starts_with('/')
            || path.contains("//")
            || path.split('/').any(|p| matches!(p, "." | ".."))
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/-._~".contains(&b))
        {
            continue;
        }
        let Some(Some(id)) = unique.get(handler) else {
            continue;
        };
        let mut route = node(
            "net/http",
            &f.path,
            s,
            0,
            n,
            format!("{}::net/http:{path}", f.path),
            v.label,
        );
        route.metadata = serde_json::json!({"framework":"net/http","scope":"staticRegistrationSite","registrationVerified":false});
        let (l, c) = pos(v.handler, s, 0, false);
        let edge = Edge {
            source: route.id.clone(),
            target: (*id).into(),
            kind: "references".into(),
            line: Some(l),
            column: Some(c),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":"net/http.HandleFunc","semantics":"handler-registration-reference","runtimeVerified":false}),
        };
        joined.push((route, edge));
    }
    let mut edges = Vec::new();
    for (route, edge) in joined {
        f.nodes.push(route);
        edges.push(edge)
    }
    edges
}
