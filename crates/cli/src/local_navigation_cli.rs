//! Strict local transport for the existing source-free graph navigation SDK.
use super::local_transport::{self, object, valid_identity};
use anyhow::{ensure, Result};
use cg_core::{LocalDirection, LocalTraverseOptions, ReadView};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{io::Read, path::Path};

const REPLY_BYTES: usize = 512 * 1024;
const HARD_LIMIT: usize = 4096;

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "camelCase", deny_unknown_fields)]
enum WireRequest {
    Bfs {
        id: String,
        #[serde(default, deserialize_with = "object")]
        options: LocalTraverseOptions,
    },
    Dfs {
        id: String,
        #[serde(default, deserialize_with = "object")]
        options: LocalTraverseOptions,
    },
    Path {
        id: String,
        to: String,
        #[serde(default, rename = "edgeKinds")]
        edge_kinds: Vec<String>,
    },
    Hierarchy {
        id: String,
    },
    CallGraph {
        id: String,
        #[serde(default = "call_depth")]
        depth: usize,
    },
    Usages {
        id: String,
    },
}
fn call_depth() -> usize {
    2
}

struct Request {
    operation: &'static str,
    arguments: Value,
}
pub(super) const MCP_TOOL_NAME: &str = "spannercg_navigate_index";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct McpWireRequest {
    at_revision: String,
    #[serde(deserialize_with = "object")]
    request: WireRequest,
}

pub(super) struct McpRequest {
    revision: String,
    request: Request,
}
impl McpRequest {
    pub(super) fn decode(value: Value) -> Result<Self> {
        // rmcp has already decoded the arguments map. This cannot recover raw
        // duplicate keys; the direct-byte CLI decoder remains unchanged.
        ensure!(value.is_object(), "navigation arguments must be an object");
        ensure!(
            local_transport::encode(&value, local_transport::REQUEST_BYTES, "navigation request")
                .is_ok(),
            "navigation request exceeds 2 MiB"
        );
        let wire: McpWireRequest = serde_json::from_value(value)
            .map_err(|_| anyhow::anyhow!("invalid navigation request; consult tools/list"))?;
        ensure!(valid_identity(&wire.at_revision), "invalid atRevision");
        Ok(Self {
            revision: wire.at_revision,
            request: wire.request.into_request()?,
        })
    }

    pub(super) fn execute(
        self,
        store: &cg_core::Store,
        repo: &str,
        stop: impl Fn() -> bool + Send + 'static,
    ) -> Result<String> {
        let value = store.navigate_local_cancellable(
            repo,
            &self.revision,
            self.request.operation,
            &self.request.arguments,
            stop,
        )?;
        let mut bytes = local_transport::encode(&value, REPLY_BYTES, "navigate-index")?;
        // The shared CLI encoder appends one newline; the MCP content is JSON text.
        bytes.pop();
        Ok(String::from_utf8(bytes)?)
    }
}

/// Separate discovery entry, never a member of the ordinary tool catalog.
pub(super) fn mcp_tool() -> rmcp::model::Tool {
    use rmcp::model::{Tool, ToolAnnotations};
    use serde_json::Map;

    let identity = json!({
        "type": "string", "minLength": 1, "maxLength": 4096,
        "description": "Exact nonblank text, at most 4096 UTF-8 bytes, no control characters."
    });
    let kinds = json!({
        "type": "array", "maxItems": 64, "default": [],
        "items": {"type":"string","minLength":1,"maxLength":128,
                  "description":"Nonempty kind, at most 128 UTF-8 bytes."}
    });
    let bound = |default| json!({"type":"integer","minimum":0,"maximum":4096,"default":default});
    let options = json!({
        "type":"object", "additionalProperties":false,
        "properties":{
            "maxDepth":bound(64), "limit":bound(1000),
            "includeStart":{"type":"boolean","default":true},
            "direction":{"type":"string","enum":["outgoing","incoming","both"],"default":"outgoing"},
            "nodeKinds":kinds.clone(), "edgeKinds":kinds.clone()
        }
    });
    let branch = |operation: &str, extra: &[(&str, Value)], required: &[&str]| {
        let mut properties = Map::from_iter([
            (
                "operation".into(),
                json!({"type":"string","const":operation}),
            ),
            ("id".into(), identity.clone()),
        ]);
        properties.extend(
            extra
                .iter()
                .map(|(name, value)| ((*name).into(), value.clone())),
        );
        let mut mandatory = vec!["operation", "id"];
        mandatory.extend_from_slice(required);
        json!({"type":"object","properties":properties,"required":mandatory,"additionalProperties":false})
    };
    let request = json!({"oneOf":[
        branch("bfs", &[("options",options.clone())], &[]),
        branch("dfs", &[("options",options)], &[]),
        branch("path", &[("to",identity.clone()),("edgeKinds",kinds)], &["to"]),
        branch("hierarchy", &[], &[]),
        branch("callGraph", &[("depth",bound(2))], &[]),
        branch("usages", &[], &[])
    ]});
    let shape = Map::from_iter([
        ("type".into(), json!("object")),
        (
            "properties".into(),
            json!({"atRevision":identity,"request":request}),
        ),
        ("required".into(), json!(["atRevision", "request"])),
        ("additionalProperties".into(), Value::Bool(false)),
    ]);
    Tool::new(
        MCP_TOOL_NAME,
        "Read indexed graph by exact ID and current revision in the configured local repository; source-free static evidence, partial results possible.",
        shape,
    )
    .with_annotations(
        ToolAnnotations::new()
            .read_only(true)
            .destructive(false)
            .idempotent(true)
            .open_world(false),
    )
}

