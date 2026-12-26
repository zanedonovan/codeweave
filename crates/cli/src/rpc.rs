//! Application handlers only. rmcp owns all wire parsing, lifecycle and cancellation.
use crate::catalog::{self, Catalog};
use crate::read_admission::{Denial, ReadAdmission};
use anyhow::{ensure, Context, Result};
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    },
    service::RequestContext,
    transport::{async_rw::AsyncRwTransport, stdio_pipes},
    ErrorData, RoleServer, ServerHandler, ServiceExt,
};
use serde_json::Value;
use std::{
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

pub const REQUEST_LIMIT: usize = 64 * 1024;
pub const RESULT_LIMIT: usize = 2 * 1024 * 1024;
pub const SLOTS: usize = 8;
#[derive(Clone)]
pub struct Service {
    pub db: PathBuf,
    pub repo: Option<String>,
    pub root: Option<PathBuf>,
    pub catalog: Catalog,
}
impl Service {
    fn has_path_alias(&self) -> bool {
        self.root.is_some() && self.repo.is_some()
    }
    fn instructions(&self, verified_source: bool) -> String {
        let selection = if self.repo.is_some() {
            "A default repository is configured; repo selects a published ID in this archive."
        } else {
            "Pass a published repo ID unless the archive has exactly one repository."
        };
        let mut text = format!("{BASE_INSTRUCTIONS} {selection}");
        if self.has_path_alias() {
            if verified_source {
                text.push_str(" Optional projectPath is a lexical alias for other permitted tools only; node and explore reject it in the verified checkout profile.");
            } else {
                text.push_str(" Optional projectPath is a lexical alias within the configured root for its bound repository; it never opens a checkout.");
            }
        }
        if self.catalog.response_format() == crate::navigation_markdown::ResponseFormat::Markdown {
            if verified_source {
                text.push_str(" Node and explore return Markdown; the explicit local profile may display digest-matched checkout samples. Callers, callees and impact render indexed evidence only. Other tools return JSON.");
            } else {
                text.push_str(" Node, explore, callers, callees and impact return Markdown rendered from indexed evidence; source is never loaded from checkout. Other tools return JSON.");
            }
        }
        text
    }
    pub fn query(&self, name: &str, args: &Value) -> Result<Value> {
        self.query_maybe_cancel(name, args, None, &Default::default())
    }
    pub fn with_surface(mut self, enabled: bool, shared: bool) -> Self {
        if enabled {
            self.catalog.enable_upstream_surface(shared)
        }
        self
    }
    pub(crate) fn with_response_format(
        mut self,
        format: crate::navigation_markdown::ResponseFormat,
    ) -> Self {
        self.catalog.set_response_format(format);
        self
    }
    pub(crate) fn query_maybe_cancel(
        &self,
        name: &str,
        args: &Value,
        cancel: Option<CancellationToken>,
        access: &crate::archive_access::ReadAccess,
    ) -> Result<Value> {
        self.query_from_local(name, args, cancel, access, None, None, None)
    }
    fn query_from_local(
        &self,
        name: &str,
        args: &Value,
        cancel: Option<CancellationToken>,
        access: &crate::archive_access::ReadAccess,
        working: Option<&crate::worktree::LocalRoots>,
        freshness: Option<&crate::compat::freshness::LocalFreshness>,
        aliases: Option<&crate::project_alias::ProjectAliases>,
    ) -> Result<Value> {
        catalog::validate(name, args)?;
        // This profile refuses the path selector even for a foreign repo.
        // Do so before lexical alias dispatch can select an archive-only result.
        if freshness.is_some_and(|profile| profile.verified()) && matches!(name, "node" | "explore") {
            ensure!(
                args.get("projectPath").is_none(),
                "projectPath is unavailable for node and Explore in the verified checkout profile; select repo by ID"
            );
        }
        if let Some(path) = args["projectPath"].as_str() {
            if let Some(aliases) = aliases {
                let selected = aliases.select(path, args["repo"].as_str())?;
                return access.run(&self.db, |store| {
                    store.query_published_cancellable(selected, name, args, move || {
                        cancel.as_ref().is_some_and(|ct| ct.is_cancelled())
                    })
                });
            }
            let root = self
                .root
                .as_ref()
                .context("projectPath is unavailable; select an indexed repo by ID")?;
            let p = Path::new(path);
            ensure!(
                p.is_absolute()
                    && !p.components().any(|c| matches!(c, Component::ParentDir))
                    && p.starts_with(root),
                "projectPath outside configured project root"
            );
            ensure!(self.repo.is_some(), "--project-root must identify a --repo");
            if let Some(repo) = args["repo"].as_str() {
                ensure!(
                    self.repo.as_deref() == Some(repo),
                    "repo and projectPath select different repositories"
                );
            }
        }

        let repo = args["repo"].as_str().or(self.repo.as_deref());
        // This path is configured only by the local stdio operator. projectPath is never
        // a filesystem read, and a cross-repo or global query cannot inherit a notice.
        if let (Some(working), Some(selected)) = (working, self.repo.as_deref()) {
            if repo == Some(selected) && name != "list_repos" {
                let check = working.inspect()?;
                return access.run(&self.db, |s| {
                    check.query(s, selected, name, args, move || {
                        cancel.as_ref().is_some_and(|c| c.is_cancelled())
                    })
                });
            }
        }
        if let (Some(freshness), Some(selected)) = (freshness, self.repo.as_deref()) {
            if repo == Some(selected) && matches!(name, "node" | "explore") {
                return access.run(&self.db, |store| {
                    freshness.query(store, selected, name, args, cancel)
                });
            }
        }
        access.run(&self.db, |store| match cancel {
            Some(ct) => store.query_cancellable(repo, name, args, move || ct.is_cancelled()),
            None => store.query(repo, name, args),
        })
    }
}

/// Clones share a finite worker pool. A cancelled request never releases the
/// worker permit before the blocking read actually returns.
#[derive(Clone)]
pub struct GraphHandler {
    service: Service,
    access: crate::archive_access::ReadAccess,
    admission: ReadAdmission,
    local_worktree: Option<Arc<crate::worktree::LocalRoots>>,
    project_aliases: Option<Arc<crate::project_alias::ProjectAliases>>,
    local_navigation: bool,
    task_context: bool,
    checkout_task_context: Option<Arc<crate::local_task_context::CheckoutGrant>>,
    tool_validation_result: bool,
    omit_success_is_error: bool,
    local_freshness: Option<Arc<crate::compat::freshness::LocalFreshness>>,
    watch: Option<Arc<crate::watch_queue::Queue>>,
}
impl GraphHandler {
    pub fn new(service: Service, slots: Arc<Semaphore>) -> Self {
        Self {
            service,
            admission: ReadAdmission::new(slots, false),
            access: Default::default(),
            local_worktree: None,
            project_aliases: None,
            local_navigation: false,
            task_context: false,
            checkout_task_context: None,
            tool_validation_result: false,
            omit_success_is_error: false,
            local_freshness: None,
            watch: None,
        }
    }
    pub(crate) fn with_queue(mut self, enabled: bool) -> Self {
        self.admission = self.admission.with_queue(enabled);
        self
    }
    pub(crate) fn with_project_aliases(
        mut self,
        aliases: Option<crate::project_alias::ProjectAliases>,
    ) -> Self {
        self.project_aliases = aliases.map(Arc::new);
        self
    }
    /// Only the explicitly selected local stdio serve path enables this tool.
    pub(crate) fn with_local_navigation(mut self, enabled: bool) -> Self {
        self.local_navigation = enabled;
        self
    }
    /// Separate grant, never enabled by the ordinary catalog or remote entry points.
    pub(crate) fn with_task_context(mut self, enabled: bool) -> Self {
        self.task_context = enabled;
        self
    }
    /// Separate local stdio checkout-context grant. Ordinary tasks and other
    /// tools do not inherit this checkout or its dedicated held readers.
    pub(crate) fn with_checkout_task_context(mut self, root: Option<&Path>) -> Result<Self> {
        if let Some(root) = root {
            let repo = self.service.repo.as_deref().context("missing explicit repo")?;
            self.checkout_task_context = Some(Arc::new(
                crate::local_task_context::CheckoutGrant::new(root, &self.service.db, repo)?
            ));
        }
        Ok(self)
    }
    /// Local stdio compatibility only, after the normal tool allowlist.
    pub(crate) fn with_tool_validation_result(mut self, enabled: bool) -> Self {
        self.tool_validation_result = enabled;
        self
    }
    /// Use the optional success-field spelling of the MCP schema, without changing errors.
    pub(crate) fn with_omit_success_is_error(mut self, enabled: bool) -> Self {
        self.omit_success_is_error = enabled;
        self
    }
    fn successful_result(&self, text: String) -> CallToolResult {
        let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
        if self.omit_success_is_error {
            result.is_error = None;
        }
        result
    }
    pub(crate) fn with_local_freshness(mut self, root: Option<&Path>) -> Result<Self> {
        self.local_freshness = root
            .map(crate::compat::freshness::LocalFreshness::new)
            .transpose()?
            .map(Arc::new);
        Ok(self)
    }
    pub(crate) fn with_local_verified_source(mut self, root: Option<&Path>) -> Result<Self> {
        if let Some(root) = root {
            ensure!(self.local_freshness.is_none(), "conflicting checkout source profiles");
            self.local_freshness = Some(Arc::new(crate::compat::freshness::LocalFreshness::new_verified(root)?));
        }
        Ok(self)
    }
    #[cfg(test)]
    pub(crate) fn pending_available(&self) -> Option<usize> {
        self.admission.pending_available()
    }
    pub(crate) fn with_local_worktree(mut self, path: Option<PathBuf>) -> Result<Self> {
        if let Some(start) = path {
            self.local_worktree = Some(Arc::new(crate::worktree::LocalRoots::new(
                &start,
                self.service
                    .root
                    .as_deref()
                    .context("--project-root required")?,
            )?));
        }
        Ok(self)
    }
    pub(crate) fn with_watch(mut self, watch: Option<Arc<crate::watch_queue::Queue>>) -> Self {
        self.watch = watch;
        self
    }
    pub(crate) fn with_access(mut self, access: crate::archive_access::ReadAccess) -> Self {
        self.access = access;
        self
    }

    async fn run_local_request(
        &self,
        parent: CancellationToken,
        execute: impl FnOnce(&cg_core::Store, &str, CancellationToken) -> Result<String>
            + Send
            + 'static,
    ) -> Result<CallToolResponse, ErrorData> {
        let service = self.service.clone();
        let access = self.access.clone();
        let reply = run_job(self.admission.clone(), parent, move |ct| {
            let repo = service.repo.as_deref().context("missing explicit repo")?;
            let text = access.run(&service.db, |store| execute(store, repo, ct.clone()))?;
            ensure!(!ct.is_cancelled(), "request cancelled");
            Ok::<_, anyhow::Error>(text)
        })
        .await?;
        Ok(match reply {
            Ok(text) => self.successful_result(text),
            Err(err) => CallToolResult::error(vec![ContentBlock::text(err.to_string())]),
        }
        .into())
    }
}
const BASE_INSTRUCTIONS: &str = "Read-only indexed snapshots, not the live filesystem. Use tools/list for the available operations and selectors.";
pub(crate) fn info(instructions: impl Into<String>) -> ServerConfig {
    ServerConfig::new(
        ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_prompts()
            .build(),
    )
    .with_server_info(Implementation::new("codeweave", env!("CARGO_PKG_VERSION")))
    .with_instructions(instructions)
}
pub(crate) fn cancelled() -> ErrorData {
    ErrorData::internal_error("request cancelled", None)
}
pub(crate) fn busy() -> ErrorData {
    ErrorData::internal_error("concurrency limit reached; retry", None)
}

impl ServerHandler for GraphHandler {
    fn get_info(&self) -> ServerConfig {
        let verified_source = self.local_freshness.as_ref().is_some_and(|p| p.verified());
        let mut instructions = self.service.instructions(verified_source);
        if self.project_aliases.is_some() {
            instructions.push_str(" Optional projectPath selects an exact operator-configured lexical alias to an already published repository; it never opens a checkout. Otherwise select repo by ID as before.");
        }
        if self.local_navigation {
            instructions.push_str(" Local navigation accepts exact node IDs and the current revision only in the configured repository; it never reads source from a checkout.");
        }
        if self.task_context {
            instructions.push_str(" Local task context accepts query text and the current revision of the configured repository; it returns bounded indexed JSON, never live checkout text.");
        }
        if self.checkout_task_context.is_some() {
            instructions.push_str(" The independently granted checkout task-context tool accepts query text and the exact current revision of the fixed repository; code bodies are sampled only at matching indexed digests in the operator-bound checkout, with no retained fallback.");
        }
        if verified_source {
            instructions.push_str(" Local node/explore can display bounded verified checkout samples at the indexed digest for the configured repository. Both reject projectPath, even for foreign repositories. Foreign repo ID queries remain archive-only. Drifted, absent or withheld primary bodies are not displayed. Explore may report bounded lexical syntax from complete displayed digest-matched primary callable bodies; these are not resolved targets.");
        } else if self.local_freshness.is_some() {
            instructions.push_str(" Local node/explore may additionally sample returned indexed files in the operator-bound checkout for digest freshness; snippets and line references remain archived evidence, never live text.");
        }
        info(instructions)
    }
    async fn list_tools(
        &self,
        params: Option<PaginatedRequestParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        if params.and_then(|p| p.cursor).is_some() {
            return Err(ErrorData::invalid_params("invalid cursor", None));
        }
        let count = if self
            .service
            .catalog
            .needs_count(self.service.repo.as_deref())
        {
            let service = self.service.clone();
            let access = self.access.clone();
            run_job(self.admission.clone(), ctx.ct, move |_| {
                access
                    .run(&service.db, |store| {
                        store.selected_file_count(service.repo.as_deref())
                    })
                    .ok()
                    .flatten()
            })
            .await?
        } else {
            None
        };
        let mut tools = self.service.catalog.list_scoped(
            count,
            self.service.has_path_alias(),
            self.project_aliases.is_some(),
            self.local_freshness.as_ref().is_some_and(|p| p.verified()),
        );
        if self.local_navigation {
            tools.push(crate::local_navigation_cli::mcp_tool());
        }
        if self.task_context {
            tools.push(crate::local_task_context::mcp_tool());
        }
        if self.checkout_task_context.is_some() {
            tools.push(crate::local_task_context::checkout_tool());
        }
        Ok(ListToolsResult::with_all_items(tools))
    }
    async fn call_tool(
        &self,
        req: CallToolRequestParams,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let invalid = |e: anyhow::Error| ErrorData::invalid_params(e.to_string(), None);
        if self.local_navigation && req.name == crate::local_navigation_cli::MCP_TOOL_NAME {
            let request = crate::local_navigation_cli::McpRequest::decode(Value::Object(
                req.arguments.unwrap_or_default(),
            ))
            .map_err(invalid)?;
            return self
                .run_local_request(ctx.ct, move |store, repo, stopped| {
                    request.execute(store, repo, move || stopped.is_cancelled())
                })
                .await;
        }
        if self.task_context && req.name == crate::local_task_context::MCP_TOOL_NAME {
            let request = crate::local_task_context::McpRequest::decode(Value::Object(
                req.arguments.unwrap_or_default(),
            ))
            .map_err(invalid)?;
            return self
                .run_local_request(ctx.ct, move |store, repo, stopped| {
                    request.execute(store, repo, move || stopped.is_cancelled())
                })
                .await;
        }
        if req.name == crate::local_task_context::CHECKOUT_TOOL_NAME {
            if let Some(grant) = self.checkout_task_context.clone() {
                let request = crate::local_task_context::McpRequest::decode(Value::Object(
                    req.arguments.unwrap_or_default(),
                )).map_err(invalid)?;
                let reply = run_job(self.admission.clone(), ctx.ct, move |ct| {
                    let text = grant.execute(request, ct.clone())?;
                    ensure!(!ct.is_cancelled(), "request cancelled");
                    Ok::<_, anyhow::Error>(text)
                }).await?;
                return Ok(match reply {
                    Ok(text) => self.successful_result(text),
                    Err(err) => CallToolResult::error(vec![ContentBlock::text(err.to_string())]),
                }.into());
            }
        }
        let name = self.service.catalog.authorize(&req.name).map_err(invalid)?;
        let args = Value::Object(req.arguments.unwrap_or_default());
        if self.tool_validation_result && !ctx.ct.is_cancelled() {
            if let Err(err) = catalog::validate_tool_result(name, &args) {
                return Ok(CallToolResult::error(vec![ContentBlock::text(err.to_string())]).into());
            }
        } else {
            catalog::validate(name, &args).map_err(invalid)?;
        }
        let service = self.service.clone();
        let access = self.access.clone();
        let working = self.local_worktree.clone();
        let freshness = self.local_freshness.clone();
        let verified_source = freshness.as_ref().is_some_and(|p| p.verified());
        let aliases = self.project_aliases.clone();
        let watch = self.watch.clone();
        let reply = run_job(self.admission.clone(), ctx.ct, move |ct| {
            let response = service.query_from_local(
                name,
                &args,
                Some(ct),
                &access,
                working.as_deref(),
                freshness.as_deref(),
                aliases.as_deref(),
            )?;
            let text = bounded_json(&response)?;
            let text = if service.catalog.response_format()
                == crate::navigation_markdown::ResponseFormat::Markdown
                && crate::navigation_markdown::supports(name)
            {
                if verified_source {
                    crate::navigation_markdown::render_verified(
                        name, &response, crate::navigation_markdown::number_lines(),
                    )?
                } else {
                    crate::navigation_markdown::render(
                        name, &response, crate::navigation_markdown::number_lines(),
                    )?
                }
            } else {
                text
            };
            let meta = watch
                .as_ref()
                .filter(|_| {
                    name != "list_repos"
                        && service.repo.is_some()
                        && response["repo"].as_str() == service.repo.as_deref()
                })
                .map(|q| {
                    MetaObject(serde_json::Map::from_iter([(
                        "codeweave/watch".to_owned(),
                        q.read_receipt(),
                    )]))
                });
            Ok::<_, anyhow::Error>((text, meta))
        })
        .await?;
        Ok(match reply {
            Ok((text, meta)) => self.successful_result(text).with_meta(meta),
            Err(err) => CallToolResult::error(vec![ContentBlock::text(err.to_string())]),
        }
        .into())
    }
}

fn bounded_json(response: &Value) -> Result<String> {
    use std::io::{self, Write};
    struct Limited(Vec<u8>);
    impl Write for Limited {
        fn write(&mut self, chunk: &[u8]) -> io::Result<usize> {
            if chunk.len() > RESULT_LIMIT - self.0.len() {
                return Err(io::Error::other(
                    "response exceeds transport budget; narrow query",
                ));
            }
            self.0.extend_from_slice(chunk);
            Ok(chunk.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut buffer = Limited(Vec::new());
    serde_json::to_writer(&mut buffer, response)?;
    Ok(String::from_utf8(buffer.0)?)
}

pub(crate) fn admission_error(denial: Denial) -> ErrorData {
    match denial {
        Denial::Busy => busy(),
        Denial::Cancelled => cancelled(),
    }
}

async fn run_job<T: Send + 'static>(
    admission: ReadAdmission,
    parent: CancellationToken,
    job: impl FnOnce(CancellationToken) -> T + Send + 'static,
) -> Result<T, ErrorData> {
    // The blocking worker owns the permit, including after the outer future
    // returns or the socket disappears. An SDK drop cancels its own child.
    let ct = parent.child_token();
    let _on_drop = ct.clone().drop_guard();
    let permit = admission
        .acquire(Some(&ct))
        .await
        .map_err(admission_error)?;
    let worker_ct = ct.clone();
    if ct.is_cancelled() {
        return Err(cancelled());
    }
    let task = tokio::task::spawn_blocking(move || {
        let _slot = permit;
        job(worker_ct)
    });
    tokio::select! {
        biased;
        _=ct.cancelled()=>Err(cancelled()),
        res=task=>res.map_err(|_|ErrorData::internal_error("query worker failed",None)),
    }
}

pub async fn stdio<S: ServerHandler>(service: S) -> Result<()> {
    let (r, w) = stdio_pipes();
    let transport = AsyncRwTransport::new(r, w).with_max_line_length(REQUEST_LIMIT);
    let running = service
        .serve(transport)
        .await
        .map_err(|_| anyhow::anyhow!("MCP startup failed"))?;
    running.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;
    #[test]
    fn bytes_limit_is_inclusive_for_serialized_not_raw_text() {
        let text = "a".repeat(RESULT_LIMIT - 2);
        assert_eq!(bounded_json(&json!(text)).unwrap().len(), RESULT_LIMIT);
        assert!(bounded_json(&json!(format!("{text}a"))).is_err());
        assert!(bounded_json(&json!("\n".repeat(RESULT_LIMIT / 2))).is_err());
    }
    #[tokio::test]
    async fn cancellation_holds_slot_until_blocking_worker_really_exits() {
        let slots = Arc::new(Semaphore::new(1));
        let ct = CancellationToken::new();
        let (entered, started) = tokio::sync::oneshot::channel();
        let (release, hold) = std::sync::mpsc::channel();
        let (done, finished) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(run_job(
            ReadAdmission::new(slots.clone(), false),
            ct.clone(),
            move |token| {
                entered.send(()).unwrap();
                hold.recv_timeout(Duration::from_secs(3)).unwrap();
                done.send(token.is_cancelled()).unwrap();
            },
        ));
        started.await.unwrap();
        assert!(
            run_job(ReadAdmission::new(slots.clone(), false), ct.clone(), |_| ())
                .await
                .is_err()
        );
        ct.cancel();
        assert!(task.await.unwrap().is_err());
        assert_eq!(slots.available_permits(), 0);
        release.send(()).unwrap();
        assert!(finished.await.unwrap());
        let permit = tokio::time::timeout(Duration::from_secs(2), slots.acquire())
            .await
            .unwrap()
            .unwrap();
        drop(permit);
        assert!(run_job(ReadAdmission::new(slots, false), ct, |_| panic!(
            "pre-cancelled work started"
        ))
        .await
        .is_err());
    }
    #[tokio::test]
    async fn queued_cancellation_never_starts_work_and_active_worker_retains_slot() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let slots = Arc::new(Semaphore::new(1));
        let admission = ReadAdmission::new(slots.clone(), true);
        let active_ct = CancellationToken::new();
        let (entered, started) = tokio::sync::oneshot::channel();
        let (release, hold) = std::sync::mpsc::channel();
        let active = tokio::spawn(run_job(admission.clone(), active_ct.clone(), move |_| {
            entered.send(()).unwrap();
            hold.recv_timeout(Duration::from_secs(3)).unwrap();
        }));
        started.await.unwrap();
        let waiting_ct = CancellationToken::new();
        let ran = Arc::new(AtomicBool::new(false));
        let seen = ran.clone();
        let mut waiting = Box::pin(run_job(admission.clone(), waiting_ct.clone(), move |_| {
            seen.store(true, Ordering::SeqCst)
        }));
        tokio::select! { biased; _ = &mut waiting => panic!("queued worker ran early"), _ = tokio::task::yield_now() => {} }
        waiting_ct.cancel();
        assert_eq!(waiting.await.unwrap_err().message, cancelled().message);
        assert!(!ran.load(Ordering::SeqCst));
        active_ct.cancel();
        assert!(active.await.unwrap().is_err());
        assert_eq!(slots.available_permits(), 0);
        let seen = ran.clone();
        let mut later = Box::pin(run_job(admission, CancellationToken::new(), move |_| {
            seen.store(true, Ordering::SeqCst)
        }));
        tokio::select! { biased; _ = &mut later => panic!("cancelled active worker released slot early"), _ = tokio::task::yield_now() => {} }
        release.send(()).unwrap();
        later.await.unwrap();
        assert!(ran.load(Ordering::SeqCst));
        assert_eq!(slots.available_permits(), 1);
    }

    #[tokio::test]
    async fn dropped_sdk_future_and_panicking_worker_return_permits() {
        let slots = Arc::new(Semaphore::new(1));
        let (tx, rx) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(run_job(
            ReadAdmission::new(slots.clone(), false),
            CancellationToken::new(),
            move |token| {
                tx.send(()).unwrap();
                let start = std::time::Instant::now();
                while !token.is_cancelled() {
                    assert!(start.elapsed() < Duration::from_secs(3));
                    std::thread::sleep(Duration::from_millis(2));
                }
            },
        ));
        rx.await.unwrap();
        task.abort();
        let _ = task.await;
        let permit = tokio::time::timeout(Duration::from_secs(4), slots.acquire())
            .await
            .unwrap()
            .unwrap();
        drop(permit);
        let err = run_job(
            ReadAdmission::new(slots.clone(), false),
            CancellationToken::new(),
            |_| panic!("worker fixture"),
        )
        .await
        .unwrap_err();
        assert!(err.message.contains("worker failed"));
        assert_eq!(slots.available_permits(), 1);
    }
}

#[cfg(test)]
#[path = "rpc/local_navigation_tests.rs"]
mod local_navigation_tests;
