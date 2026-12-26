//! Explicit local MCP adapters for the existing task-context projections.
use crate::local_transport::{encode, valid_identity};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Map, Value};

pub(super) const MCP_TOOL_NAME: &str = "spannercg_task_context";
pub(super) const CHECKOUT_TOOL_NAME: &str = "spannercg_task_context_checkout";

/// Grant-local readers are held at startup; ordinary tools keep their existing
/// archive access behavior. Only this tool can use the fixed checkout.
pub(super) struct CheckoutGrant {
    source: crate::compat::LocalCheckoutContext,
    readers: std::sync::Arc<crate::archive_access::Pool>,
    repo: String,
}
impl CheckoutGrant {
    pub(super) fn new(root: &std::path::Path, db: &std::path::Path, repo: &str) -> Result<Self> {
        let source = crate::compat::LocalCheckoutContext::new(root)?;
        let readers = crate::archive_access::Pool::open(db)?;
        readers.run(|store| source.validate(store, repo))?;
        Ok(Self { source, readers, repo: repo.to_owned() })
    }

    pub(super) fn execute(
        &self,
        request: McpRequest,
        cancel: tokio_util::sync::CancellationToken,
    ) -> Result<String> {
        let result = self.readers.run(|store| self.source.query(
            store, &self.repo, &request.revision, &request.arguments, cancel.clone(),
        ))?;
        ensure!(!cancel.is_cancelled(), "request cancelled");
        encode_context(&result)
    }
}

pub(super) struct McpRequest {
    revision: String,
    arguments: Value,
}
impl McpRequest {
    pub(super) fn decode(mut value: Value) -> Result<Self> {
        let fields = value
            .as_object_mut()
            .context("task context arguments must be an object")?;
        let revision = fields
            .remove("atRevision")
            .context("atRevision is required")?;
        let revision = revision
            .as_str()
            .filter(|v| valid_identity(v))
            .context("invalid atRevision")?
            .to_owned();
        ensure!(
            !fields.contains_key("repo"),
            "repository is selected by the operator"
        );
        // The core validator rejects any other unknown options, including
        // projectPath. No request field can select another repository or host file.
        cg_core::task_context::validate_arguments(&value)?;
        Ok(Self {
            revision,
            arguments: value,
        })
    }
    pub(super) fn execute(
        self,
        store: &cg_core::Store,
        repo: &str,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<String> {
        let value = store.task_context_cancellable(repo, &self.revision, &self.arguments, stop)?;
        encode_context(&value)
    }
}
fn encode_context(value: &Value) -> Result<String> {
    let mut bytes = encode(value, cg_core::task_context::JSON_BOUND, "task context")?;
    bytes.pop(); // MCP text is compact JSON; the CLI encoder adds a line ending.
    Ok(String::from_utf8(bytes)?)
}

/// Separate local discovery entry, intentionally absent from the ordinary catalog.
pub(super) fn mcp_tool() -> rmcp::model::Tool {
    tool(MCP_TOOL_NAME, "Ranked bounded task context from one indexed revision; returns typed graph evidence and retained source only.")
}
pub(super) fn checkout_tool() -> rmcp::model::Tool {
    tool(CHECKOUT_TOOL_NAME, "Ranked bounded task context from one indexed revision; bodies are sampled only from the fixed operator-granted checkout at matching indexed digests, with no retained fallback.")
}
fn tool(name: &'static str, description: &'static str) -> rmcp::model::Tool {
    use rmcp::model::{Tool, ToolAnnotations};
    let shape = Map::from_iter([
        ("type".into(), json!("object")),
        (
            "properties".into(),
            json!({
                "atRevision":{"type":"string","minLength":1,"maxLength":4096,
                    "description":"Exact current published revision, at most 4096 UTF-8 bytes."},
                "query":{"type":"string","maxLength":4096,
                    "description":"Task text, at most 4096 UTF-8 bytes; empty returns empty context."},
                "maxNodes":{"type":"integer","minimum":0,"maximum":32,"default":24},
                "depth":{"type":"integer","minimum":0,"maximum":2,"default":1},
                "maxCodeBlocks":{"type":"integer","minimum":0,"maximum":8,"default":3},
                "maxCodeBlockSize":{"type":"integer","minimum":0,"maximum":4096,"default":2000},
                "includeCode":{"type":"boolean","default":true}
            }),
        ),
        ("required".into(), json!(["atRevision", "query"])),
        ("additionalProperties".into(), json!(false)),
    ]);
    Tool::new(
        name,
        description,
        shape,
    ).with_annotations(ToolAnnotations::new()
        .read_only(true).destructive(false).idempotent(true).open_world(false))
}
