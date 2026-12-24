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
