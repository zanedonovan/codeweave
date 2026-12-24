//! Self-hosted, read-only MCP. No network publisher route or path-based source reads.
use crate::read_admission::ReadAdmission;
use crate::rpc::{GraphHandler, Service, REQUEST_LIMIT, SLOTS};
use anyhow::{ensure, Context, Result};
use axum::middleware::{self, Next};
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use rmcp::transport::streamable_http_server::{
    session::never::NeverSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use std::{fs::OpenOptions, io::Read, net::SocketAddr, path::Path, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
#[derive(Clone)]
struct HttpState {
    service: Service,
    access: crate::archive_access::ReadAccess,
    secret: Arc<[u8]>,
    slots: Arc<Semaphore>,
}
pub(crate) fn load_token(path: &Path) -> Result<Vec<u8>> {
    let mut op = OpenOptions::new();
    op.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        op.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    let f = op.open(path).context("could not open read-token file")?;
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.len() <= 1024,
        "token must be a small regular file"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            m.permissions().mode() & 0o077 == 0,
            "token file must be private (chmod 600)"
        );
    }
    let mut s = String::new();
    f.take(1025).read_to_string(&mut s)?;
    let s = s
        .strip_suffix("\r\n")
        .or_else(|| s.strip_suffix('\n'))
        .unwrap_or(&s);
    ensure!(
        (32..=256).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b)),
        "provide a high-entropy 32–256 character bearer token on a single line"
    );
    Ok(s.as_bytes().into())
}
pub async fn serve(
    mut service: Service,
    addr: SocketAddr,
    token_file: &Path,
    dashboard: bool,
    queue_reads: bool,
) -> Result<()> {
    ensure!(
        addr.ip().is_loopback(),
        "plain HTTP binds only to loopback; use an SSH tunnel or TLS reverse proxy"
    );
    service.root = None;
    let token = load_token(token_file)?;
    let pool = crate::archive_access::Pool::open(&service.db)
        .context("open configured graph before serving")?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    eprintln!(
        "read-only MCP endpoint http://{}/mcp",
        listener.local_addr()?
    );
    if dashboard {
        eprintln!("status dashboard at /dashboard (username reader; password from token file)");
    }
    axum::serve(
        listener,
        router_pinned(service, token, dashboard, pool, None, queue_reads),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}
#[cfg(test)]
pub(crate) fn router(service: Service, token: Vec<u8>, dashboard: bool) -> Router {
    let pool = crate::archive_access::Pool::open(&service.db).unwrap();
    router_pinned(service, token, dashboard, pool, None, false)
}
pub(crate) fn router_pinned(
    service: Service,
    token: Vec<u8>,
    dashboard: bool,
    pool: Arc<crate::archive_access::Pool>,
    watch: Option<Arc<crate::watch_queue::Queue>>,
    queue_reads: bool,
) -> Router {
    let access = crate::archive_access::ReadAccess(Some(pool));
    let st = HttpState {
        service: service.clone(),
        access: access.clone(),
        secret: token.into(),
        slots: Arc::new(Semaphore::new(SLOTS)),
    };
    let graph = GraphHandler::new(service, st.slots.clone())
        .with_queue(queue_reads)
        .with_access(access)
        .with_watch(watch);
    let endpoint = |json: bool| {
        let handler = graph.clone();
        let config = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(json)
            .with_max_request_body_bytes(REQUEST_LIMIT)
            .enforce_origin_validation();
        StreamableHttpService::<_, NeverSessionManager>::new(
            move || Ok(handler.clone()),
            Default::default(),
            config,
        )
    };
    // These are two encodings of the same authenticated, stateless service;
    // a modern client accepts both. No stateful session is issued or required.
    let mcp = Router::new()
        .route_service("/mcp", endpoint(true))
        .route_service("/mcp/sse", endpoint(false))
        .layer(middleware::from_fn_with_state(
            (
                st.secret.clone(),
                ReadAdmission::new(Arc::new(Semaphore::new(SLOTS)), queue_reads),
            ),
            guard,
        ));
    if dashboard {
        mcp.merge(Router::new().route("/dashboard", get(dash)).with_state(st))
    } else {
        mcp
    }
}
async fn dash(State(st): State<HttpState>, r: Request) -> Response {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let hdr = r.headers();
    let supplied = hdr
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let ok = supplied
        .strip_prefix("Bearer ")
        .is_some_and(|s| bool::from(s.as_bytes().ct_eq(&st.secret)))
        || supplied
            .strip_prefix("Basic ")
            .and_then(|s| STANDARD.decode(s).ok())
            .is_some_and(|v| {
                v.strip_prefix(b"reader:")
                    .is_some_and(|v| bool::from(v.ct_eq(&st.secret)))
            });
    if hdr.get_all(header::AUTHORIZATION).iter().count() != 1 || !ok {
        return (
            StatusCode::UNAUTHORIZED,
            [(
                header::WWW_AUTHENTICATE,
                "Basic realm=\"Local code graph dashboard\"",
            )],
            "authentication required",
        )
            .into_response();
    }
    if hdr.contains_key(header::ORIGIN) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let raw = r.uri().query().unwrap_or("");
    if raw.len() > 4096 {
        return StatusCode::URI_TOO_LONG.into_response();
    }
    let mut fields = std::collections::BTreeMap::new();
    for (k, v) in form_urlencoded::parse(raw.as_bytes()) {
        if !matches!(
            &*k,
            "q" | "repo" | "mode" | "offset" | "revision" | "format" | "file"
        ) || fields.insert(k, v).is_some()
        {
            return StatusCode::BAD_REQUEST.into_response();
        }
    }
    let repo = fields.remove("repo").map(|v| v.into_owned());
    let q = fields.remove("q").map(|v| v.into_owned());
    let mode = fields
        .remove("mode")
        .map(|v| v.into_owned())
        .unwrap_or_else(|| "symbol".into());
    let uses = mode == "uses";
    let content = mode == "content";
    let projection = matches!(
        mode.as_str(),
        "uses" | "graph" | "expand" | "hint" | "viewer" | "suggest"
    );
    if !(projection || content || mode == "symbol") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut args = serde_json::json!({"query":q.as_deref().unwrap_or("")});
    let json_response = match fields.remove("format").as_deref() {
        None => false,
        Some("json") if projection => true,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    // These are explicit typed projections, not visual modes or a new MCP
    // grant. Keep CLI options and the dashboard's bounded input shape aligned.
    if projection {
        match mode.as_str() {
            "graph" | "expand" | "hint" | "suggest" => {
                args[mode.as_str()] = true.into();
            }
            "viewer" => {
                let Some(file) = fields.remove("file") else {
                    return StatusCode::BAD_REQUEST.into_response();
                };
                args["file"] = file.into_owned().into();
            }
            _ => {}
        }
        if uses {
            if let Some(n) = fields.remove("offset") {
                let Ok(n) = n.parse::<u32>() else {
                    return StatusCode::BAD_REQUEST.into_response();
                };
                args["offset"] = n.into();
            }
        }
        if let Some(v) = fields.remove("revision") {
            args["atRevision"] = v.into_owned().into();
        }
    }
    if !fields.is_empty()
        || projection && !uses && (!json_response || repo.as_deref().is_none_or(str::is_empty))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let permit = match st.slots.try_acquire_owned() {
        Ok(p) => p,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    if projection {
        let v = tokio::task::spawn_blocking(move || {
            let _p = permit;
            st.access.run(&st.service.db, |db| {
                db.query(
                    repo.as_deref().or(st.service.repo.as_deref()),
                    "symbol_uses",
                    &args,
                )
            })
        })
        .await;
        return match v{
            Ok(Ok(v)) if json_response=>([(header::CACHE_CONTROL,"no-store"),(header::X_CONTENT_TYPE_OPTIONS,"nosniff")],axum::Json(v)).into_response(),
            Ok(Ok(v))=>([(header::CONTENT_TYPE,"text/html; charset=utf-8"),(header::CACHE_CONTROL,"no-store"),(header::CONTENT_SECURITY_POLICY,"default-src 'none'; frame-ancestors 'none'; base-uri 'none'"),(header::REFERRER_POLICY,"no-referrer"),(header::X_CONTENT_TYPE_OPTIONS,"nosniff")],format!("<!doctype html><title>Symbol uses</title><h1>Matching lines in graph-related files</h1><pre>{}</pre>",crate::dashboard::escape(&v.to_string()))).into_response(),
            Ok(Err(_))=>(StatusCode::BAD_REQUEST,"query unavailable; check repository, terms and revision").into_response(),
            Err(_)=>StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }
    match tokio::task::spawn_blocking(move||{let _p=permit;crate::dashboard::page(&st.access,&st.service,repo,q,content)}).await{
 Ok(Ok(page))=>([(header::CONTENT_TYPE,"text/html; charset=utf-8"),(header::CACHE_CONTROL,"no-store"),(header::X_CONTENT_TYPE_OPTIONS,"nosniff"),
 (header::REFERRER_POLICY,"no-referrer"),(header::CONTENT_SECURITY_POLICY,"default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'")],page).into_response(),
 Ok(Err(_))=>(StatusCode::BAD_REQUEST,"query unavailable; check repository ID and search terms").into_response(),Err(_)=>StatusCode::INTERNAL_SERVER_ERROR.into_response()}
}
/// Verify identity and bound the incoming body *before* handing it to the SDK.
/// Its endpoint performs host, version, method & Accept negotiation itself.
async fn guard(
    State((secret, read_slots)): State<(Arc<[u8]>, ReadAdmission)>,
    r: Request,
    next: Next,
) -> Response {
    let h = r.headers();
    if h.contains_key(header::ORIGIN) {
        return (StatusCode::FORBIDDEN, "browser origins not accepted").into_response();
    }
    let token = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if h.get_all(header::AUTHORIZATION).iter().count() != 1
        || !token.is_some_and(|s| bool::from(s.as_bytes().ct_eq(&secret)))
    {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer realm=\"codegraph\"")],
            "unauthorized",
        )
            .into_response();
    }
    let Ok(_permit) = read_slots.acquire(None).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, "1")],
            "busy",
        )
            .into_response();
    };
    let (parts, body) = r.into_parts();
    let data =
        match tokio::time::timeout(Duration::from_secs(8), to_bytes(body, REQUEST_LIMIT)).await {
            Err(_) => return StatusCode::REQUEST_TIMEOUT.into_response(),
            Ok(Err(_)) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
            Ok(Ok(bytes)) => bytes,
        };
    next.run(Request::from_parts(parts, Body::from(data))).await
}

