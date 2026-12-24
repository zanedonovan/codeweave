//! Local stdin/stdout transport for source-free metadata from one published view.
use anyhow::{ensure, Context, Result};
use cg_core::{BatchNode, CatalogEdgeScope, CatalogNodeSelector, LocalIndexRequest, ReadView};
use serde::de::{value::MapAccessDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::BTreeMap,
    fmt,
    io::{self, Read, Write},
    marker::PhantomData,
    path::Path,
};

const REQUEST_BYTES: usize = 2 * 1024 * 1024;
const CATALOG_REPLY_BYTES: usize = 512 * 1024;
const BATCH_REPLY_BYTES: usize = 4 * 1024 * 1024;

// Require objects, not serde's alternative sequence representations of structs.
// Deserialize the map directly so duplicate (including escaped) keys survive.
fn object<'de, D, T>(d: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> std::result::Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Object(PhantomData))
}

// The transport has one extra operation and deliberately uses an empty struct
// for stats (rejecting unexpected fields even for an otherwise unit variant).
#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "camelCase", deny_unknown_fields)]
enum WireRequest {
    Stats {},
    Nodes {
        #[serde(deserialize_with = "object")]
        selector: CatalogNodeSelector,
    },
    Edges {
        ids: Vec<String>,
        scope: CatalogEdgeScope,
        #[serde(default)]
        kinds: Vec<String>,
    },
    Files {
        paths: Vec<String>,
    },
    NamesByFiles {
        paths: Vec<String>,
    },
    ScipInventory {
        paths: Vec<String>,
    },
    NodesByIds {
        ids: Vec<String>,
    },
}
enum Request {
    Catalog(LocalIndexRequest),
    Batch(Vec<String>),
}
impl From<WireRequest> for Request {
    fn from(wire: WireRequest) -> Self {
        Self::Catalog(match wire {
            WireRequest::Stats {} => LocalIndexRequest::Stats,
            WireRequest::Nodes { selector } => LocalIndexRequest::Nodes { selector },
            WireRequest::Edges { ids, scope, kinds } => {
                LocalIndexRequest::Edges { ids, scope, kinds }
            }
            WireRequest::Files { paths } => LocalIndexRequest::Files { paths },
            WireRequest::NamesByFiles { paths } => LocalIndexRequest::NamesByFiles { paths },
            WireRequest::ScipInventory { paths } => LocalIndexRequest::ScipInventory { paths },
            WireRequest::NodesByIds { ids } => return Self::Batch(ids),
        })
    }
}
fn read_request(input: impl Read) -> Result<Request> {
    let mut bytes = Vec::new();
    input
        .take((REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= REQUEST_BYTES,
        "inspect-index request exceeds 2 MiB"
    );
    let mut decoder = serde_json::Deserializer::from_slice(&bytes);
    let wire: WireRequest = object(&mut decoder)?;
    decoder.end()?;
    Ok(wire.into())
}

struct ReplyBuffer {
    bytes: Vec<u8>,
    limit: usize,
}
impl Write for ReplyBuffer {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.len() > self.limit - self.bytes.len() {
            return Err(io::Error::other(
                "encoded inspect-index reply exceeds budget",
            ));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn encode(value: &impl Serialize, limit: usize) -> Result<Vec<u8>> {
    let mut reply = ReplyBuffer {
        bytes: Vec::new(),
        limit,
    };
    serde_json::to_writer(&mut reply, value)
        .context("cannot encode a complete bounded inspect-index reply")?;
    reply.bytes.push(b'\n');
    Ok(reply.bytes)
}
#[derive(Serialize)]
struct BatchResult<'a> {
    repo: &'a str,
    revision: &'a str,
    operation: &'static str,
    nodes: BTreeMap<String, BatchNode>,
}
fn authority_text(value: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty() && value.len() <= 4096 && !value.chars().any(char::is_control),
        "invalid repository or revision"
    );
    Ok(())
}
fn reply(
    view: &ReadView<'_>,
    repo: &str,
    expected: Option<&str>,
    request: Request,
) -> Result<Vec<u8>> {
    let revision = view.snapshot_revision(repo)?;
    ensure!(!view.unindexed(repo)?, "repository is not published");
    authority_text(&revision)?;
    ensure!(
        expected.is_none_or(|value| value == revision),
        "expected revision does not match the current published view"
    );
    match request {
        Request::Catalog(request) => {
            encode(&view.inspect_index(repo, &request)?, CATALOG_REPLY_BYTES)
        }
        Request::Batch(ids) => encode(
            &BatchResult {
                repo,
                revision: &revision,
                operation: "nodesByIds",
                nodes: view.nodes_by_ids(repo, &ids)?,
            },
            BATCH_REPLY_BYTES,
        ),
    }
}
pub(super) fn run(db: &Path, repo: &str, expected: Option<&str>) -> Result<()> {
    ensure!(
        db != Path::new(":memory:") && db.is_file(),
        "inspect-index requires an existing regular archive file"
    );
    authority_text(repo)?;
    if let Some(revision) = expected {
        authority_text(revision)?;
    }
    let request = read_request(io::stdin().lock())?;
    let output = {
        let store = super::archive_access::published(db)?;
        let view = store.read_view()?;
        reply(&view, repo, expected, request)?
    };
    // No bytes reach stdout until the exact held result is fully encoded.
    let mut stdout = io::stdout().lock();
    stdout.write_all(&output)?;
    stdout.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_exact_catalog_and_batch_requests() {
        assert!(matches!(
            read_request(br#"{"operation":"stats"}"#.as_slice()).unwrap(),
            Request::Catalog(LocalIndexRequest::Stats)
        ));
        assert!(
            matches!(read_request(br#"{"operation":"nodes","selector":{"match":"lowerName","name":"worker"}}"#.as_slice()).unwrap(),
            Request::Catalog(LocalIndexRequest::Nodes { selector: CatalogNodeSelector::LowerName { name } }) if name == "worker")
        );
        assert!(
            matches!(read_request(br#"{"operation":"edges","scope":"both","ids":["n"]}"#.as_slice()).unwrap(),
            Request::Catalog(LocalIndexRequest::Edges { ids, scope: CatalogEdgeScope::Both, kinds }) if ids == ["n"] && kinds.is_empty())
        );
        for valid in [
            r#"{"operation":"nodes","selector":{"match":"names","names":["n"]}}"#,
            r#"{"operation":"nodes","selector":{"match":"prefix","prefix":"n"}}"#,
            r#"{"operation":"nodes","selector":{"match":"substring","literal":"node"}}"#,
            r#"{"operation":"nodes","selector":{"match":"kind","kind":"class"}}"#,
            r#"{"operation":"nodes","selector":{"match":"files","paths":["a.ts"]}}"#,
            r#"{"operation":"files","paths":["a.ts"]}"#,
            r#"{"operation":"namesByFiles","paths":["a.ts"]}"#,
            r#"{"operation":"scipInventory","paths":["a.ts"]}"#,
        ] {
            assert!(matches!(
                read_request(valid.as_bytes()).unwrap(),
                Request::Catalog(_)
            ));
        }
        assert!(
            matches!(read_request(br#"{"operation":"nodesByIds","ids":["n","n"]}"#.as_slice()).unwrap(),
            Request::Batch(ids) if ids == ["n", "n"])
        );
    }

    #[test]
    fn rejects_nonobjects_extra_unknown_duplicate_and_invalid_values() {
        for invalid in [
            r#"null"#,
            r#"[]"#,
            r#"["stats"]"#,
            r#""stats""#,
            r#"{}"#,
            r#"{"operation":"unknown"}"#,
            r#"{"operation":"stats","extra":null}"#,
            r#"{"operation":"stats","operation":"stats"}"#,
            r#"{"operation":"stats","oper\u0061tion":"stats"}"#,
            r#"{"operation":"stats"}{"operation":"stats"}"#,
            r#"{"operation":"nodes","selector":["names",["n"]]}"#,
            r#"{"operation":"nodes","selector":null}"#,
            r#"{"operation":"nodes","selector":{"match":"names","match":"names","names":["n"]}}"#,
            r#"{"operation":"nodes","selector":{"match":"names","names":["n"],"n\u0061mes":["n"]}}"#,
            r#"{"operation":"nodes","selector":{"match":"names","names":["n"],"extra":0}}"#,
            r#"{"operation":"nodes","selector":{"match":"names","names":null}}"#,
            r#"{"operation":"nodes","selector":{"match":"names","names":[1]}}"#,
            r#"{"operation":"nodesByIds","ids":["n"],"ids":["n"]}"#,
            r#"{"operation":"nodesByIds","ids":"n"}"#,
            r#"{"operation":"edges","ids":[],"scope":"wrong"}"#,
            r#"{"operation":"files"}"#,
        ] {
            assert!(
                read_request(invalid.as_bytes()).is_err(),
                "accepted {invalid}"
            );
        }
        assert!(read_request(&b"{\"operation\":\"stats\",\"\xff\":null}"[..]).is_err());
    }

    #[test]
    fn encoded_input_limit_counts_even_trailing_whitespace() {
        let mut input = br#"{"operation":"stats"}"#.to_vec();
        input.resize(REQUEST_BYTES, b' ');
        assert!(read_request(input.as_slice()).is_ok());
        input.push(b' ');
        assert!(read_request(input.as_slice()).is_err());
    }

    #[test]
    fn complete_reply_limit_measures_escaped_json_without_newline() {
        let mut value = "\u{1}".repeat((BATCH_REPLY_BYTES - 2) / 6);
        value.extend(std::iter::repeat_n(
            'x',
            BATCH_REPLY_BYTES - 2 - 6 * value.len(),
        ));
        let output = encode(&value, BATCH_REPLY_BYTES).unwrap();
        assert_eq!(output.len(), BATCH_REPLY_BYTES + 1);
        assert_eq!(output.last(), Some(&b'\n'));
        value.push('x');
        assert!(encode(&value, BATCH_REPLY_BYTES).is_err());
        assert!(encode(&"x".repeat(CATALOG_REPLY_BYTES - 2), CATALOG_REPLY_BYTES).is_ok());
        assert!(encode(&"x".repeat(CATALOG_REPLY_BYTES - 1), CATALOG_REPLY_BYTES).is_err());
    }
}
