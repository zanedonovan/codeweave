//! Self-hosted, read-only MCP. No network publisher route or path-based source reads.
use crate::rpc::{dispatch, parse_error, Phase, Service, REQUEST_LIMIT, VERSIONS};
use anyhow::{ensure, Context, Result};
use axum::{
    body::to_bytes,
    extract::{Request, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use std::{fs::File, io::Read, net::SocketAddr, path::Path, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
#[derive(Clone)]
struct HttpState {
    service: Service,
    secret: Arc<[u8]>,
    slots: Arc<Semaphore>,
}
pub(crate) fn load_token(path: &Path) -> Result<Vec<u8>> {
    let f = File::open(path).context("could not open read-token file")?;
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
    let app = Router::new().route("/mcp", post(handle));
    let app = if dashboard {
        app.route("/dashboard", get(dash))
    } else {
        app
    };
    app.with_state(HttpState {
        service,
        secret: token.into(),
        slots: Arc::new(Semaphore::new(8)),
    })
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
async fn handle(State(st): State<HttpState>, r: Request) -> Response {
    let h = r.headers();
    if h.contains_key(header::ORIGIN) {
        return (StatusCode::FORBIDDEN, "browser origins not accepted").into_response();
    }
    let token = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "));
    if !token.is_some_and(|s| bool::from(s.as_bytes().ct_eq(&st.secret))) {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer realm=\"codegraph\"")],
            "unauthorized",
        )
            .into_response();
    }
    if !h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| {
            s.split(';')
                .next()
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
        })
    {
        return (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "expected application/json",
        )
            .into_response();
    }
    if let Some(v) = h.get("mcp-protocol-version") {
        if !v.to_str().is_ok_and(|v| VERSIONS.contains(&v)) {
            return (StatusCode::BAD_REQUEST, "unsupported MCP protocol version").into_response();
        }
    }
    let permit = match st.slots.try_acquire_owned() {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                [(header::RETRY_AFTER, "1")],
                "busy",
            )
                .into_response()
        }
    };
    let data = match tokio::time::timeout(
        Duration::from_secs(8),
        to_bytes(r.into_body(), REQUEST_LIMIT),
    )
    .await
    {
        Err(_) => return StatusCode::REQUEST_TIMEOUT.into_response(),
        Ok(Err(_)) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Ok(Ok(b)) => b,
    };
    let v = match serde_json::from_slice(&data) {
        Ok(v) => v,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(parse_error())).into_response(),
    };
    match tokio::task::spawn_blocking(move || {
        let _p = permit;
        dispatch(&st.service, &mut Phase::Stateless, v)
    })
    .await
    {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::ACCEPTED.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
