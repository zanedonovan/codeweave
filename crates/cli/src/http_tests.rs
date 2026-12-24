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
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "127.0.0.1")
        .header(header::ACCEPT, "application/json, text/event-stream");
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
    for version in rmcp::model::ProtocolVersion::KNOWN_VERSIONS
        .iter()
        .filter(|v| v.has_initialize())
        .map(|v| v.as_str())
    {
        let init = json!({"jsonrpc":"2.0","id":"r","method":"initialize","params":{"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"matrix","version":"1"}}});
        let (code, body) = req(&app, "POST", "/mcp", Some(&auth), init, None).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap()["result"]["protocolVersion"],
            version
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

/// Empty discovery is a negotiated SDK capability, not access to content.
pub(crate) async fn assert_empty_inventories(
    peer: &rmcp::service::Peer<rmcp::RoleClient>,
    version: &rmcp::model::ProtocolVersion,
) {
    use rmcp::{
        model::{
            ErrorCode, GetPromptRequestParams, ReadResourceRequestParams, SubscribeRequestParams,
            SubscriptionFilter, UnsubscribeRequestParams,
        },
        ServiceError,
    };
    fn unavailable<T>(result: Result<T, ServiceError>, method: &str) {
        match result {
            Err(ServiceError::McpError(error)) => {
                assert_eq!(error.code, ErrorCode::METHOD_NOT_FOUND);
                assert_eq!(error.message, method);
                assert!(error.data.is_none());
            }
            _ => panic!("expected SDK method-not-found response"),
        }
    }
    let resources = peer.list_resources(None).await.unwrap();
    assert!(resources.resources.is_empty());
    assert!(resources.next_cursor.is_none());
    let templates = peer.list_resource_templates(None).await.unwrap();
    assert!(templates.resource_templates.is_empty());
    assert!(templates.next_cursor.is_none());
    let prompts = peer.list_prompts(None).await.unwrap();
    assert!(prompts.prompts.is_empty());
    assert!(prompts.next_cursor.is_none());
    let uri = "file:///not-an-indexed-resource";
    unavailable(
        peer.read_resource_once(ReadResourceRequestParams::new(uri))
            .await,
        "resources/read",
    );
    unavailable(
        peer.get_prompt_once(GetPromptRequestParams::new("not-an-indexed-prompt"))
            .await,
        "prompts/get",
    );
    if version.has_initialize() {
        #[allow(deprecated)]
        {
            unavailable(
                peer.subscribe(SubscribeRequestParams::new(uri)).await,
                "resources/subscribe",
            );
            unavailable(
                peer.unsubscribe(UnsubscribeRequestParams::new(uri)).await,
                "resources/unsubscribe",
            );
        }
    } else {
        unavailable(
            peer.listen(
                SubscriptionFilter::builder()
                    .resource_subscription(uri)
                    .build(),
            )
            .await,
            "subscriptions/listen",
        );
    }
}

/// A real rmcp client speaks to a TCP server, not a local mock dispatcher.
#[tokio::test]
async fn official_client_discovers_and_calls_graph_over_json_and_sse() {
    use rmcp::{
        model::{CallToolRequestParams, ClientConfig, ProtocolVersion},
        transport::{
            streamable_http_client::StreamableHttpClientTransportConfig,
            StreamableHttpClientTransport,
        },
        ClientLifecycleMode, ClientServiceExt,
    };
    let dir = tempdir().unwrap();
    let token = "read-only-test-token-that-is-not-for-production";
    let app = domain(
        &dir.path().join("domain.db"),
        "one",
        "publish_marker",
        token,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    for endpoint in ["/mcp", "/mcp/sse"] {
        for version in [ProtocolVersion::V_2025_11_25, ProtocolVersion::LATEST] {
            let cfg = StreamableHttpClientTransportConfig::with_uri(format!("{base}{endpoint}"))
                .auth_header(token);
            let http = reqwest::Client::builder().no_proxy().build().unwrap();
            let transport = StreamableHttpClientTransport::with_client(http, cfg);
            let mode = if version.has_initialize() {
                ClientLifecycleMode::Initialize
            } else {
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![version.clone()],
                }
            };
            let mut identity = ClientConfig::default();
            identity.protocol_version = version.clone();
            let client = identity
                .serve_with_lifecycle(transport, mode)
                .await
                .unwrap();
            let info = client.peer_info().unwrap();
            assert_eq!(info.protocol_version, version);
            let resources = info.capabilities.resources.as_ref().unwrap();
            assert_ne!(resources.subscribe, Some(true));
            assert_ne!(resources.list_changed, Some(true));
            assert_ne!(
                info.capabilities.prompts.as_ref().unwrap().list_changed,
                Some(true)
            );
            assert_empty_inventories(client.peer(), &version).await;
            let tools = client.list_tools(None).await.unwrap();
            assert_eq!(tools.tools.len(), 9);
            let cp = CallToolRequestParams::new("spannercg_node").with_arguments(
                json!({"repo":"one","file":"a.py"})
                    .as_object()
                    .unwrap()
                    .clone(),
            );
            let actual = client.call_tool(cp).await.unwrap();
            assert_eq!(actual.is_error, Some(false));
            assert!(serde_json::to_string(&actual)
                .unwrap()
                .contains("publish_marker"));
            client.cancel().await.unwrap();
        }
    }
    server.abort();
}

#[tokio::test]
async fn inventory_discovery_preserves_http_authorization_and_origin() {
    let dir = tempdir().unwrap();
    let token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let app = domain(&dir.path().join("graph"), "repo", "m", token);
    for route in ["/mcp", "/mcp/sse"] {
        for method in ["resources/list", "resources/templates/list", "prompts/list"] {
            let body = json!({"jsonrpc":"2.0","id":1,"method":method});
            for auth in [None, Some("Bearer wrong-token")] {
                assert_eq!(
                    req(&app, "POST", route, auth, body.clone(), None).await.0,
                    StatusCode::UNAUTHORIZED
                );
            }
            assert_eq!(
                req(
                    &app,
                    "POST",
                    route,
                    Some(&format!("Bearer {token}")),
                    body,
                    Some(("origin", "https://untrusted.example"))
                )
                .await
                .0,
                StatusCode::FORBIDDEN
            );
        }
    }
}

#[tokio::test]
async fn body_budget_and_transport_contract_apply_even_to_alternate_encoding() {
    let dir = tempdir().unwrap();
    let token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let app = domain(&dir.path().join("graph"), "repo", "m", token);
    for route in ["/mcp", "/mcp/sse"] {
        assert_eq!(
            req(
                &app,
                "POST",
                route,
                Some(&format!("Bearer {token}")),
                call("list_repos", json!({})),
                Some(("origin", "http://127.0.0.1"))
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        let request = |body: Body, host: &str, accept: &str| {
            Request::builder()
                .method("POST")
                .uri(route)
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::HOST, host)
                .header(header::ACCEPT, accept)
                .body(body)
                .unwrap()
        };
        let reply = app
            .clone()
            .oneshot(request(
                Body::from("a".repeat(super::rpc::REQUEST_LIMIT + 1)),
                "127.0.0.1",
                "application/json, text/event-stream",
            ))
            .await
            .unwrap();
        assert_eq!(reply.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let init=json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"tester","version":"1"}}}).to_string();
        let reply = app
            .clone()
            .oneshot(request(
                Body::from(init.clone()),
                "127.0.0.1",
                "application/json",
            ))
            .await
            .unwrap();
        assert_eq!(reply.status(), StatusCode::NOT_ACCEPTABLE);
        let reply = app
            .clone()
            .oneshot(request(
                Body::from(init.clone()),
                "not-a-loopback-domain.invalid",
                "application/json, text/event-stream",
            ))
            .await
            .unwrap();
        assert!(!reply.status().is_success());
        let reply = app
            .clone()
            .oneshot(request(
                Body::from(init),
                "127.0.0.1",
                "application/json, text/event-stream",
            ))
            .await
            .unwrap();
        assert_eq!(reply.status(), StatusCode::OK);
        assert!(reply.headers().get("mcp-session-id").is_none());
        let ct = reply.headers()[header::CONTENT_TYPE].to_str().unwrap();
        assert!(
            ct.starts_with(if route == "/mcp" {
                "application/json"
            } else {
                "text/event-stream"
            }),
            "{ct}"
        );
        assert_eq!(
            req(
                &app,
                "DELETE",
                route,
                Some(&format!("Bearer {token}")),
                Value::Null,
                None
            )
            .await
            .0,
            StatusCode::METHOD_NOT_ALLOWED
        );
        assert_eq!(
            req(
                &app,
                "GET",
                route,
                Some(&format!("Bearer {token}")),
                Value::Null,
                None
            )
            .await
            .0,
            StatusCode::METHOD_NOT_ALLOWED
        );
    }
}

#[test]
#[cfg(unix)]
fn token_file_is_private_bounded_regular_and_not_symlinked() {
    use crate::http::load_token;
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
    };
    let d = tempdir().unwrap();
    let path = d.path().join("token");
    assert!(load_token(&path).is_err());
    let token = "A".repeat(32);
    fs::write(&path, format!("{token}\r\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(load_token(&path).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(load_token(&path).unwrap(), token.as_bytes());
    symlink(&path, d.path().join("link")).unwrap();
    assert!(load_token(&d.path().join("link")).is_err());
    for bytes in [
        vec![b'a'; 31],
        vec![b'a'; 257],
        vec![b'a'; 1025],
        vec![255; 40],
        b"bad token bad token bad token bad token".to_vec(),
    ] {
        fs::write(&path, bytes).unwrap();
        assert!(load_token(&path).is_err());
    }
    assert!(load_token(d.path()).is_err());
}

#[tokio::test]
async fn bridge_rejects_bad_credentials_and_does_not_follow_redirects() {
    use axum::routing::post;
    use std::{
        fs,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
    };
    let d = tempdir().unwrap();
    let token = "r".repeat(32);
    let tf = d.path().join("reader");
    fs::write(&tf, &token).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tf, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let count = Arc::new(AtomicUsize::new(0));
    let dest = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let target = format!("http://{}/leak", dest.local_addr().unwrap());
    let hits = count.clone();
    let receiver = tokio::spawn(async move {
        axum::serve(
            dest,
            Router::new().route(
                "/leak",
                post(move || {
                    let hits = hits.clone();
                    async move {
                        hits.fetch_add(1, Ordering::Relaxed);
                        StatusCode::UNAUTHORIZED
                    }
                }),
            ),
        )
        .await
        .unwrap()
    });
    let redirect = Router::new().route(
        "/jump",
        post(move || {
            let target = target.clone();
            async move { (StatusCode::TEMPORARY_REDIRECT, [(header::LOCATION, target)]) }
        }),
    );
    let noauth = domain(&d.path().join("db"), "team", "private", &"s".repeat(32));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    let app = tokio::spawn(async move { axum::serve(l, redirect.merge(noauth)).await.unwrap() });
    for path in ["jump", "mcp"] {
        let error = crate::bridge::run(
            crate::bridge::ValidatedEndpoint::new(&format!("http://{a}/{path}"), &tf).unwrap(),
            false,
        )
        .await
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "could not initialize authenticated MCP endpoint"
        );
        assert!(!format!("{error:#}").contains(&token));
    }
    app.abort();
    let _ = app.await;
    assert!(crate::bridge::run(
        crate::bridge::ValidatedEndpoint::new(&format!("http://{a}/mcp"), &tf).unwrap(),
        false,
    )
    .await
    .is_err());
    assert_eq!(
        count.load(Ordering::Relaxed),
        0,
        "remote cannot redirect a bearer token"
    );
    receiver.abort();
}

#[tokio::test]
async fn compatibility_registry_respects_the_configured_db_and_allowlist() {
    let dir = tempdir().unwrap();
    let token = "r".repeat(32);
    let auth = format!("Bearer {token}");
    let db = dir.path().join("alpha.db");
    let _unused = domain(&db, "team/private", "sample", &token);
    let _other = domain(
        &dir.path().join("other.db"),
        "other/hidden",
        "elsewhere",
        &"s".repeat(32),
    );
    let svc = |tools: Option<&str>| {
        Service {
            db: db.clone(),
            root: None,
            repo: None,
            catalog: Catalog::new(tools).unwrap(),
        }
        .with_surface(true, true)
    };
    let unrestricted = router(svc(None), token.as_bytes().into(), false);
    let explicit = router(svc(Some("explore")), token.as_bytes().into(), false);
    let call = call("list_repos", json!({}));
    let (_, body) = req(
        &unrestricted,
        "POST",
        "/mcp",
        Some(&auth),
        call.clone(),
        None,
    )
    .await;
    assert!(body.contains("team/private"));
    assert!(!body.contains("other/hidden"));
    let (_, body) = req(&explicit, "POST", "/mcp", Some(&auth), call, None).await;
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["error"]["code"],
        -32602
    );
    assert!(!body.contains("team/private"));
}

#[tokio::test]
async fn dashboard_rejects_ambiguous_credentials_and_invalid_queries() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let d = tempdir().unwrap();
    let token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let auth = format!("Bearer {token}");
    let app = domain(&d.path().join("db"), "alpha", "needle", token);
    let long = format!("/dashboard?q={}", "x".repeat(4095));
    for (url, code, extra) in [
        (
            "/dashboard",
            StatusCode::UNAUTHORIZED,
            Some(("authorization", "Bearer other")),
        ),
        (
            "/dashboard",
            StatusCode::FORBIDDEN,
            Some(("origin", "null")),
        ),
        (&long, StatusCode::URI_TOO_LONG, None),
        ("/dashboard?unexpected=q", StatusCode::BAD_REQUEST, None),
        ("/dashboard?mode=bad", StatusCode::BAD_REQUEST, None),
        (
            "/dashboard?mode=symbol&repo=alpha&q=needle",
            StatusCode::OK,
            None,
        ),
    ] {
        let (actual, body) = req(&app, "GET", url, Some(&auth), Value::Null, extra).await;
        assert_eq!(actual, code);
        if !actual.is_success() {
            assert!(!body.contains("needle"));
        }
    }
    for bad in [
        "Basic not_base64".into(),
        format!("Basic {}", STANDARD.encode(format!("admin:{token}"))),
        format!("Basic {}", STANDARD.encode("reader:wrong")),
    ] {
        assert_eq!(
            req(&app, "GET", "/dashboard", Some(&bad), Value::Null, None)
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
    }
    for (raw, expected) in [
        ("a+b", "a b"),
        ("%26%2B", "&amp;+"),
        ("%FF", "�"),
        ("%zz", "%zz"),
    ] {
        let (status, html) = req(
            &app,
            "GET",
            &format!("/dashboard?repo=alpha&q={raw}"),
            Some(&auth),
            Value::Null,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(html.contains(&format!("value=\"{expected}\"")), "{raw}");
    }
    let (_, html) = req(
        &app,
        "GET",
        "/dashboard?q=needle",
        Some(&auth),
        Value::Null,
        None,
    )
    .await;
    assert!(!html.contains("<td>needle</td>"));
}

#[tokio::test]
async fn private_token_file_contract_and_listener_errors() {
    use crate::http::{load_token, serve};
    use std::{
        fs,
        net::{IpAddr, Ipv4Addr, SocketAddr},
    };
    let d = tempdir().unwrap();
    let token = d.path().join("key");
    let graph = d.path().join("db");
    let service = Service {
        db: graph.clone(),
        repo: None,
        root: None,
        catalog: Catalog::new(None).unwrap(),
    };
    fs::write(&token, b"").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&token, fs::Permissions::from_mode(0o600)).unwrap();
    }
    for (length, end) in [(32, ""), (64, "\r\n"), (256, "\n")] {
        let s = "~".repeat(length);
        fs::write(&token, format!("{s}{end}")).unwrap();
        assert_eq!(load_token(&token).unwrap(), s.as_bytes());
    }
    let any = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0);
    assert!(serve(service.clone(), any, &token, false, false)
        .await
        .unwrap_err()
        .to_string()
        .contains("loopback"));
    let taken = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = taken.local_addr().unwrap();
    assert!(serve(service.clone(), addr, &token, false, false)
        .await
        .unwrap_err()
        .to_string()
        .contains("graph"));
    drop(Store::open(&graph).unwrap());
    assert!(serve(service, addr, &token, false, false).await.is_err());
}
