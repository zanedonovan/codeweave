//! SDK client over authenticated Streamable HTTP, SDK server towards stdio.
//! The bridge advertises only the tool operations this read-only client can
//! actually relay. It never follows redirects or forwards unrelated credentials.
use crate::{http::load_token, rpc};
use anyhow::{Context, Result, ensure};
use reqwest::{Client, Url, redirect::Policy};
use rmcp::{
    ClientLifecycleMode, ClientServiceExt, ErrorData, RoleClient, RoleServer, ServerHandler,
    ServiceError,
    model::{
        CallToolRequestParams, CallToolResponse, ClientConfig, Implementation, ListToolsResult,
        PaginatedRequestParams, ProtocolVersion, ServerConfig,
    },
    service::{Peer, RequestContext},
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use std::{net::IpAddr, path::Path, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

const WIRE_LIMIT: usize = 3 * 1024 * 1024;
fn checked_url(endpoint: &str) -> Result<Url> {
    let url = Url::parse(endpoint)?;
    let loopback = url
        .host_str()
        .and_then(|s| s.trim_matches(&['[', ']'][..]).parse::<IpAddr>().ok())
        .is_some_and(|ip| ip.is_loopback());
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "credentials, query strings and fragments are not allowed in endpoint URL"
    );
    ensure!(
        url.scheme() == "https" || (url.scheme() == "http" && loopback),
        "use https:// with valid TLS (http:// only for loopback IPs)"
    );
    Ok(url)
}
fn translate(e: ServiceError) -> ErrorData {
    match e {
        ServiceError::McpError(e) => e,
        // Do not echo remote transport messages or authentication diagnostics.
        _ => ErrorData::internal_error("shared MCP request failed", None),
    }
}
#[derive(Clone)]
struct ForwardTools {
    remote: Peer<RoleClient>,
    slots: Arc<Semaphore>,
}
impl ServerHandler for ForwardTools {
    fn get_info(&self) -> ServerConfig {
        rpc::info("Read-only remote snapshot. Use tools/list for the selectors and operations available on the configured service.")
    }
    async fn list_tools(
        &self,
        params: Option<PaginatedRequestParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let _slot = self.slots.try_acquire().map_err(|_| rpc::busy())?;
        tokio::select! {biased; _=ctx.ct.cancelled()=>Err(rpc::cancelled()), r=self.remote.list_tools(params)=>r.map_err(translate)}
    }
    async fn call_tool(
        &self,
        params: CallToolRequestParams,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let _slot = self.slots.try_acquire().map_err(|_| rpc::busy())?;
        tokio::select! {biased; _=ctx.ct.cancelled()=>Err(rpc::cancelled()),r=self.remote.call_tool(params)=>r.map(Into::into).map_err(translate)}
    }
}
pub async fn run(endpoint: &str, token_file: &Path) -> Result<()> {
    let url = checked_url(endpoint)?;
    let token = String::from_utf8(load_token(token_file)?)?;
    let client = Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(30))
        .build()?;
    let cfg = StreamableHttpClientTransportConfig::with_uri(url.to_string())
        .auth_header(token)
        .max_sse_event_size(WIRE_LIMIT)
        .max_json_response_size(WIRE_LIMIT)
        .max_error_response_size(1024)
        .max_concurrent_requests(rpc::SLOTS)
        .reinit_on_expired_session(false);
    let transport = StreamableHttpClientTransport::with_client(client, cfg);
    let config = ClientConfig::new(
        Default::default(),
        Implementation::new("codeweave-bridge", env!("CARGO_PKG_VERSION")),
    );
    let mode = ClientLifecycleMode::Auto {
        preferred_versions: vec![ProtocolVersion::LATEST],
        legacy_version: Some(ProtocolVersion::LATEST_WITH_INITIALIZE),
    };
    let running = config
        .serve_with_lifecycle(transport, mode)
        .await
        .map_err(|_| anyhow::anyhow!("could not initialize authenticated MCP endpoint"))?;
    let handler = ForwardTools {
        remote: running.peer().clone(),
        slots: Arc::new(Semaphore::new(rpc::SLOTS)),
    };
    let local = rpc::stdio(handler).await;
    running
        .cancel()
        .await
        .context("could not shut down MCP client")?;
    local
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_credentials_redirect_targets_and_plain_lan_rejected() {
        for u in [
            "http://10.8.0.1/mcp",
            "file:///tmp/graph",
            "ftp://127.0.0.1/a",
            "https://user@secure.invalid",
            "https://user:password@secure.invalid",
            "https://:password@secure.invalid",
            "https://ok.invalid/?q=token",
            "https://ok.invalid/#secret",
            "invalid",
        ] {
            assert!(checked_url(u).is_err(), "{u}");
        }
        for u in [
            "http://127.0.0.1:80/mcp",
            "http://[::1]:7317/mcp",
            "https://private.example/mcp",
        ] {
            assert!(checked_url(u).is_ok(), "{u}")
        }
        let e = translate(ServiceError::TransportClosed);
        assert_eq!(e.message, "shared MCP request failed");
        let e = translate(ServiceError::McpError(ErrorData::invalid_params("x", None)));
        assert_eq!(e.message, "x");
    }
}