fn identity(id: &str) -> Result<()> {
    ensure!(valid_identity(id), "invalid graph node id");
    Ok(())
}
fn kinds(values: &[String]) -> Result<()> {
    ensure!(
        values.len() <= 64 && values.iter().all(|v| !v.is_empty() && v.len() <= 128),
        "invalid graph kind filter"
    );
    Ok(())
}
fn walk(options: LocalTraverseOptions) -> Result<Value> {
    ensure!(
        options.limit <= HARD_LIMIT && options.max_depth <= HARD_LIMIT,
        "graph bound exceeds {HARD_LIMIT}"
    );
    kinds(&options.node_kinds)?;
    kinds(&options.edge_kinds)?;
    let direction = match options.direction {
        LocalDirection::Outgoing => "outgoing",
        LocalDirection::Incoming => "incoming",
        LocalDirection::Both => "both",
    };
    Ok(json!({
        "maxDepth": options.max_depth,
        "limit": options.limit,
        "includeStart": options.include_start,
        "direction": direction,
        "nodeKinds": options.node_kinds,
        "edgeKinds": options.edge_kinds,
    }))
}
impl WireRequest {
    fn into_request(self) -> Result<Request> {
        let (operation, id, fields) = match self {
            Self::Bfs { id, options } => ("bfs", id, json!({"options": walk(options)?})),
            Self::Dfs { id, options } => ("dfs", id, json!({"options": walk(options)?})),
            Self::Path { id, to, edge_kinds } => {
                identity(&to)?;
                kinds(&edge_kinds)?;
                ("path", id, json!({"to": to, "edgeKinds": edge_kinds}))
            }
            Self::Hierarchy { id } => ("hierarchy", id, json!({})),
            Self::CallGraph { id, depth } => {
                // The SDK validates depth only for an existing root. Validate even on a miss.
                ensure!(depth <= HARD_LIMIT, "graph bound exceeds {HARD_LIMIT}");
                ("callGraph", id, json!({"depth": depth}))
            }
            Self::Usages { id } => ("usages", id, json!({})),
        };
        identity(&id)?;
        let mut arguments = fields;
        arguments["id"] = json!(id);
        Ok(Request {
            operation,
            arguments,
        })
    }
}
fn read_request(input: impl Read) -> Result<Request> {
    local_transport::read::<WireRequest>(input, "navigate-index")?.into_request()
}
fn reply(view: &ReadView<'_>, repo: &str, _revision: &str, request: Request) -> Result<Vec<u8>> {
    let graph = view.local_graph(repo)?;
    let result = graph.navigate(request.operation, &request.arguments)?;
    local_transport::encode(&result, REPLY_BYTES, "navigate-index")
}
pub(super) fn run(db: &Path, repo: &str, expected: Option<&str>) -> Result<()> {
    local_transport::run(
        db,
        repo,
        expected,
        "navigate-index",
        |input| read_request(input),
        reply,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_decoded_arguments_require_exact_revision_and_typed_operation() {
        let request = McpRequest::decode(json!({
            "atRevision": " revision ", "request": {"operation": "bfs", "id": " n "}
        }))
        .unwrap();
        assert_eq!(request.revision, " revision ");
        assert_eq!(request.request.operation, "bfs");
        assert_eq!(request.request.arguments["id"], " n ");
        assert_eq!(
            request.request.arguments["options"]["direction"],
            "outgoing"
        );
        for invalid in [
            json!([]),
            json!({"request":{"operation":"usages","id":"n"}}),
            json!({"atRevision":" ","request":{"operation":"usages","id":"n"}}),
            json!({"atRevision":"r\n","request":{"operation":"usages","id":"n"}}),
            json!({"atRevision":"é".repeat(2049),"request":{"operation":"usages","id":"n"}}),
            json!({"atRevision":null,"request":{"operation":"usages","id":"n"}}),
            json!({"atRevision":"r","repo":"other","request":{"operation":"usages","id":"n"}}),
            json!({"atRevision":"r","request":null}),
            json!({"atRevision":"r","request":["bfs","n"]}),
            json!({"atRevision":"r","request":{"operation":"bfs","id":"n","options":[64,1000,true,"outgoing",[],[]]}}),
            json!({"atRevision":"r","request":{"operation":"callGraph","id":"missing","depth":4097}}),
            json!({"atRevision":"r","request":{"operation":"usages","id":"n","projectPath":"/elsewhere"}}),
            json!({"atRevision":"x".repeat(local_transport::REQUEST_BYTES),"request":{"operation":"usages","id":"n"}}),
        ] {
            assert!(McpRequest::decode(invalid).is_err());
        }
        assert!(McpRequest::decode(json!({
            "atRevision":"é".repeat(2048), "request":{"operation":"callGraph","id":"missing","depth":4096}
        }))
        .is_ok());
    }

    #[test]
    fn maps_exact_six_operations_and_sdk_defaults() {
        let request = read_request(br#"{"operation":"bfs","id":" N "}"#.as_slice()).unwrap();
        assert_eq!(request.operation, "bfs");
        assert_eq!(
            request.arguments,
            json!({"id":" N ","options":{"maxDepth":64,"limit":1000,"includeStart":true,"direction":"outgoing","nodeKinds":[],"edgeKinds":[]}})
        );
        let request = read_request(br#"{"operation":"dfs","id":"n","options":{"maxDepth":0,"limit":4096,"includeStart":false,"direction":"incoming","nodeKinds":["class"],"edgeKinds":["calls"]}}"#.as_slice()).unwrap();
        assert_eq!(request.operation, "dfs");
        assert_eq!(
            request.arguments,
            json!({"id":"n","options":{"maxDepth":0,"limit":4096,"includeStart":false,"direction":"incoming","nodeKinds":["class"],"edgeKinds":["calls"]}})
        );
        for (request, operation, arguments) in [
            (
                r#"{"operation":"path","id":"n","to":"m"}"#,
                "path",
                json!({"id":"n","to":"m","edgeKinds":[]}),
            ),
            (
                r#"{"operation":"path","id":"n","to":"m","edgeKinds":["calls"]}"#,
                "path",
                json!({"id":"n","to":"m","edgeKinds":["calls"]}),
            ),
            (
                r#"{"operation":"hierarchy","id":"n"}"#,
                "hierarchy",
                json!({"id":"n"}),
            ),
            (
                r#"{"operation":"callGraph","id":"n"}"#,
                "callGraph",
                json!({"id":"n","depth":2}),
            ),
            (
                r#"{"operation":"callGraph","id":"n","depth":0}"#,
                "callGraph",
                json!({"id":"n","depth":0}),
            ),
            (
                r#"{"operation":"usages","id":"n"}"#,
                "usages",
                json!({"id":"n"}),
            ),
        ] {
            let decoded = read_request(request.as_bytes()).unwrap();
            assert_eq!(decoded.operation, operation);
            assert_eq!(decoded.arguments, arguments);
        }
        let both = read_request(
            br#"{"operation":"bfs","id":"n","options":{"direction":"both"}}"#.as_slice(),
        )
        .unwrap();
        assert_eq!(both.arguments["options"]["direction"], "both");
    }

    #[test]
    fn rejects_nonobjects_and_duplicate_unknown_or_invalid_wire_fields() {
        for invalid in [
            r#"null"#,
            r#"[]"#,
            r#"["bfs","n"]"#,
            r#"{}"#,
            r#"{"operation":"Bfs","id":"n"}"#,
            r#"{"operation":"bfs","oper\u0061tion":"dfs","id":"n"}"#,
            r#"{"operation":"usages","id":"n","\u0069d":"m"}"#,
            r#"{"operation":"bfs","id":"n","options":null}"#,
            r#"{"operation":"bfs","id":"n","options":[]}"#,
            r#"{"operation":"dfs","id":"n","options":[64,1000,true,"outgoing",[],[]]}"#,
            r#"{"operation":"dfs","id":"n","options":{"maxDepth":1,"max\u0044epth":2}}"#,
            r#"{"operation":"bfs","id":"n","options":{"direction":"outgoing","direction":"both"}}"#,
            r#"{"operation":"bfs","id":"n","options":{"nodeKinds":[],"nodeKinds":[]}}"#,
            r#"{"operation":"bfs","id":"n","options":{"extra":0}}"#,
            r#"{"operation":"bfs","id":"n","options":{"maxDepth":-1}}"#,
            r#"{"operation":"bfs","id":"n","options":{"limit":1.0}}"#,
            r#"{"operation":"bfs","id":"n","options":{"direction":null}}"#,
            r#"{"operation":"dfs","id":"n","options":{"direction":"reverse"}}"#,
            r#"{"operation":"dfs","id":"n","options":{"edgeKinds":[null]}}"#,
            r#"{"operation":"path","id":"n"}"#,
            r#"{"operation":"path","id":"n","to":null}"#,
            r#"{"operation":"path","id":"n","to":"m","edgeKinds":null}"#,
            r#"{"operation":"path","id":"n","to":"m","options":{}}"#,
            r#"{"operation":"hierarchy","id":"n","depth":2}"#,
            r#"{"operation":"callGraph","id":"n","depth":null}"#,
            r#"{"operation":"callGraph","id":"n","depth":2,"options":{}}"#,
            r#"{"operation":"usages","id":"n","edgeKinds":[]}"#,
            r#"{"operation":"usages","id":"n"}{"operation":"usages","id":"n"}"#,
        ] {
            assert!(
                read_request(invalid.as_bytes()).is_err(),
                "accepted {invalid}"
            );
        }
        assert!(read_request(&b"{\"operation\":\"bfs\",\"id\":\"\xff\"}"[..]).is_err());
    }

    #[test]
    fn validates_id_and_operation_bounds_even_for_missing_nodes() {
        for request in [
            json!({"operation":"bfs","id":" "}),
            json!({"operation":"usages","id":"x\n"}),
            json!({"operation":"usages","id":"é".repeat(2049)}),
            json!({"operation":"path","id":"missing","to":""}),
            json!({"operation":"bfs","id":"missing","options":{"maxDepth":4097}}),
            json!({"operation":"dfs","id":"missing","options":{"limit":4097}}),
            json!({"operation":"callGraph","id":"missing","depth":4097}),
            json!({"operation":"bfs","id":"missing","options":{"nodeKinds":vec!["n";65]}}),
            json!({"operation":"dfs","id":"missing","options":{"edgeKinds":[""]}}),
            json!({"operation":"path","id":"missing","to":"m","edgeKinds":["é".repeat(65)]}),
        ] {
            assert!(
                read_request(serde_json::to_vec(&request).unwrap().as_slice()).is_err(),
                "accepted {request}"
            );
        }
        let boundary = json!({"operation":"bfs","id":"é".repeat(2048),"options":{"maxDepth":4096,"limit":0,"nodeKinds":vec!["x".repeat(128);64]}});
        assert!(read_request(serde_json::to_vec(&boundary).unwrap().as_slice()).is_ok());
        assert!(read_request(
            br#"{"operation":"callGraph","id":"missing","depth":4096}"#.as_slice()
        )
        .is_ok());
    }

    #[test]
    fn encoded_transport_budgets_include_escaping_and_input_whitespace() {
        let mut input = br#"{"operation":"usages","id":"n"}"#.to_vec();
        input.resize(local_transport::REQUEST_BYTES, b' ');
        assert!(read_request(input.as_slice()).is_ok());
        input.push(b' ');
        assert!(read_request(input.as_slice()).is_err());
        let mut value = "\u{1}".repeat((REPLY_BYTES - 2) / 6);
        value.extend(std::iter::repeat_n('x', REPLY_BYTES - 2 - 6 * value.len()));
        let output = local_transport::encode(&value, REPLY_BYTES, "navigate-index").unwrap();
        assert_eq!(output.len(), REPLY_BYTES + 1);
        assert_eq!(output.last(), Some(&b'\n'));
        value.push('x');
        assert!(local_transport::encode(&value, REPLY_BYTES, "navigate-index").is_err());
    }
}
