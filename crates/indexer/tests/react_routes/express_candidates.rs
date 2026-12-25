//! Native translations of the pinned long-literal source predicate and
//! independent syntax boundaries. No package load or original-body credit.
use cg_indexer::route_candidates::inspect;

#[test]
fn explicit_express_original_long_inline_site_keeps_full_bounded_identity() {
    // Exact literal/source construction from bounded-framework-ids.test.ts:45.
    let literal = format!("/api/{}", "segment/".repeat(1200));
    let source = format!(
        "const app = require('express')();\napp.get('{literal}', (req, res) => res.send('ok'));\n"
    );
    assert_eq!((literal.len(), source.len()), (9605, 9682));
    let path = "src/generated-routes.js";
    let view = inspect("express", path, &source).unwrap();
    assert_eq!(
        view.nodes.len(),
        1,
        "the exact historical long inline Express route must be present"
    );
    let route = &view.nodes[0];
    assert_eq!(route.kind, "route");
    assert!(route.id.starts_with("route:") && route.id.len() < 100);
    assert_eq!(route.name, format!("GET {literal}"));
    assert_eq!(route.qualified_name, format!("{path}::route:GET {literal}"));
    assert_eq!(
        route.id,
        cg_kernel::node_id(path, "route", &format!("express:0:GET {literal}"), 2)
    );
    assert_eq!((route.start_line, route.start_column), (2, 0));
    assert_eq!(
        (route.end_line, route.end_column),
        (
            2,
            source
                .lines()
                .nth(1)
                .unwrap()
                .trim_end_matches(';')
                .encode_utf16()
                .count() as u32
        )
    );
    assert_eq!(route.metadata["scope"], "syntaxCandidate");
    assert_eq!(route.metadata["registrationVerified"], false);
    // The local inspection DTO contains nodes/references, no edge endpoints.
    // The inline handler must not manufacture a reference to make one.
    assert!(view.references.is_empty());
    assert_eq!(
        inspect("express", path, &source).unwrap().nodes[0].id,
        route.id
    );

    let other = format!("{literal}tail");
    let changed = format!(
        "const app = require('express')();\napp.get('{other}', (req, res) => res.send('ok'));\n"
    );
    let different = inspect("express", path, &changed).unwrap();
    assert_eq!(different.nodes[0].name, format!("GET {other}"));
    assert_ne!(different.nodes[0].id, route.id);
    let same_line = format!("app.get('{literal}', () => 1); app.get('{literal}', () => 2);");
    let two = inspect("express", path, &same_line).unwrap();
    assert_eq!(two.nodes.len(), 2);
    assert_eq!(two.nodes[0].name, two.nodes[1].name);
    assert_ne!(two.nodes[0].id, two.nodes[1].id);
    assert!(two.references.is_empty());
}

#[test]
fn explicit_express_keeps_short_named_member_and_middleware_utf16_sites() {
    let source = "/* 🌿 */ app.get('/ready', guard, handlers.serve);\r\nrouter.post('/items', auth, createItem);\napp.get('/named', handleNamed);";
    let view = inspect("express", "routes.ts", source).unwrap();
    assert_eq!(view.nodes.len(), 3);
    assert_eq!(view.references.len(), 3);
    let col = "/* 🌿 */ ".encode_utf16().count() as u32;
    assert_eq!(view.nodes[0].start_column, col);
    assert_eq!(view.nodes[0].start_line, 1);
    assert_eq!(
        view.nodes[0].id,
        cg_kernel::node_id("routes.ts", "route", &format!("express:{col}:GET /ready"), 1)
    );
    for (i, label, name, line) in [
        (0, "GET /ready", "serve", 1),
        (1, "POST /items", "createItem", 2),
        (2, "GET /named", "handleNamed", 3),
    ] {
        let n = &view.nodes[i];
        let r = &view.references[i];
        assert_eq!(n.name, label);
        assert_eq!(r.from_node_id, n.id);
        assert_eq!(r.reference_name, name);
        assert_eq!(r.reference_kind, "references");
        assert_eq!(r.line, line);
        let text = source.lines().nth(line as usize - 1).unwrap();
        assert_eq!(
            r.column,
            text[..text.find(name).unwrap()].encode_utf16().count() as u32
        );
    }
    let inline = inspect(
        "express",
        "routes.js",
        "app.get('/function', function handler(req, res) { res.send('ok'); });",
    )
    .unwrap();
    assert_eq!(inline.nodes.len(), 1);
    assert_eq!(inline.nodes[0].name, "GET /function");
    assert!(inline.references.is_empty());
}

#[test]
fn explicit_express_refuses_unsupported_path_call_and_inline_shapes() {
    for source in [
        "app.get(path, handler);",
        "app.get('/a' + '/b', handler);",
        "app.get(`/a/${name}`, handler);",
        r"app.get('/a\\b', handler);",
        "app.get('relative', handler);",
        "app['get']('/x', handler);",
        "app?.get('/x', handler);",
        "app.get?.('/x', handler);",
        "app.get('/x', ...middlewares, handler);",
        "app.get('/x', ...handlers);",
        "app.get('/x', middleware, () => 1);",
        "app.get('/x', handler());",
        "other.get('/x', handler);",
        "app.get('/x', handler", // recovered tree is not a clean candidate
        "// app.get('/comment', handler);\n/* router.get('/comment2', handler); */",
    ] {
        let view = inspect("express", "routes.js", source).unwrap();
        assert!(
            view.nodes.is_empty() && view.references.is_empty(),
            "unsupported candidate: {source}"
        );
    }
}

#[test]
fn explicit_express_path_site_source_and_complete_reply_budgets() {
    let boundary = format!("/{}", "x".repeat(16 * 1024 - 1));
    let admitted = format!("app.get('{boundary}', () => 1);");
    let view = inspect("express", "routes.js", &admitted).unwrap();
    assert_eq!(view.nodes.len(), 1);
    assert_eq!(view.nodes[0].name, format!("GET {boundary}"));
    for oversized in [
        format!("{boundary}x"),
        format!("/{}", "🌿".repeat(4096)),
    ] {
        let source = format!("app.get('{oversized}', () => 1);");
        let view = inspect("express", "routes.js", &source).unwrap();
        assert!(view.nodes.is_empty() && view.references.is_empty());
    }
    let many = "app.get('/x', handler);\n".repeat(1024);
    let view = inspect("express", "routes.js", &many).unwrap();
    assert_eq!((view.nodes.len(), view.references.len()), (1024, 1024));
    assert!(serde_json::to_vec(&view).unwrap().len() <= 4 * 1024 * 1024);
    assert!(
        inspect("express", "routes.js", &(many.clone() + "app.get('/x', handler);"))
            .err()
            .expect("site budget must refuse the complete inspection")
            .to_string()
            .contains("too many route candidates")
    );
    let long_file = format!("{}.js", "a".repeat(4000));
    let source = "app.get('/x', () => 1);\n".repeat(600);
    let oversized = inspect("express", &long_file, &source);
    assert!(
        oversized
            .err()
            .expect("complete encoded reply must be bounded")
            .to_string()
            .contains("4 MiB")
    );
    let too_much_source = " ".repeat(1024 * 1024 + 1);
    assert!(inspect("express", "routes.js", &too_much_source).is_err());
}
