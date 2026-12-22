//! Self-hosted, read-only MCP. No network publisher route or path-based source reads.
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
) -> Result<()> {
    ensure!(
        addr.ip().is_loopback(),
        "plain HTTP binds only to loopback; use an SSH tunnel or TLS reverse proxy"
    );
    service.root = None;
    let token = load_token(token_file)?;
    drop(
        cg_core::Store::open_read_only(&service.db)
            .context("open configured graph before serving")?,
    );
    let listener = tokio::net::TcpListener::bind(addr).await?;
    eprintln!(
        "read-only MCP endpoint http://{}/mcp",
        listener.local_addr()?
    );
    if dashboard {
        eprintln!("status dashboard at /dashboard (username reader; password from token file)");
    }
    axum::serve(listener, router(service, token, dashboard))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
pub(crate) fn router(service: Service, token: Vec<u8>, dashboard: bool) -> Router {
    let st = HttpState {
        service: service.clone(),
        secret: token.into(),
        slots: Arc::new(Semaphore::new(SLOTS)),
    };
    let graph = GraphHandler::new(service, st.slots.clone());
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
            (st.secret.clone(), Arc::new(Semaphore::new(SLOTS))),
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
    if !ok {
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
    let Ok(url) = reqwest::Url::parse(&format!("http://localhost/?{raw}")) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let (mut repo, mut q) = (None, None);
    let mut content = false;
    for (k, v) in url.query_pairs() {
        match &*k {
            "repo" => repo = Some(v.into_owned()),
            "q" => q = Some(v.into_owned()),
            "mode" if v == "content" => content = true,
            "mode" if v == "symbol" => content = false,
            _ => return StatusCode::BAD_REQUEST.into_response(),
        }
    }
    let permit = match st.slots.try_acquire_owned() {
        Ok(p) => p,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    match tokio::task::spawn_blocking(move||{let _p=permit;crate::dashboard::page(&st.service,repo,q,content)}).await{
 Ok(Ok(page))=>([(header::CONTENT_TYPE,"text/html; charset=utf-8"),(header::CACHE_CONTROL,"no-store"),(header::X_CONTENT_TYPE_OPTIONS,"nosniff"),
 (header::REFERRER_POLICY,"no-referrer"),(header::CONTENT_SECURITY_POLICY,"default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'")],page).into_response(),
 Ok(Err(_))=>(StatusCode::BAD_REQUEST,"query unavailable; check repository ID and search terms").into_response(),Err(_)=>StatusCode::INTERNAL_SERVER_ERROR.into_response()}
}
/// Verify identity and bound the incoming body *before* handing it to the SDK.
/// Its endpoint performs host, version, method & Accept negotiation itself.
async fn guard(
    State((secret, read_slots)): State<(Arc<[u8]>, Arc<Semaphore>)>,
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
    let Ok(_permit) = read_slots.try_acquire_owned() else {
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