#[cfg(test)]
mod forward_tests {
    use super::*;
    use crate::{catalog::Catalog, rpc::GraphHandler};
    use rmcp::{ServiceExt, model::RequestId};
    #[tokio::test]
    async fn cancelled_busy_and_unknown_requests_do_not_break_later_forwarding() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("graph");
        drop(cg_core::Store::open(&db).unwrap());
        let graph = GraphHandler::new(
            rpc::Service {
                db,
                repo: None,
                root: None,
                catalog: Catalog::new(Some("list_repos")).unwrap(),
            },
            Arc::new(Semaphore::new(1)),
        );
        let direct = graph.clone();
        let (a, b) = tokio::io::duplex(32768);
        let (s, c) = tokio::join!(graph.serve(a), ClientConfig::default().serve(b));
        let (server, client) = (s.unwrap(), c.unwrap());
        let slots = Arc::new(Semaphore::new(1));
        let bridge = ForwardTools {
            remote: client.peer().clone(),
            slots: slots.clone(),
        };
        let ctx = |cancelled: bool| {
            let c = RequestContext::new(RequestId::Number(1), server.peer().clone());
            if cancelled {
                c.ct.cancel();
            }
            c
        };
        let call = || CallToolRequestParams::new("spannercg_list_repos");
        // The same server operation, unlike two unrelated worker closures:
        // cancellation before dispatch must not poison the subsequent normal read.
        assert_eq!(
            direct
                .call_tool(call(), ctx(true))
                .await
                .unwrap_err()
                .message,
            rpc::cancelled().message
        );
        let recovered = direct.call_tool(call(), ctx(false)).await.unwrap();
        assert!(
            serde_json::to_string(&rmcp::model::ServerResult::from(recovered))
                .unwrap()
                .contains("repos")
        );

        let held = slots.acquire().await.unwrap();
        assert_eq!(
            bridge
                .list_tools(None, ctx(false))
                .await
                .unwrap_err()
                .message,
            rpc::busy().message
        );
        assert_eq!(
            bridge
                .call_tool(call(), ctx(false))
                .await
                .unwrap_err()
                .message,
            rpc::busy().message
        );
        drop(held);
        assert_eq!(
            bridge
                .list_tools(None, ctx(true))
                .await
                .unwrap_err()
                .message,
            rpc::cancelled().message
        );
        assert_eq!(
            bridge
                .call_tool(call(), ctx(true))
                .await
                .unwrap_err()
                .message,
            rpc::cancelled().message
        );
        let names = bridge.list_tools(None, ctx(false)).await.unwrap();
        assert_eq!(names.tools[0].name, "spannercg_list_repos");
        assert_eq!(names.tools.len(), 1);
        let bad = bridge
            .call_tool(CallToolRequestParams::new("spannercg_node"), ctx(false))
            .await
            .unwrap_err();
        assert!(bad.message.contains("disabled"));
        assert!(bridge.call_tool(call(), ctx(false)).await.is_ok());
        client.cancel().await.unwrap();
        server.waiting().await.unwrap();
    }
}