#[cfg(test)]
mod stream_tests {
    use super::*;
    use axum::{body::Bytes, routing::post};
    use tokio_util::codec::{BytesCodec, FramedRead};
    use tower::ServiceExt;

    #[tokio::test]
    async fn stalled_body_cannot_monopolize_reads_and_drain_releases_capacity() {
        let slots = Arc::new(Semaphore::new(1));
        let secret: Arc<[u8]> = Arc::from(&b"test-token"[..]);
        let app = Router::new()
            .route("/", post(|body: Bytes| async move { body }))
            .layer(middleware::from_fn_with_state(
                (secret, ReadAdmission::new(slots.clone(), false)),
                guard,
            ));
        let request = |body| {
            Request::builder()
                .method("POST")
                .uri("/")
                .header(header::AUTHORIZATION, "Bearer test-token")
                .body(body)
                .unwrap()
        };
        // A syntactically valid, same-origin loopback request is still a browser call.
        // This is the product policy, independent of the SDK's own origin checks.
        let mut browser = request(Body::empty());
        browser
            .headers_mut()
            .insert(header::HOST, "127.0.0.1".parse().unwrap());
        browser
            .headers_mut()
            .insert(header::ORIGIN, "http://127.0.0.1".parse().unwrap());
        assert_eq!(
            app.clone().oneshot(browser).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let (_hold, reader) = tokio::io::duplex(16);
        let pending = tokio::spawn(app.clone().oneshot(request(Body::from_stream(
            FramedRead::new(reader, BytesCodec::new()),
        ))));
        tokio::time::timeout(Duration::from_secs(2), async {
            while slots.available_permits() != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let busy = app.clone().oneshot(request(Body::empty())).await.unwrap();
        assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(busy.headers()[header::RETRY_AFTER], "1");
        assert_eq!(
            pending.await.unwrap().unwrap().status(),
            StatusCode::REQUEST_TIMEOUT
        );
        assert_eq!(slots.available_permits(), 1);
        let bytes = vec![b'a'; REQUEST_LIMIT];
        let response = app
            .clone()
            .oneshot(request(Body::from(bytes.clone())))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            &to_bytes(response.into_body(), REQUEST_LIMIT).await.unwrap()[..],
            bytes
        );
        let mut too_big = bytes;
        too_big.push(b'b');
        assert_eq!(
            app.oneshot(request(Body::from(too_big)))
                .await
                .unwrap()
                .status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }
    #[tokio::test]
    async fn authorized_pending_bodies_are_bounded_and_authority_precedes_admission() {
        use crate::read_admission::{PENDING_LIMIT, WAIT_LIMIT};
        let slots = Arc::new(Semaphore::new(SLOTS));
        let admission = ReadAdmission::new(slots.clone(), true);
        let secret: Arc<[u8]> = Arc::from(&b"fixture-token"[..]);
        let app = Router::new()
            .route("/", post(|body: Bytes| async move { body }))
            .layer(middleware::from_fn_with_state(
                (secret, admission.clone()),
                guard,
            ));
        let authorized = |body| {
            Request::builder()
                .method("POST")
                .uri("/")
                .header(header::AUTHORIZATION, "Bearer fixture-token")
                .body(body)
                .unwrap()
        };
        let mut active = Vec::new();
        for _ in 0..SLOTS {
            let (writer, reader) = tokio::io::duplex(16);
            let task = tokio::spawn(app.clone().oneshot(authorized(Body::from_stream(
                FramedRead::new(reader, BytesCodec::new()),
            ))));
            active.push((writer, task));
        }
        tokio::time::timeout(Duration::from_secs(2), async {
            while slots.available_permits() != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let mut waiters = Vec::new();
        for _ in 0..PENDING_LIMIT {
            let task = tokio::spawn(app.clone().oneshot(authorized(Body::from("fixture"))));
            waiters.push(task);
        }
        tokio::time::timeout(Duration::from_secs(2), async {
            while admission.pending_available() != Some(0) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(slots.available_permits(), 0);
        let unauthorized = Request::builder()
            .method("POST")
            .uri("/")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            app.clone().oneshot(unauthorized).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let mut origin = authorized(Body::empty());
        origin
            .headers_mut()
            .insert(header::ORIGIN, "http://127.0.0.1".parse().unwrap());
        assert_eq!(
            app.clone().oneshot(origin).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let overflow = app
            .clone()
            .oneshot(authorized(Body::empty()))
            .await
            .unwrap();
        assert_eq!(overflow.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(overflow.headers()[header::RETRY_AFTER], "1");
        assert_eq!(slots.available_permits(), 0);
        assert_eq!(admission.pending_available(), Some(0));
        // Abort one queued future; it must not consume capacity after it is dropped.
        let dropped = waiters.pop().unwrap();
        dropped.abort();
        assert!(dropped.await.unwrap_err().is_cancelled());
        assert_eq!(admission.pending_available(), Some(1));
        // A held body ends, releasing its actual active permit. Remaining queued
        // requests can be admitted before their individual deadlines.
        let (writer, task) = active.pop().unwrap();
        drop(writer);
        assert_eq!(task.await.unwrap().unwrap().status(), StatusCode::OK);
        for waiter in waiters {
            let response = waiter.await.unwrap().unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                &to_bytes(response.into_body(), REQUEST_LIMIT).await.unwrap()[..],
                b"fixture"
            );
        }
        assert_eq!(admission.pending_available(), Some(PENDING_LIMIT));
        for (writer, task) in active {
            drop(writer);
            assert_eq!(task.await.unwrap().unwrap().status(), StatusCode::OK);
        }
        assert_eq!(slots.available_permits(), SLOTS);
        // Separately acquire every active permit without a body to test the real
        // middleware pending deadline without waiting for the body timeout.
        let mut held = Vec::new();
        for _ in 0..SLOTS {
            held.push(slots.clone().acquire_owned().await.unwrap());
        }
        let start = std::time::Instant::now();
        let timeout = app
            .clone()
            .oneshot(authorized(Body::from("never read")))
            .await
            .unwrap();
        assert_eq!(timeout.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(start.elapsed() >= WAIT_LIMIT);
        assert_eq!(slots.available_permits(), 0);
        assert_eq!(admission.pending_available(), Some(PENDING_LIMIT));
        drop(held);
        assert_eq!(
            app.oneshot(authorized(Body::empty()))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn busy_dashboard_never_opens_unconfigured_database() {
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("not-created");
        let s = HttpState {
            access: Default::default(),
            secret: b"test".as_slice().into(),
            slots: Arc::new(Semaphore::new(0)),
            service: Service {
                db: db.clone(),
                repo: None,
                root: None,
                catalog: crate::catalog::Catalog::new(None).unwrap(),
            },
        };
        let r = Request::builder()
            .uri("/dashboard")
            .header(header::AUTHORIZATION, "Bearer test")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            dash(State(s), r).await.status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert!(!db.exists());
    }
}
