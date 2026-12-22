use super::http::router;
use super::{catalog::Catalog, rpc::Service};
use axum::{
    body::{to_bytes, Body},
    http::{header, Request, StatusCode},
    Router,
};
use cg_core::{GraphFile, Node, Snapshot, Store};
use serde_json::{json, Value};
use std::path::Path;
use tempfile::tempdir;
use tower::ServiceExt;
fn domain(db: &Path, repo: &str, symbol: &str, token: &str) -> Router {
    let mut store = Store::open(db).unwrap();
    store
        .replace(&Snapshot {
            repo: repo.into(),
            revision: "one".into(),
            files: vec![GraphFile {
                path: "a.py".into(),
                language: "python".into(),
                content_hash: "hash".into(),
                source: Some(format!("def {symbol}(): pass")),
                nodes: vec![Node {
                    id: "node".into(),
                    name: symbol.into(),
                    kind: "function".into(),
                    qualified_name: symbol.into(),
                    language: "python".into(),
                    file_path: "a.py".into(),
                    start_line: 1,
                    end_line: 1,
                    ..Default::default()
                }],
                ..Default::default()
            }],
        })
        .unwrap();
    drop(store);
    router(
        Service {
            db: db.to_owned(),
            repo: None,
            root: None,
            catalog: Catalog::new(Some("all")).unwrap(),
        },
        token.as_bytes().into(),
        true,
    )
}
async fn req(
    app: &Router,
    method: &str,
    route: &str,
    token: Option<&str>,
    body: Value,
    extra: Option<(&str, &str)>,
) -> (StatusCode, String) {
    let mut b = Request::builder()
        .method(method)
        .uri(route)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        b = b.header(header::AUTHORIZATION, token);
    }
    if let Some((n, v)) = extra {
        b = b.header(n, v);
    }
    let res = app
        .clone()
        .oneshot(b.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let code = res.status();
    let body = to_bytes(res.into_body(), 1024 * 1024).await.unwrap();
    (code, String::from_utf8(body.to_vec()).unwrap())
}
fn call(tool: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":format!("spannercg_{tool}"),"arguments":args}})
}
#[tokio::test]
async fn physical_databases_are_the_authorization_boundary() {
    let dir = tempdir().unwrap();
    let token_a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let token_b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let auth_a = format!("Bearer {token_a}");
    let auth_b = format!("Bearer {token_b}");
    let a = domain(&dir.path().join("a.db"), "one", "alpha_marker", token_a);
    let b = domain(&dir.path().join("b.db"), "two", "beta_marker", token_b);
    let msg = call("list_repos", json!({}));
    assert_eq!(
        req(&a, "POST", "/mcp", None, msg.clone(), None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        req(&a, "POST", "/mcp", Some(&auth_b), msg.clone(), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        req(&b, "POST", "/mcp", Some(&auth_a), msg.clone(), None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (_, list) = req(&a, "POST", "/mcp", Some(&auth_a), msg.clone(), None).await;
    assert!(list.contains("one"));
    assert!(!list.contains("two"));
    let (_, graph) = req(
        &a,
        "POST",
        "/mcp",
        Some(&auth_a),
        call("explore", json!({"query":"alpha_marker"})),
        None,
    )
    .await;
    assert!(graph.contains("alpha_marker"));
    assert!(!graph.contains("beta_marker"));
    let (_, cross) = req(
        &a,
        "POST",
        "/mcp",
        Some(&auth_a),
        call("node", json!({"repo":"two","file":"a.py"})),
        None,
    )
    .await;
    assert_eq!(
        serde_json::from_str::<Value>(&cross).unwrap()["result"]["isError"],
        true
    );
    assert!(!cross.contains("beta_marker"));
    let (_, path) = req(
        &a,
        "POST",
        "/mcp",
        Some(&auth_a),
        call(
            "node",
            json!({"projectPath":"/any/other/path","file":"a.py"}),
        ),
        None,
    )
    .await;
    assert_eq!(
        serde_json::from_str::<Value>(&path).unwrap()["result"]["isError"],
        true
    );
    assert_eq!(
        req(
            &a,
            "POST",
            "/mcp",
            Some(&auth_a),
            msg.clone(),
            Some(("origin", "http://not-the-app.invalid"))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req(
            &a,
            "POST",
            "/mcp",
            Some(&auth_a),
            msg,
            Some(("mcp-protocol-version", "unknown"))
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let (status, body) = req(
        &a,
        "POST",
        "/mcp",
        Some(&auth_a),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert!(body.is_empty());
}
#[tokio::test]
async fn supported_protocols_and_read_only_dashboard() {
    let d = tempdir().unwrap();
    let token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let auth = format!("Bearer {token}");
    let app = domain(&d.path().join("db"), "team/repo", "symbol", token);
    for version in crate::rpc::VERSIONS {
        let init = json!({"jsonrpc":"2.0","id":"r","method":"initialize","params":{"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"matrix","version":"1"}}});
        let (code, body) = req(&app, "POST", "/mcp", Some(&auth), init, None).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["result"]["protocolVersion"],
            *version
        );
    }
    assert_eq!(
        req(&app, "GET", "/dashboard", None, Value::Null, None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (code, html) = req(
        &app,
        "GET",
        "/dashboard?q=%3Cimg%3E&repo=team%2Frepo",
        Some(&auth),
        Value::Null,
        None,
    )
    .await;
    assert_eq!(code, StatusCode::OK);
    assert!(html.contains("team/repo"));
    assert!(html.contains("&lt;img&gt;"));
    assert!(!html.contains("<img>"));
    use base64::{engine::general_purpose::STANDARD, Engine};
    let basic = format!("Basic {}", STANDARD.encode(format!("reader:{token}")));
    assert_eq!(
        req(&app, "GET", "/dashboard", Some(&basic), Value::Null, None)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        req(
            &app,
            "POST",
            "/mcp",
            Some(&basic),
            call("status", json!({})),
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn dashboard_literal_mode_queries_only_its_own_stored_source() {
    let d = tempdir().unwrap();
    let token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let auth = format!("Bearer {token}");
    let app = domain(&d.path().join("db"), "team/repo", "team_marker", token);
    let (code, body) = req(
        &app,
        "GET",
        "/dashboard?mode=content&q=def%20team_marker%28%29&repo=team%2Frepo",
        Some(&auth),
        Value::Null,
        None,
    )
    .await;
    assert_eq!(code, StatusCode::OK);
    assert!(body.contains("Matching indexed source lines"));
    assert!(body.contains("def team_marker(): pass"));
    assert!(body.contains("indexedSourceFiles"));
    let (code, body) = req(
        &app,
        "GET",
        "/dashboard?mode=content&q=def%20team_marker%28%29&repo=elsewhere",
        Some(&auth),
        Value::Null,
        None,
    )
    .await;
    assert_eq!(code, StatusCode::BAD_REQUEST);
    assert!(!body.contains("def team_marker(): pass"));
}
