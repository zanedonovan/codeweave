//! The opt-in handler over the official initialized rmcp duplex transport.
//! Positive traversal uses normally indexed source, not seeded SQL or a mock.
//! Authored diagnostic/parallel/limit/SCIP evidence is a separate boundary test.
use super::*;
use cg_core::{Edge, GraphFile, LocalGraph, Node, Reference, Snapshot, Store};
use rmcp::{
    model::{CallToolRequest, ClientConfig, ClientRequest, ErrorCode, ProtocolVersion},
    service::{PeerRequestOptions, RunningService},
    ClientLifecycleMode, ClientServiceExt, Peer, RoleClient, ServiceError,
};
use serde_json::json;
use std::{collections::BTreeSet, fs, time::Duration};
use tempfile::{tempdir, TempDir};
mod inspection_fixture {
    include!("../../tests/local_index_cli/inspection_fixture.rs");
}

const NAV: &str = "spannercg_navigate_index";
const RETAINED: &str = "P43_PRIVATE_RETAINED_TEXT";
const LIVE: &str = "P43_PRIVATE_LIVE_TEXT";
const OLD_ALL: &[&str] = &[
    "spannercg_explore",
    "spannercg_node",
    "spannercg_callers",
    "spannercg_callees",
    "spannercg_impact",
    "spannercg_search",
    "spannercg_status",
    "spannercg_files",
    "spannercg_list_repos",
];
const OLD_SMALL: &[&str] = &[
    "spannercg_explore",
    "spannercg_node",
    "spannercg_search",
    "spannercg_list_repos",
];

// graph.test.ts:36-123, upstream 0be8aa41994daa80a3f2262bed4c6ff12dc4494b.
// Preserve all leading/trailing newlines and literal bytes. These are static
// indexed-source fixtures, not a compiler or original-test runtime claim.
const NAV_SOURCE: [(&str, &str); 4] = [
    (
        "base.ts",
        r#"
export class BaseClass {
  protected value: number;

  constructor(value: number) {
    this.value = value;
  }

  getValue(): number {
    return this.value;
  }
}

export interface Printable {
  print(): void;
}
"#,
    ),
    (
        "derived.ts",
        r#"
import { BaseClass, Printable } from './base';

export class DerivedClass extends BaseClass implements Printable {
  private name: string;

  constructor(value: number, name: string) {
    super(value);
    this.name = name;
  }

  print(): void {
    console.log(this.getName(), this.getValue());
  }

  getName(): string {
    return this.name;
  }
}
"#,
    ),
    (
        "utils.ts",
        r#"
export async function formatValue(value: number): string {
  return value.toFixed(2);
}

export async function processValue(value: number): number {
  const formatted = formatValue(value);
  return parseFloat(formatted);
}

export async function doubleValue(value: number): number {
  return value * 2;
}

// Unused function (dead code)
async function unusedHelper(): void {
  console.log('never called');
}
"#,
    ),
    (
        "main.ts",
        r#"
import { DerivedClass } from './derived';
import { processValue, doubleValue } from './utils';

async function main(): void {
  const obj = new DerivedClass(10, 'test');
  obj.print();

  const result = processValue(doubleValue(obj.getValue()));
  console.log(result);
}

export { main };
"#,
    ),
];

struct Fixture {
    _dir: TempDir,
    primary: PathBuf,
    peer: Option<PathBuf>,
    db: PathBuf,
}

fn put(root: &Path) -> Result<()> {
    fs::create_dir_all(root.join("src"))?;
    for (name, data) in NAV_SOURCE {
        fs::write(root.join("src").join(name), data)?;
    }
    Ok(())
}

impl Fixture {
    fn new(peer: bool, empty: bool) -> Result<Self> {
        let dir = tempdir()?;
        let db = dir.path().join("graph.sqlite");
        let primary = dir.path().join("primary");
        put(&primary)?;
        let mut writer = Store::open(&db)?;
        let publication = cg_indexer::index(&mut writer, &primary, "r", &Default::default())?;
        assert!(publication.published);
        assert_eq!(publication.files, 4);
        let peer = if peer {
            let root = dir.path().join("peer");
            put(&root)?;
            fs::write(root.join("src/peer.ts"), format!(
                "export function peerOnly(): void {{ /* {RETAINED} */ }}\nexport function formatValue(): number {{ return 99; }}\n"
            ))?;
            let p = cg_indexer::index(
                &mut writer,
                &root,
                "peer",
                &cg_indexer::IndexOptions {
                    store_source: true,
                    ..Default::default()
                },
            )?;
            assert!(p.published);
            assert_eq!(p.files, 5);
            Some(root)
        } else {
            None
        };
        if empty {
            writer.create_repository("empty")?;
        }
        drop(writer);
        Ok(Self {
            _dir: dir,
            primary,
            peer,
            db,
        })
    }
}

// Quiescent raw comparison only: never open/close a main or WAL inode while
// this process has a SQLite read view or writer. SHM is coordination state.
fn archive_bytes(db: &Path) -> Result<Vec<Option<Vec<u8>>>> {
    ["", "-wal", ".writer.lock", "-journal"]
        .iter()
        .map(|suffix| {
            let mut path = db.as_os_str().to_os_string();
            path.push(suffix);
            match fs::read(PathBuf::from(path)) {
                Ok(v) => Ok(Some(v)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        })
        .collect()
}

fn unchanged(db: &Path, before: Vec<Option<Vec<u8>>>) -> Result<()> {
    let after = archive_bytes(db)?;
    assert!(before[0].is_some());
    assert_eq!(before[0], after[0], "read-only navigation changed archive");
    assert_eq!(before[2..], after[2..], "writer lease/journal changed");
    match (&before[1], &after[1]) {
        (None, Some(v)) | (Some(v), None) => assert!(v.is_empty(), "WAL payload changed"),
        (a, b) => assert_eq!(a, b, "WAL payload changed"),
    }
    Ok(())
}

fn id(snap: &Snapshot, name: &str) -> String {
    let hits: Vec<_> = snap
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name == name)
        .collect();
    assert_eq!(hits.len(), 1, "exact source declaration {name}");
    hits[0].id.clone()
}

fn handler(
    db: &Path,
    repo: &str,
    list: Option<&str>,
    adaptive: bool,
    grant: bool,
    slots: Arc<Semaphore>,
) -> GraphHandler {
    let handler = GraphHandler::new(
        Service {
            db: db.to_owned(),
            repo: Some(repo.into()),
            root: None,
            catalog: Catalog::new(list).unwrap(),
        }
        .with_surface(adaptive, false),
        slots,
    );
    if grant {
        handler.with_local_navigation(true)
    } else {
        handler
    }
}

struct Session {
    server: RunningService<RoleServer, GraphHandler>,
    client: RunningService<RoleClient, ClientConfig>,
}
impl Session {
    async fn start(graph: GraphHandler) -> Self {
        let (a, b) = tokio::io::duplex(64 * 1024);
        let (ar, aw) = tokio::io::split(a);
        let (br, bw) = tokio::io::split(b);
        let server =
            AsyncRwTransport::<RoleServer, _, _>::new(ar, aw).with_max_line_length(REQUEST_LIMIT);
        // Bound the client reply frame, not just the unescaped JSON text item.
        let client = AsyncRwTransport::<RoleClient, _, _>::new(br, bw)
            .with_max_line_length(3 * 1024 * 1024 + 64 * 1024);
        let mut cfg = ClientConfig::default();
        cfg.protocol_version = ProtocolVersion::V_2025_11_25;
        let (server, client) = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(
                graph.serve(server),
                cfg.serve_with_lifecycle(client, ClientLifecycleMode::Initialize)
            )
        })
        .await
        .expect("official initialized duplex handshake");
        let (server, client) = (server.unwrap(), client.unwrap());
        assert_eq!(
            client.peer_info().unwrap().protocol_version,
            ProtocolVersion::V_2025_11_25
        );
        Self { server, client }
    }
    fn peer(&self) -> &Peer<RoleClient> {
        self.client.peer()
    }
    async fn finish(self) {
        tokio::time::timeout(Duration::from_secs(5), self.client.cancel())
            .await
            .expect("client shutdown")
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), self.server.waiting())
            .await
            .expect("server drain")
            .unwrap();
    }
}

fn call(args: Value) -> CallToolRequestParams {
    CallToolRequestParams::new(NAV).with_arguments(args.as_object().unwrap().clone())
}
fn args(revision: &str, q: &Value) -> Value {
    json!({"atRevision":revision,"request":q})
}
async fn send(
    peer: &Peer<RoleClient>,
    args: Value,
) -> std::result::Result<CallToolResult, ServiceError> {
    tokio::time::timeout(Duration::from_secs(10), peer.call_tool(call(args)))
        .await
        .expect("actual navigation reply")
}
fn one_text(reply: CallToolResult, error: bool) -> String {
    let v = serde_json::to_value(reply).unwrap();
    assert_eq!(v["isError"], error, "tool error state");
    let content = v["content"].as_array().expect("tool content array");
    assert_eq!(content.len(), 1);
    assert_eq!(content[0]["type"], "text");
    let text = content[0]["text"].as_str().expect("one text item");
    assert!(
        !text.contains(RETAINED) && !text.contains(LIVE),
        "source/opaque evidence leaked"
    );
    text.to_owned()
}
fn invalid(result: std::result::Result<CallToolResult, ServiceError>) -> String {
    match result {
        Err(ServiceError::McpError(e)) => {
            assert_eq!(e.code, ErrorCode::INVALID_PARAMS);
            e.message.to_string()
        }
        _ => panic!("expected invalid_params, not an accepted navigation call"),
    }
}
fn oracle(graph: &LocalGraph, q: &Value) -> Result<Value> {
    let mut fields = q.as_object().expect("authored request object").clone();
    let op = fields.remove("operation").expect("authored operation");
    graph.navigate(op.as_str().unwrap(), &Value::Object(fields))
}
async fn compare(peer: &Peer<RoleClient>, graph: &LocalGraph, q: &Value) -> Result<Value> {
    let expected = oracle(graph, q)?;
    let text = one_text(send(peer, args(&graph.revision, q)).await?, false);
    assert!(text.len() <= 512 * 1024 && !text.contains('\n'));
    let got: Value = serde_json::from_str(&text)?;
    assert_eq!(
        text.len(),
        serde_json::to_vec(&got)?.len(),
        "one compact JSON item"
    );
    assert!(got == expected, "exact direct SDK navigation mismatch: {q}");
    assert_eq!(got["repo"], graph.repo);
    assert_eq!(got["revision"], graph.revision);
    assert_eq!(got["partial"], graph.partial());
    Ok(got)
}
fn has_node(response: &Value, id: &str) -> bool {
    response["result"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["id"] == id)
}

#[tokio::test]
async fn local_navigation_interface_family_remains_revision_and_grant_bound() -> Result<()> {
    let dir=tempdir()?;
    let root=dir.path().join("repo");fs::create_dir(&root)?;
    let path=root.join("family.ts");
    fs::write(&path,"export interface Port { serve(): void; }\nexport class App implements Port { serve() {} }\n")?;
    fs::write(root.join("cross.ts"),"import type { Port as Alias } from './family';\nexport class Cross implements Alias { serve() {} }\n")?;
    let db=dir.path().join("archive.sqlite");
    let mut store=Store::open(&db)?;
    cg_indexer::index(&mut store,&root,"r",&Default::default())?;
    let graph=store.snapshot("r")?.unwrap();
    let sig=graph.files.iter().find(|f| f.path=="family.ts").unwrap().nodes.iter().find(|n| n.is_ts_interface_signature()).unwrap();
    let expected=store.read_view()?.navigate_local("r","interfaceFamily",&json!({"id":sig.id}))?;
    assert_eq!(expected["result"]["declaredClassCount"],1);
    assert_eq!(expected["result"]["omittedCrossFileSources"],1);
    let expanded=store.read_view()?.navigate_local("r","interfaceFamily",&json!({"id":sig.id,"includeDirectNamedEsm":true}))?;
    assert_eq!(expanded["result"]["declaredClassCount"],2);
    drop(store);
    let nav=Session::start(handler(&db,"r",Some("all"),false,true,Arc::new(Semaphore::new(SLOTS)))).await;
    let q=json!({"operation":"interfaceFamily","id":sig.id});
    let received:Value=serde_json::from_str(&one_text(send(nav.peer(),args(&graph.revision,&q)).await?,false))?;
    assert_eq!(received,expected);
    let expanded_q=json!({"operation":"interfaceFamily","id":sig.id,"includeDirectNamedEsm":true});
    let actual_expanded:Value=serde_json::from_str(&one_text(send(nav.peer(),args(&graph.revision,&expanded_q)).await?,false))?;
    assert_eq!(actual_expanded,expanded);
    let false_q=json!({"operation":"interfaceFamily","id":sig.id,"includeDirectNamedEsm":false});
    let actual_default:Value=serde_json::from_str(&one_text(send(nav.peer(),args(&graph.revision,&false_q)).await?,false))?;
    assert_eq!(actual_default,expected);
    assert!(one_text(send(nav.peer(),args("stale",&expanded_q)).await?,true).contains("revision"));
    let bad=json!({"operation":"interfaceFamily","id":"Port::serve"});
    assert!(one_text(send(nav.peer(),args(&graph.revision,&bad)).await?,true).contains("signature"));
    let ordinary=Session::start(handler(&db,"r",Some("all"),false,false,Arc::new(Semaphore::new(SLOTS)))).await;
    assert!(!ordinary.peer().list_tools(None).await?.tools.iter().any(|t|t.name.as_ref()==NAV));
    invalid(send(ordinary.peer(),args(&graph.revision,&q)).await);
    assert_eq!(Store::open_read_only(&db)?.snapshot("r")?.unwrap(),graph);
    nav.finish().await;ordinary.finish().await;
    Ok(())
}

#[tokio::test]
async fn local_navigation_mcp_grant_is_separate_from_catalog() -> Result<()> {
    let f = Fixture::new(false, false)?;
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let root = id(&reader.snapshot("r")?.unwrap(), "main");
    let view = reader.read_view()?;
    let graph = view.local_graph("r")?;
    let q = json!({"operation":"bfs","id":root,"options":{"maxDepth":0}});
    assert!(has_node(&oracle(&graph, &q)?, &root));
    // The usual catalog selector is not a way to acquire this independent grant.
    assert!(Catalog::new(Some(NAV)).is_err());
    for (list, adaptive, old) in [
        (None, false, &["spannercg_explore"][..]),
        (Some("all"), false, OLD_ALL),
        (Some("all"), true, OLD_SMALL),
    ] {
        for grant in [false, true] {
            let s = Session::start(handler(
                &f.db,
                "r",
                list,
                adaptive,
                grant,
                Arc::new(Semaphore::new(SLOTS)),
            ))
            .await;
            let listing = s.peer().list_tools(None).await?;
            let names: Vec<_> = listing.tools.iter().map(|t| t.name.as_ref()).collect();
            let mut wanted = old.to_vec();
            if grant {
                wanted.push(NAV);
            }
            assert_eq!(
                names, wanted,
                "navigation grant changed the existing catalog"
            );
            if grant {
                let tool = serde_json::to_value(listing.tools.last().unwrap())?;
                let schema = &tool["inputSchema"];
                assert_eq!(schema["type"], "object");
                assert_eq!(schema["additionalProperties"], false);
                assert_eq!(
                    schema["properties"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .map(String::as_str)
                        .collect::<BTreeSet<_>>(),
                    BTreeSet::from(["atRevision", "request"])
                );
                assert_eq!(
                    schema["required"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| x.as_str().unwrap())
                        .collect::<BTreeSet<_>>(),
                    BTreeSet::from(["atRevision", "request"])
                );
                assert_eq!(
                    schema["properties"]["request"]["oneOf"]
                        .as_array()
                        .unwrap()
                        .len(),
                    15
                );
                assert_eq!(tool["annotations"]["readOnlyHint"], true);
                compare(s.peer(), &graph, &q).await?;
            } else {
                assert_eq!(invalid(send(s.peer(), args(&graph.revision, &q)).await), "unknown or disabled tool", "missing independent grant must refuse an otherwise valid exact ID/revision request");
            }
            // Existing authorized tool still succeeds independently of the flag.
            let reply = s
                .peer()
                .call_tool(
                    CallToolRequestParams::new("spannercg_explore").with_arguments(
                        json!({"query":"main","maxFiles":1})
                            .as_object()
                            .unwrap()
                            .clone(),
                    ),
                )
                .await?;
            let ordinary: Value = serde_json::from_str(&one_text(reply, false))?;
            assert_eq!(ordinary["repo"], "r");
            assert_eq!(ordinary["revision"], graph.revision);
            s.finish().await;
        }
    }
    drop(view);
    drop(reader);
    unchanged(&f.db, before)?;
    Ok(())
}

#[tokio::test]
async fn local_navigation_mcp_exact_sdk_results_and_foreign_ids() -> Result<()> {
    let f = Fixture::new(true, false)?;
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let primary = reader.snapshot("r")?.unwrap();
    let peer = reader.snapshot("peer")?.unwrap();
    assert!(primary.files.iter().all(|f| f.source.is_none()));
    assert!(peer.files.iter().any(
        |f| f.path == "src/peer.ts" && f.source.as_ref().is_some_and(|s| s.contains(RETAINED))
    ));
    let main = id(&primary, "main");
    let caller = id(&primary, "processValue");
    let target = id(&primary, "formatValue");
    let derived = id(&primary, "DerivedClass");
    let base = id(&primary, "BaseClass");
    let printable = id(&primary, "Printable");
    let foreign = id(&peer, "peerOnly");
    let [same_name]: [&Node; 1] = peer
        .files
        .iter()
        .filter(|f| f.path == "src/peer.ts")
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name == "formatValue")
        .collect::<Vec<_>>()
        .try_into()
        .expect("one distinct same-name peer node");
    assert_ne!(same_name.id, target);
    let view = reader.read_view()?;
    let graph = view.local_graph("r")?;
    let peer_graph = view.local_graph("peer")?;
    assert!(graph.node(&foreign).is_none() && graph.node(&same_name.id).is_none());
    assert_eq!(peer_graph.node(&target).unwrap().name, "formatValue");
    assert_eq!(peer_graph.node(&same_name.id).unwrap().name, "formatValue");
    assert!(graph
        .outgoing(&caller)
        .any(|e| e.target == target && e.kind == "calls"));

    // Both originally indexed checkout paths become absent; the retained peer
    // source contains a different marker from the moved live file.
    fs::rename(&f.primary, f.primary.with_file_name("primary-moved"))?;
    let peer_root = f.peer.as_ref().unwrap();
    let moved = peer_root.with_file_name("peer-moved");
    fs::rename(peer_root, &moved)?;
    fs::write(
        moved.join("src/peer.ts"),
        format!("export const live = '{LIVE}';\n"),
    )?;
    assert!(!f.primary.exists() && !peer_root.exists());
    let s = Session::start(handler(
        &f.db,
        "r",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    let incoming = json!({"operation":"bfs","id":target,"options":{"direction":"incoming","maxDepth":1,"edgeKinds":["calls"]}});
    let outgoing = json!({"operation":"bfs","id":target,"options":{"direction":"outgoing","maxDepth":1,"edgeKinds":["calls"]}});
    assert!(
        has_node(&oracle(&graph, &incoming)?, &caller)
            && !has_node(&oracle(&graph, &outgoing)?, &caller)
    );
    assert!(
        has_node(&compare(s.peer(), &graph, &incoming).await?, &caller),
        "incoming navigation lost actual source caller"
    );
    assert!(!has_node(
        &compare(s.peer(), &graph, &outgoing).await?,
        &caller
    ));
    for op in ["bfs", "dfs"] {
        for direction in ["outgoing", "incoming", "both"] {
            compare(s.peer(), &graph, &json!({"operation":op,"id":caller,"options":{
                "direction":direction,"maxDepth":2,"limit":32,"nodeKinds":["function"],"edgeKinds":["calls"]
            }})).await?;
        }
        let hidden = compare(s.peer(), &graph, &json!({"operation":op,"id":caller,"options":{"includeStart":false,"maxDepth":1,"edgeKinds":["calls"]}})).await?;
        assert!(!has_node(&hidden, &caller) && has_node(&hidden, &target));
        let limited = compare(s.peer(), &graph, &json!({"operation":op,"id":caller,"options":{"limit":1,"maxDepth":1,"edgeKinds":["calls"]}})).await?;
        assert_eq!(limited["result"]["truncated"], true);
    }
    compare(s.peer(), &graph, &json!({"operation":"bfs","id":main})).await?;
    let path = compare(
        s.peer(),
        &graph,
        &json!({"operation":"path","id":caller,"to":target,"edgeKinds":["calls"]}),
    )
    .await?;
    assert_eq!(path["result"].as_array().unwrap().len(), 2);
    assert_eq!(path["result"][0]["node"]["id"], caller);
    assert!(path["result"][0]["edge"].is_null());
    assert_eq!(path["result"][1]["node"]["id"], target);
    assert_eq!(path["result"][1]["edge"]["kind"], "calls");
    for q in [
        json!({"operation":"path","id":target,"to":caller}),
        json!({"operation":"path","id":caller,"to":target,"edgeKinds":["extends"]}),
    ] {
        assert!(compare(s.peer(), &graph, &q).await?["result"].is_null());
    }
    let hierarchy = compare(
        s.peer(),
        &graph,
        &json!({"operation":"hierarchy","id":derived}),
    )
    .await?;
    assert_eq!(hierarchy["result"]["nodes"].as_array().unwrap().len(), 3);
    assert!(
        has_node(&hierarchy, &base)
            && has_node(&hierarchy, &derived)
            && has_node(&hierarchy, &printable)
    );
    let calls = compare(
        s.peer(),
        &graph,
        &json!({"operation":"callGraph","id":caller}),
    )
    .await?;
    assert!(has_node(&calls, &target));
    let uses = compare(s.peer(), &graph, &json!({"operation":"usages","id":target})).await?;
    assert!(uses["result"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["node"]["id"] == caller && r["edge"]["kind"] == "calls"));
    for missing in [foreign.as_str(), same_name.id.as_str(), "absent-id"] {
        for op in ["bfs", "dfs", "hierarchy", "callGraph", "usages"] {
            let v = compare(s.peer(), &graph, &json!({"operation":op,"id":missing})).await?;
            if op == "usages" {
                assert_eq!(v["result"]["rows"], json!([]));
            } else {
                assert_eq!(v["result"]["nodes"], json!([]));
                assert_eq!(v["result"]["roots"], json!([]));
            }
        }
        assert!(compare(
            s.peer(),
            &graph,
            &json!({"operation":"path","id":missing,"to":target})
        )
        .await?["result"]
            .is_null());
    }
    s.finish().await;
    let s = Session::start(handler(
        &f.db,
        "peer",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    let v = compare(
        s.peer(),
        &peer_graph,
        &json!({"operation":"bfs","id":same_name.id,"options":{"maxDepth":0}}),
    )
    .await?;
    assert!(has_node(&v, &same_name.id) && !has_node(&v, &target));
    s.finish().await;
    drop(view);
    drop(reader);
    unchanged(&f.db, before)?;
    Ok(())
}

#[tokio::test]
async fn local_navigation_mcp_refuses_wrong_revision_and_decoded_wire_shapes() -> Result<()> {
    let f = Fixture::new(false, true)?;
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let root = id(&reader.snapshot("r")?.unwrap(), "main");
    let view = reader.read_view()?;
    let graph = view.local_graph("r")?;
    let rev = graph.revision.as_str();
    let q = json!({"operation":"bfs","id":root});
    let s = Session::start(handler(
        &f.db,
        "r",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    compare(s.peer(), &graph, &q).await?;
    let err = one_text(
        send(s.peer(), args("not-current-revision", &q)).await?,
        true,
    );
    assert!(
        err.contains("expected revision does not match the current published view"),
        "stale revision must refuse an otherwise identical valid request"
    );
    let positional = json!({"operation":"bfs","id":root,"options":[64,1000,true,"outgoing",[],[]]});
    // Nonvacuous: the SDK alone accepts positional options; decoded MCP must not.
    assert_eq!(oracle(&graph, &positional)?, oracle(&graph, &q)?);
    for bad in [
        json!({}),
        json!({"request":q}),
        json!({"atRevision":rev}),
        json!({"atRevision":null,"request":q}),
        json!({"atRevision":" ","request":q}),
        json!({"atRevision":"bad\nrevision","request":q}),
        json!({"atRevision":"é".repeat(2049),"request":q}),
        json!({"atRevision":rev,"request":null}),
        json!({"atRevision":rev,"request":[]}),
        json!({"atRevision":rev,"request":q,"repo":"other"}),
        json!({"atRevision":rev,"request":q,"db":"other.sqlite"}),
        json!({"atRevision":rev,"request":q,"path":"../other"}),
        json!({"atRevision":rev,"request":q,"projectPath":"/elsewhere"}),
        json!({"atRevision":rev,"request":q,"checkout":"/elsewhere"}),
        args(rev, &positional),
        args(rev, &json!({"operation":"dfs","id":root,"options":null})),
        args(
            rev,
            &json!({"operation":"dfs","id":root,"options":{"unknown":true}}),
        ),
        args(rev, &json!({"operation":"bfs","id":root,"repo":"peer"})),
        args(
            rev,
            &json!({"operation":"bfs","id":root,"includeCode":true}),
        ),
        args(rev, &json!({"operation":"path","id":root,"to":null})),
        args(
            rev,
            &json!({"operation":"path","id":root,"to":"x","edgeKinds":null}),
        ),
        args(rev, &json!({"operation":"usages","id":null})),
        args(
            rev,
            &json!({"operation":"unsupportedGraphOperation","id":root}),
        ),
        args(
            rev,
            &json!({"operation":"callGraph","id":"absent","depth":4097}),
        ),
        args(
            rev,
            &json!({"operation":"bfs","id":"absent","options":{"maxDepth":4097}}),
        ),
        args(
            rev,
            &json!({"operation":"dfs","id":"absent","options":{"limit":4097}}),
        ),
        args(
            rev,
            &json!({"operation":"bfs","id":"absent","options":{"direction":"reverse"}}),
        ),
        args(
            rev,
            &json!({"operation":"bfs","id":"absent","options":{"nodeKinds":[""]}}),
        ),
        args(
            rev,
            &json!({"operation":"path","id":"absent","to":"x","edgeKinds":vec!["calls";65]}),
        ),
        args(
            rev,
            &json!({"operation":"path","id":"absent","to":"x","edgeKinds":["x".repeat(129)]}),
        ),
        args(rev, &json!({"operation":"bfs","id":"é".repeat(2049)})),
        args(rev, &json!({"operation":"bfs","id":"bad\nID"})),
    ] {
        invalid(send(s.peer(), bad).await);
    }
    // These are decoded official SDK map controls; duplicate raw JSON keys
    // discarded by rmcp/serde before the handler are not tested or claimed.
    compare(s.peer(), &graph, &q).await?;
    compare(
        s.peer(),
        &graph,
        &json!({"operation":"callGraph","id":"absent","depth":4096}),
    )
    .await?;
    s.finish().await;
    for repo in ["unknown", "empty"] {
        let s = Session::start(handler(
            &f.db,
            repo,
            None,
            false,
            true,
            Arc::new(Semaphore::new(SLOTS)),
        ))
        .await;
        let requested_revision = if repo == "empty" {
            view.snapshot_revision("empty")?
        } else {
            rev.to_owned()
        };
        let text = one_text(send(s.peer(), args(&requested_revision, &q)).await?, true);
        if repo == "unknown" {
            assert!(text.contains("unknown repository"));
        } else {
            assert!(text.contains("not published"));
        }
        s.finish().await;
    }
    drop(view);
    drop(reader);
    unchanged(&f.db, before)?;
    Ok(())
}

// Separate authored stored graph evidence, not source extraction or producer output.
const FACTS: &str = "src/facts.ts";
const SCIP: &str = "scip-ts npm sample 1.0.0 Target#";
fn fact(id: &str) -> Node {
    Node {
        id: id.into(),
        name: id.into(),
        qualified_name: id.into(),
        kind: "function".into(),
        file_path: FACTS.into(),
        language: "typescript".into(),
        start_line: 1,
        end_line: 4096,
        metadata: json!({"privateNote":RETAINED}),
        ..Default::default()
    }
}
fn authored(
    repo: &str,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    references: Vec<Reference>,
) -> Snapshot {
    Snapshot {
        repo: repo.into(),
        revision: "authored-navigation".into(),
        files: vec![GraphFile {
            path: FACTS.into(),
            language: "typescript".into(),
            content_hash: "a".repeat(64),
            nodes,
            edges,
            references,
            ..Default::default()
        }],
    }
}

#[tokio::test]
async fn local_navigation_mcp_preserves_partial_parallel_truncated_and_bounded_refusal(
) -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("authored.sqlite");
    let mut w = Store::open(&db)?;
    let mut dense = authored(
        "dense",
        vec![fact("A"), fact("B")],
        (1..=2050)
            .map(|line| Edge {
                source: "A".into(),
                target: "B".into(),
                kind: "calls".into(),
                line: Some(line),
                column: Some(0),
                provenance: "tree-sitter".into(),
                ..Default::default()
            })
            .collect(),
        vec![],
    );
    dense.files[0]
        .diagnostics
        .push(json!({"code":"parse_recovery","partial":true,"secret":RETAINED}).to_string());
    w.replace(&dense)?;
    let mut large = fact("large");
    large.name = "\u{1}".repeat(90_000);
    w.replace(&authored("large", vec![large], vec![], vec![]))?;
    let mut local = fact("T");
    local.scip_symbol = Some(SCIP.into());
    let mut peer = fact("foreign");
    peer.scip_symbol = Some(SCIP.into());
    w.replace(&authored(
        "scip",
        vec![fact("caller"), local],
        vec![],
        vec![Reference {
            from_node_id: "caller".into(),
            reference_kind: "calls".into(),
            scip_symbol: Some(SCIP.into()),
            line: 11,
            column: 3,
            ..Default::default()
        }],
    ))?;
    w.replace(&authored("peer", vec![peer], vec![], vec![]))?;
    drop(w);
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    let graph = view.local_graph("dense")?;
    let s = Session::start(handler(
        &db,
        "dense",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    let q = json!({"operation":"bfs","id":"A","options":{"maxDepth":1,"edgeKinds":["calls"]}});
    let got = compare(s.peer(), &graph, &q).await?;
    assert_eq!(got["partial"], true);
    assert_eq!(got["result"]["truncated"], true);
    let edges = got["result"]["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 2048);
    assert_eq!(
        edges
            .iter()
            .map(|e| e["line"].as_u64().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        2048
    );
    assert!(edges
        .iter()
        .all(|e| e["source"] == "A" && e["target"] == "B"));
    let small = compare(
        s.peer(),
        &graph,
        &json!({"operation":"bfs","id":"A","options":{"maxDepth":0}}),
    )
    .await?;
    assert_eq!(small["partial"], true);
    assert_eq!(small["result"]["truncated"], false);
    let q = json!({"operation":"metrics","id":"A"});
    let inspected: Value = serde_json::from_str(&one_text(
        send(s.peer(), args(&graph.revision, &q)).await?,
        false,
    ))?;
    assert_eq!(inspected, inspection_fixture::expected(&graph, &q)?);
    assert_eq!(inspected["partial"], true);
    assert_eq!(inspected["result"]["partial"], true);
    assert_eq!(inspected["result"]["callCount"], 2050);
    s.finish().await;
    let graph = view.local_graph("large")?;
    let q = json!({"operation":"bfs","id":"large","options":{"maxDepth":0}});
    assert_eq!(graph.node("large").unwrap().name.len(), 90_000);
    assert!(oracle(&graph, &q)
        .unwrap_err()
        .to_string()
        .contains("response exceeds byte budget"));
    let s = Session::start(handler(
        &db,
        "large",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    assert!(
        one_text(send(s.peer(), args(&graph.revision, &q)).await?, true)
            .contains("response exceeds byte budget")
    );
    let q = json!({"operation":"context","id":"large"});
    assert!(inspection_fixture::expected(&graph, &q)
        .unwrap_err()
        .to_string()
        .contains("response exceeds byte budget"));
    assert!(
        one_text(send(s.peer(), args(&graph.revision, &q)).await?, true)
            .contains("response exceeds byte budget")
    );
    s.finish().await;
    let graph = view.local_graph("scip")?;
    assert!(graph.node("T").is_some() && graph.node("foreign").is_none());
    let s = Session::start(handler(
        &db,
        "scip",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    let got = compare(s.peer(), &graph, &json!({"operation":"usages","id":"T"})).await?;
    assert_eq!(got["result"]["rows"], json!([]));
    let got = compare(s.peer(), &graph, &json!({"operation":"bfs","id":"foreign"})).await?;
    assert_eq!(got["result"]["nodes"], json!([]));
    s.finish().await;
    drop(view);
    drop(reader);
    unchanged(&db, before)?;
    Ok(())
}

#[tokio::test]
async fn local_navigation_mcp_queued_cancellation_keeps_admission_and_recovers() -> Result<()> {
    use crate::read_admission::{PENDING_LIMIT, WAIT_LIMIT};
    let f = Fixture::new(false, false)?;
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let root = id(&reader.snapshot("r")?.unwrap(), "main");
    let view = reader.read_view()?;
    let graph = view.local_graph("r")?;
    let q = json!({"operation":"bfs","id":root,"options":{"maxDepth":0}});
    let slots = Arc::new(Semaphore::new(1));
    let h = handler(&f.db, "r", None, false, true, slots.clone()).with_queue(true);
    let observe = h.clone();
    let s = Session::start(h).await;
    let held = slots.clone().acquire_owned().await?;
    let started = std::time::Instant::now();
    let queued = s
        .peer()
        .send_cancellable_request(
            ClientRequest::CallToolRequest(CallToolRequest::new(call(args(&graph.revision, &q)))),
            PeerRequestOptions::no_options(),
        )
        .await?;
    tokio::time::timeout(Duration::from_secs(2), async {
        while observe.pending_available() != Some(PENDING_LIMIT - 1) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("actual queued navigation admission");
    queued.cancel(Some("fixture cancellation".into())).await?;
    tokio::time::timeout(Duration::from_secs(2), async {
        while observe.pending_available() != Some(PENDING_LIMIT) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("actual cancelled queue exit");
    assert!(
        started.elapsed() < WAIT_LIMIT,
        "natural queue timeout is not cancellation evidence"
    );
    assert_eq!(
        slots.available_permits(),
        0,
        "held active slot was released early"
    );
    drop(held);
    let v = compare(s.peer(), &graph, &q).await?;
    assert!(has_node(&v, &root));
    assert_eq!(slots.available_permits(), 1);
    s.finish().await;
    drop(view);
    drop(reader);
    unchanged(&f.db, before)?;
    Ok(())
}

#[tokio::test]
async fn local_inspection_mcp_matches_independent_sdk_and_discovery() -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("inspect.sqlite");
    let primary = d.path().join("primary");
    let peer = d.path().join("peer");
    inspection_fixture::put(&primary, false)?;
    inspection_fixture::put(&peer, true)?;
    let mut writer = Store::open(&db)?;
    let p = cg_indexer::index(&mut writer, &primary, "r", &Default::default())?;
    assert!(p.published);
    assert_eq!(p.files, 2);
    let p = cg_indexer::index(&mut writer, &peer, "peer", &Default::default())?;
    assert!(p.published);
    assert_eq!(p.files, 1);
    writer.replace(&inspection_fixture::many_cycles())?;
    drop(writer);
    fs::rename(&primary, d.path().join("moved-primary"))?;
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    assert!(reader
        .snapshot("r")?
        .unwrap()
        .files
        .iter()
        .all(|f| f.source.is_none()));
    let view = reader.read_view()?;
    let graph = view.local_graph("r")?;
    let peer_graph = view.local_graph("peer")?;
    assert!(!graph.partial());
    let s = Session::start(handler(
        &db,
        "r",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    let tools = s.peer().list_tools(None).await?;
    assert_eq!(tools.tools.len(), 2);
    let tool = serde_json::to_value(tools.tools.iter().find(|t| t.name.as_ref() == NAV).unwrap())?;
    let branches = tool["inputSchema"]["properties"]["request"]["oneOf"]
        .as_array()
        .unwrap();
    assert_eq!(branches.len(), 15);
    for (operation, required, properties) in [
        ("context", vec!["operation", "id"], vec!["operation", "id"]),
        (
            "ancestors",
            vec!["operation", "id"],
            vec!["operation", "id"],
        ),
        ("children", vec!["operation", "id"], vec!["operation", "id"]),
        ("metrics", vec!["operation", "id"], vec!["operation", "id"]),
        ("interfaceFamily", vec!["operation", "id"], vec!["operation", "id", "includeDirectNamedEsm"]),
        (
            "dependencies",
            vec!["operation", "path"],
            vec!["operation", "path"],
        ),
        (
            "dependents",
            vec!["operation", "path"],
            vec!["operation", "path"],
        ),
        ("cycles", vec!["operation"], vec!["operation"]),
        (
            "unreferenced",
            vec!["operation"],
            vec!["operation", "kinds"],
        ),
    ] {
        let hits: Vec<_> = branches
            .iter()
            .filter(|b| b["properties"]["operation"]["const"] == operation)
            .collect();
        assert_eq!(hits.len(), 1);
        let b = hits[0];
        assert_eq!(b["additionalProperties"], false);
        assert_eq!(b["required"], json!(required));
        assert_eq!(
            b["properties"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            properties.into_iter().collect::<BTreeSet<_>>()
        );
        if operation == "unreferenced" {
            assert_eq!(
                b["properties"]["kinds"]["default"],
                json!(["function", "method", "class"])
            );
        }
    }
    let queries = inspection_fixture::requests(&graph);
    for q in &queries {
        let text = one_text(send(s.peer(), args(&graph.revision, q)).await?, false);
        assert!(text.len() <= 512 * 1024 && !text.contains('\n'));
        let actual: Value = serde_json::from_str(&text)?;
        inspection_fixture::check(&graph, q, &actual)?;
    }
    let foreign = inspection_fixture::id(&peer_graph, "PeerOnly", "class", "src/peer.ts");
    for (q, message) in [
        (
            json!({"operation":"context","id":"missing-id"}),
            "Node not found",
        ),
        (
            json!({"operation":"metrics","id":foreign}),
            "Node not found",
        ),
        (
            json!({"operation":"dependents","path":"src/peer.ts"}),
            "File not found",
        ),
    ] {
        assert!(one_text(send(s.peer(), args(&graph.revision, &q)).await?, true).contains(message));
    }
    for q in inspection_fixture::invalid() {
        invalid(send(s.peer(), args(&graph.revision, &q)).await);
    }
    let q = json!({"operation":"cycles"});
    assert!(one_text(send(s.peer(), args("stale", &q)).await?, true).contains("expected revision"));
    invalid(
        send(
            s.peer(),
            json!({"atRevision":graph.revision,"request":q,"repo":"peer"}),
        )
        .await,
    );
    s.finish().await;
    let s = Session::start(handler(
        &db,
        "r",
        Some("all"),
        false,
        false,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    assert_eq!(
        invalid(send(s.peer(), args(&graph.revision, &queries[0])).await),
        "unknown or disabled tool"
    );
    s.finish().await;
    let cycles = view.local_graph("many-cycles")?;
    let s = Session::start(handler(
        &db,
        "many-cycles",
        None,
        false,
        true,
        Arc::new(Semaphore::new(SLOTS)),
    ))
    .await;
    let q = json!({"operation":"cycles"});
    let v: Value = serde_json::from_str(&one_text(
        send(s.peer(), args(&cycles.revision, &q)).await?,
        false,
    ))?;
    assert_eq!(v, inspection_fixture::expected(&cycles, &q)?);
    assert_eq!(v["result"]["truncated"], true);
    assert_eq!(v["result"]["cycles"].as_array().unwrap().len(), 128);
    s.finish().await;
    drop(view);
    drop(reader);
    unchanged(&db, before)?;
    Ok(())
}

async fn validation_call(
    peer: &Peer<RoleClient>,
    name: &str,
    args: Value,
) -> std::result::Result<CallToolResult, ServiceError> {
    tokio::time::timeout(
        Duration::from_secs(10),
        peer.call_tool(
            CallToolRequestParams::new(name.to_owned())
                .with_arguments(args.as_object().unwrap().clone()),
        ),
    )
    .await
    .expect("actual normal tool reply")
}

#[tokio::test]
async fn local_tool_validation_result_preserves_checks_and_preworker_authority() -> Result<()> {
    let d = tempdir()?;
    let missing = d.path().join("not-created/index.sqlite");
    let cases = [
        (
            "search",
            json!({"query":"a".repeat(20_000)}),
            "maximum length",
            "maximum length",
        ),
        (
            "explore",
            json!({"query":"b".repeat(50_000)}),
            "maximum length",
            "maximum length",
        ),
        (
            "callers",
            json!({"symbol":"c".repeat(15_000)}),
            "maximum length",
            "maximum length",
        ),
        (
            "impact",
            json!({"symbol":"d".repeat(11_000)}),
            "maximum length",
            "maximum length",
        ),
        (
            "search",
            json!({"query":"alpha","projectPath":"/tmp/".to_owned()+&"x".repeat(5000)}),
            "projectPath",
            "projectPath",
        ),
        (
            "files",
            json!({"path":"src/".to_owned()+&"y".repeat(5000)}),
            "path",
            "path",
        ),
        (
            "files",
            json!({"pattern":"*".repeat(5000)}),
            "pattern",
            "pattern",
        ),
        (
            "search",
            json!({"query":"alpha","projectPath":12345}),
            "projectPath",
            "projectPath",
        ),
        (
            "search",
            json!({"query":null}),
            "query must be a string",
            "non-empty string",
        ),
        (
            "search",
            json!({"query":""}),
            "query must not be blank",
            "non-empty string",
        ),
        (
            "callers",
            json!({"symbol":123}),
            "symbol must be a string",
            "non-empty string",
        ),
        (
            "explore",
            json!({}),
            "missing argument query",
            "non-empty string",
        ),
        (
            "impact",
            json!({"symbol":[]}),
            "symbol must be a string",
            "non-empty string",
        ),
        (
            "node",
            json!({"symbol":false}),
            "symbol must be a string",
            "symbol must be a string",
        ),
        (
            "callees",
            json!({"symbol":{}}),
            "symbol must be a string",
            "non-empty string",
        ),
    ];
    let mut catalogs = vec![];
    for enabled in [false, true] {
        let slots = Arc::new(Semaphore::new(0));
        let s = Session::start(
            handler(&missing, "r", Some("all"), false, true, slots.clone())
                .with_tool_validation_result(enabled),
        )
        .await;
        catalogs.push(serde_json::to_value(s.peer().list_tools(None).await?)?);
        for (tool, arg, default, compatible) in &cases {
            let name = format!("spannercg_{tool}");
            let reply = validation_call(s.peer(), &name, arg.clone()).await;
            let text = if enabled {
                one_text(reply?, true)
            } else {
                invalid(reply)
            };
            assert!(
                text.contains(if enabled { *compatible } else { *default }),
                "{name}: {text}"
            );
            assert!(
                text.len() < 256
                    && !text.contains(&"a".repeat(256))
                    && !text.contains(&"b".repeat(256)),
                "input echoed"
            );
        }
        // Unknown/disabled tools and the independently granted navigation decoder
        // are not normal application argument validation.
        assert_eq!(
            invalid(validation_call(s.peer(), "spannercg_unknown", json!({"query":null})).await),
            "unknown or disabled tool"
        );
        invalid(send(s.peer(), json!({"request":{"operation":"cycles"}})).await);
        for q in [
            json!({"query":"x","limit":999999}),
            json!({"query":"x","limit":-5}),
            json!({"query":"x","limit":"abc"}),
            json!({"query":"x","unexpected":"PRIVATE_BAD_FIELD_MARKER"}),
        ] {
            let reply = validation_call(s.peer(), "spannercg_search", q).await;
            let text = if enabled {
                one_text(reply?, true)
            } else {
                invalid(reply)
            };
            assert!(!text.contains("PRIVATE_BAD_FIELD_MARKER"));
        }
        // A valid request still needs a worker; no slot and no archive are
        // available, so bypassing validation never qualifies as success.
        match validation_call(s.peer(), "spannercg_search", json!({"query":"x"})).await {
            Err(ServiceError::McpError(e)) => {
                assert_eq!(e.message, "concurrency limit reached; retry")
            }
            _ => panic!("valid request unexpectedly skipped admission"),
        }
        assert_eq!(slots.available_permits(), 0);
        assert!(!missing.parent().unwrap().exists());
        s.finish().await;
    }
    assert_eq!(catalogs[0], catalogs[1]);
    let slots = Arc::new(Semaphore::new(0));
    let s = Session::start(
        handler(&missing, "r", Some("search"), false, false, slots)
            .with_tool_validation_result(true),
    )
    .await;
    assert_eq!(
        invalid(validation_call(s.peer(), "spannercg_callers", json!({"symbol":null})).await),
        "unknown or disabled tool"
    );
    s.finish().await;
    assert!(!missing.parent().unwrap().exists());
    // Normal selected indexed source and valid requests remain byte-equivalent.
    let f = Fixture::new(false, false)?;
    let before = archive_bytes(&f.db)?;
    let mut replies = vec![];
    for enabled in [false, true] {
        let s = Session::start(
            handler(
                &f.db,
                "r",
                Some("all"),
                false,
                false,
                Arc::new(Semaphore::new(SLOTS)),
            )
            .with_tool_validation_result(enabled),
        )
        .await;
        let reply = validation_call(s.peer(), "spannercg_search", json!({"query":"main"})).await?;
        replies.push(one_text(reply, false));
        // Syntactically valid but unavailable authority remains the existing
        // runtime denial; the profile never grants access.
        let text = one_text(
            validation_call(
                s.peer(),
                "spannercg_search",
                json!({"query":"main","projectPath":"/not-selected"}),
            )
            .await?,
            true,
        );
        assert!(text.contains("projectPath is unavailable"));
        s.finish().await;
    }
    assert_eq!(replies[0], replies[1]);
    unchanged(&f.db, before)?;
    Ok(())
}

#[cfg(unix)]
fn freshness_handler(
    db: &Path,
    root: &Path,
    enabled: bool,
    markdown: bool,
) -> Result<GraphHandler> {
    let service = Service {
        db: db.to_owned(),
        repo: Some("fresh".into()),
        root: Some(root.canonicalize()?),
        catalog: Catalog::new(Some("all"))?,
    };
    let service = if markdown {
        service.with_response_format(crate::navigation_markdown::ResponseFormat::Markdown)
    } else {
        service
    };
    GraphHandler::new(service, Arc::new(Semaphore::new(SLOTS)))
        .with_local_freshness(enabled.then_some(root))
}

#[cfg(unix)]
async fn freshness_text(peer: &Peer<RoleClient>, tool: &str, a: Value) -> Result<String> {
    Ok(one_text(validation_call(peer, tool, a).await?, false))
}

#[cfg(unix)]
#[tokio::test]
async fn local_source_freshness_samples_bytes_same_size_mtime_and_resync() -> Result<()> {
    use std::fs::{File, FileTimes};
    const OLD: &str = "export function freshnessTarget(): string {\n  return 'ARCHIVED_ONLY';\n}\n";
    const NEW: &str = "export function freshnessTarget(): string {\n  return 'CURRENT__ONLY';\n}\n";
    assert_eq!(OLD.len(), NEW.len());
    for store_source in [false, true] {
        let d = tempdir()?;
        let root = d.path().canonicalize()?.join("repo");
        fs::create_dir(&root)?;
        let file = root.join("a.ts");
        fs::write(&file, OLD)?;
        let indexed_mtime = file.metadata()?.modified()?;
        let db = d.path().join("graph.sqlite");
        let options = cg_indexer::IndexOptions {
            store_source,
            ..Default::default()
        };
        let mut writer = Store::open(&db)?;
        cg_indexer::index_held(
            &mut writer,
            &root,
            fs::File::open(&root)?,
            "fresh",
            &options,
        )?;
        drop(writer);
        let s = Session::start(freshness_handler(&db, &root, true, false)?).await;
        let m = Session::start(freshness_handler(&db, &root, true, true)?).await;
        let default = Session::start(freshness_handler(&db, &root, false, false)?).await;
        let node = json!({"symbol":"freshnessTarget","includeCode":true});
        let explore = json!({"query":"freshnessTarget"});
        let read = |text: String| -> Value { serde_json::from_str(&text).unwrap() };
        let initial = read(freshness_text(s.peer(), "spannercg_node", node.clone()).await?);
        assert_eq!(
            initial["sourceFreshness"]["files"],
            json!([{"path":"a.ts","checkout":"matched"}])
        );
        assert_eq!(initial["sourceFreshness"]["revision"], initial["revision"]);
        assert_eq!(initial["nodes"][0]["code"]["available"], store_source);
        assert_eq!(initial.to_string().contains("ARCHIVED_ONLY"), store_source);
        let rev = initial["revision"].clone();
        fs::write(&file, OLD)?;
        let identical = read(freshness_text(s.peer(), "spannercg_node", node.clone()).await?);
        assert_eq!(identical, initial);

        fs::write(&file, NEW)?;
        File::options()
            .write(true)
            .open(&file)?
            .set_times(FileTimes::new().set_modified(indexed_mtime))?;
        assert_eq!(file.metadata()?.len(), OLD.len() as u64);
        assert_eq!(file.metadata()?.modified()?, indexed_mtime);
        let drifted = read(freshness_text(s.peer(), "spannercg_node", node.clone()).await?);
        assert_eq!(drifted["revision"], rev);
        assert_eq!(
            drifted["sourceFreshness"]["files"],
            json!([{"path":"a.ts","checkout":"drifted"}])
        );
        assert_eq!(drifted["nodes"][0]["code"]["available"], false);
        assert!(!drifted.to_string().contains("ARCHIVED_ONLY"));
        assert!(!drifted.to_string().contains("CURRENT__ONLY"));
        let ex = read(freshness_text(s.peer(), "spannercg_explore", explore.clone()).await?);
        assert_eq!(ex["revision"], rev);
        assert_eq!(
            ex["sourceFreshness"]["files"],
            json!([{"path":"a.ts","checkout":"drifted"}])
        );
        assert_eq!(ex["sourceBytes"], 0);
        assert_eq!(ex["counts"]["filesWithSource"], 0);
        assert!(
            !ex.to_string().contains("ARCHIVED_ONLY") && !ex.to_string().contains("CURRENT__ONLY")
        );
        for (tool, args) in [
            ("spannercg_node", node.clone()),
            ("spannercg_explore", explore.clone()),
        ] {
            let text = freshness_text(m.peer(), tool, args).await?;
            assert!(text.contains("changed on disk after it was last indexed"));
            assert!(text.contains("line references may be shifted"));
            assert!(!text.contains("ARCHIVED_ONLY") && !text.contains("CURRENT__ONLY"));
        }
        let ordinary = read(freshness_text(default.peer(), "spannercg_node", node.clone()).await?);
        assert!(ordinary.get("sourceFreshness").is_none());
        assert_eq!(ordinary.to_string().contains("ARCHIVED_ONLY"), store_source);
        assert!(!ordinary.to_string().contains("CURRENT__ONLY"));

        fs::remove_file(&file)?;
        let absent = read(freshness_text(s.peer(), "spannercg_node", node.clone()).await?);
        assert_eq!(
            absent["sourceFreshness"]["files"],
            json!([{"path":"a.ts","checkout":"absent"}])
        );
        fs::write(&file, NEW)?;
        let mut writer = Store::open(&db)?;
        cg_indexer::index_held(
            &mut writer,
            &root,
            fs::File::open(&root)?,
            "fresh",
            &options,
        )?;
        drop(writer);
        let fresh = read(freshness_text(s.peer(), "spannercg_node", node.clone()).await?);
        assert_ne!(fresh["revision"], rev);
        assert_eq!(
            fresh["sourceFreshness"]["files"],
            json!([{"path":"a.ts","checkout":"matched"}])
        );
        assert_eq!(fresh.to_string().contains("CURRENT__ONLY"), store_source);
        assert!(!fresh.to_string().contains("ARCHIVED_ONLY"));
        s.finish().await;
        m.finish().await;
        default.finish().await;
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_source_freshness_refuses_unbound_checkout_and_keeps_foreign_repo_archive_only(
) -> Result<()> {
    let d = tempdir()?;
    let primary = d.path().canonicalize()?.join("selected");
    let other = d.path().canonicalize()?.join("other");
    for root in [&primary, &other] {
        fs::create_dir(root)?;
        fs::write(
            root.join("a.ts"),
            "export function freshnessTarget() { return 1; }\n",
        )?;
    }
    let db = d.path().join("graph.sqlite");
    let mut store = Store::open(&db)?;
    let opts = cg_indexer::IndexOptions {
        store_source: false,
        ..Default::default()
    };
    cg_indexer::index_held(
        &mut store,
        &primary,
        fs::File::open(&primary)?,
        "fresh",
        &opts,
    )?;
    cg_indexer::index_held(
        &mut store,
        &other,
        fs::File::open(&other)?,
        "foreign",
        &opts,
    )?;
    drop(store);
    let s = Session::start(freshness_handler(&db, &primary, true, false)?).await;
    let u = Session::start(freshness_handler(&db, &other, true, false)?).await;
    let args = json!({"symbol":"freshnessTarget","includeCode":true});
    let error = one_text(
        validation_call(u.peer(), "spannercg_node", args.clone()).await?,
        true,
    );
    assert!(error.contains("checkout is not uniquely bound"));
    let text = freshness_text(
        s.peer(),
        "spannercg_node",
        json!({
            "repo":"foreign","symbol":"freshnessTarget","includeCode":true
        }),
    )
    .await?;
    let foreign: Value = serde_json::from_str(&text)?;
    assert_eq!(foreign["repo"], "foreign");
    assert!(foreign.get("sourceFreshness").is_none());
    assert_eq!(foreign["nodes"][0]["code"]["available"], false);
    let denied = validation_call(
        s.peer(),
        "spannercg_node",
        json!({
            "projectPath":other,"symbol":"freshnessTarget","includeCode":true
        }),
    )
    .await?;
    assert!(one_text(denied, true).contains("outside configured project root"));
    // Replacing an indexed file with a symlink is not a match and cannot expose bytes.
    fs::remove_file(primary.join("a.ts"))?;
    std::os::unix::fs::symlink(other.join("a.ts"), primary.join("a.ts"))?;
    let response: Value =
        serde_json::from_str(&freshness_text(s.peer(), "spannercg_node", args).await?)?;
    assert_eq!(
        response["sourceFreshness"]["files"],
        json!([{"path":"a.ts","checkout":"notInspected"}])
    );
    assert_eq!(response["nodes"][0]["code"]["available"], false);
    s.finish().await;
    u.finish().await;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_source_freshness_limits_distinct_paths_and_withholds_config() -> Result<()> {
    let d = tempdir()?;
    let root = d.path().canonicalize()?.join("repo");
    fs::create_dir(&root)?;
    for index in 0..6 {
        fs::write(
            root.join(format!("f{index}.ts")),
            format!("export function sharedFreshness() {{ return {index}; }}\n"),
        )?;
    }
    fs::write(root.join("protected.yml"), "password: P77_CONFIG_PRIVATE\n")?;
    let db = d.path().join("graph.sqlite");
    let mut store = Store::open(&db)?;
    let opts = cg_indexer::IndexOptions {
        store_source: false,
        ..Default::default()
    };
    cg_indexer::index_held(&mut store, &root, fs::File::open(&root)?, "fresh", &opts)?;
    drop(store);
    let s = Session::start(freshness_handler(&db, &root, true, false)?).await;
    let value: Value = serde_json::from_str(
        &freshness_text(
            s.peer(),
            "spannercg_node",
            json!({
                "symbol":"sharedFreshness", "includeCode":true
            }),
        )
        .await?,
    )?;
    assert_eq!(value["nodes"].as_array().unwrap().len(), 6);
    let observations = value["sourceFreshness"]["files"].as_array().unwrap();
    assert_eq!(observations.len(), 4);
    assert_eq!(value["sourceFreshness"]["omittedFiles"], 2);
    assert!(observations.iter().all(|f| f["checkout"] == "matched"));
    let paths = observations
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(paths.len(), 4);
    let protected: Value = serde_json::from_str(
        &freshness_text(
            s.peer(),
            "spannercg_node",
            json!({
                "file":"protected.yml"
            }),
        )
        .await?,
    )?;
    assert_eq!(
        protected["sourceFreshness"]["files"],
        json!([{"path":"protected.yml","checkout":"notInspected"}])
    );
    assert_eq!(protected["code"]["withheld"], true);
    assert!(!protected.to_string().contains("P77_CONFIG_PRIVATE"));
    s.finish().await;
    Ok(())
}

const TASK_CONTEXT: &str = "spannercg_task_context";
#[cfg(unix)]
const CHECKOUT_TASK_CONTEXT: &str = "spannercg_task_context_checkout";

#[cfg(unix)]
async fn checkout_task_request(
    peer: &Peer<RoleClient>,
    args: Value,
) -> std::result::Result<CallToolResult, ServiceError> {
    tokio::time::timeout(
        Duration::from_secs(10),
        peer.call_tool(CallToolRequestParams::new(CHECKOUT_TASK_CONTEXT)
            .with_arguments(args.as_object().unwrap().clone())),
    ).await.expect("actual checkout task-context reply")
}

#[cfg(unix)]
#[tokio::test]
async fn checkout_task_context_is_separately_granted_and_digest_bound() -> Result<()> {
    use std::fs::{File, FileTimes};
    const OLD: &str = "export function billingTotal() {\n  return 'P215_MATCHED';\n}\n";
    const NEW: &str = "export function billingTotal() {\n  return 'P215_CHANGED';\n}\n";
    assert_eq!(OLD.len(), NEW.len());
    for retained in [false, true] {
        let d = tempdir()?;
        let root = d.path().canonicalize()?.join("repo");
        let other = d.path().canonicalize()?.join("foreign");
        fs::create_dir(&root)?;
        fs::create_dir(&other)?;
        let file = root.join("billing.ts");
        fs::write(&file, OLD)?;
        let mtime = file.metadata()?.modified()?;
        fs::write(root.join("application.yaml"), "guardedSetting: P215_PRIVATE_CONFIG\n")?;
        fs::write(other.join("billing.ts"), OLD)?;
        let oversized = format!(
            "export function oversizedBilling() {{ return 'P215_OVERSIZED'; }}\n/*{}*/\n",
            "x".repeat(cg_core::task_context::FILE_BOUND)
        );
        fs::write(root.join("oversized.ts"), oversized)?;
        let db = d.path().join("graph.sqlite");
        let mut writer = Store::open(&db)?;
        let opts = cg_indexer::IndexOptions { store_source: retained, ..Default::default() };
        cg_indexer::index_held(&mut writer, &root, File::open(&root)?, "r", &opts)?;
        cg_indexer::index_held(&mut writer, &other, File::open(&other)?, "other", &opts)?;
        assert!(writer.snapshot("r")?.unwrap().files.iter().any(|f|
            f.path == "billing.ts" && f.source.is_some() == retained));
        drop(writer);
        let before = archive_bytes(&db)?;
        let reader = Store::open_read_only(&db)?;
        let rev = reader.revision("r")?.unwrap();
        let wanted = task_arguments(&rev, "billingTotal");
        let make = |selected: &Path| -> Result<GraphHandler> {
            Ok(GraphHandler::new(Service {
                db: db.clone(), repo: Some("r".into()), root: Some(selected.to_owned()),
                catalog: Catalog::new(Some("all"))?,
            }, Arc::new(Semaphore::new(SLOTS))).with_task_context(true))
        };
        assert!(make(&other)?.with_checkout_task_context(Some(&other)).is_err());

        let ordinary = Session::start(make(&root)?.with_local_verified_source(Some(&root))?).await;
        assert!(!ordinary.peer().list_tools(None).await?.tools.iter().any(|t| t.name == CHECKOUT_TASK_CONTEXT));
        assert_eq!(invalid(checkout_task_request(ordinary.peer(), wanted.clone()).await), "unknown or disabled tool");
        let archive = compare_task(ordinary.peer(), &reader, "r", wanted.clone()).await?;
        assert_eq!(archive.to_string().contains("P215_MATCHED"), retained);

        // A checkout-only grant must not implicitly grant ordinary task context
        // or node/explore checkout source.
        let checkout_only = Session::start(make(&root)?.with_task_context(false)
            .with_checkout_task_context(Some(&root))?).await;
        assert_eq!(invalid(task_request(checkout_only.peer(), wanted.clone()).await), "unknown or disabled tool");
        let body = freshness_text(checkout_only.peer(), "spannercg_node",
            json!({"file":"billing.ts","includeCode":true})).await?;
        assert_eq!(body.contains("P215_MATCHED"), retained);
        assert!(!body.contains("verifiedCheckout"));
        assert!(one_text(checkout_task_request(checkout_only.peer(), wanted.clone()).await?, false).contains("P215_MATCHED"));
        checkout_only.finish().await;

        let s = Session::start(make(&root)?.with_checkout_task_context(Some(&root))?).await;
        let listing = s.peer().list_tools(None).await?;
        let names = listing.tools.iter().map(|t| t.name.as_ref()).collect::<Vec<_>>();
        let mut expected = OLD_ALL.to_vec();
        expected.extend([TASK_CONTEXT, CHECKOUT_TASK_CONTEXT]);
        assert_eq!(names, expected);
        let checkout = serde_json::to_value(listing.tools.last().unwrap())?;
        let indexed = serde_json::to_value(&listing.tools[listing.tools.len()-2])?;
        assert_eq!(checkout["inputSchema"], indexed["inputSchema"]);
        assert_eq!(checkout["annotations"], indexed["annotations"]);
        for rejected in [
            json!({"atRevision":rev,"query":"billingTotal","repo":"other"}),
            json!({"atRevision":rev,"query":"billingTotal","projectPath":other}),
            json!({"atRevision":rev,"query":"billingTotal","checkoutSource":root}),
            json!({"atRevision":rev,"query":"billingTotal","maxCodeBlocks":9}),
            json!({"query":"billingTotal"}),
        ] {
            assert!(!invalid(checkout_task_request(s.peer(), rejected).await).is_empty());
        }
        let raw = one_text(checkout_task_request(s.peer(), wanted.clone()).await?, false);
        assert!(raw.len() <= cg_core::task_context::JSON_BOUND);
        let actual: Value = serde_json::from_str(&raw)?;
        assert_eq!(actual["revision"], rev);
        assert_eq!(actual["repo"], "r");
        let node = actual["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "billingTotal").expect("indexed target");
        assert_eq!(node["code"]["origin"], "verifiedCheckout");
        assert!(node["code"]["text"].as_str().unwrap().contains("P215_MATCHED"));
        let mut args = wanted.clone();
        args["includeCode"] = json!(false);
        let no_source: Value = serde_json::from_str(&one_text(checkout_task_request(s.peer(), args.clone()).await?, false))?;
        assert_eq!(no_source, compare_task(s.peer(), &reader, "r", args).await?);
        assert_eq!(compare_task(s.peer(), &reader, "r", wanted.clone()).await?, archive);

        let protected = one_text(checkout_task_request(s.peer(), task_arguments(&rev, "guardedSetting")).await?, false);
        assert!(protected.contains("configuration values withheld") && !protected.contains("P215_PRIVATE_CONFIG"));
        let large = one_text(checkout_task_request(s.peer(), task_arguments(&rev, "oversizedBilling")).await?, false);
        assert!(large.contains("checkout file exceeds context source limit") && !large.contains("P215_OVERSIZED"));
        assert!(one_text(checkout_task_request(s.peer(), task_arguments("stale", "billingTotal")).await?, true).contains("expected revision"));

        fs::write(&file, NEW)?;
        File::options().write(true).open(&file)?.set_times(FileTimes::new().set_modified(mtime))?;
        let drift = one_text(checkout_task_request(s.peer(), wanted.clone()).await?, false);
        assert!(drift.contains("drifted"));
        assert!(!drift.contains("P215_MATCHED") && !drift.contains("P215_CHANGED"));
        assert_eq!(compare_task(s.peer(), &reader, "r", wanted.clone()).await?, archive);
        fs::remove_file(&file)?;
        let absent = one_text(checkout_task_request(s.peer(), wanted.clone()).await?, false);
        assert!(absent.contains("absent") && !absent.contains("P215_MATCHED"));
        fs::write(&file, OLD)?;
        let restored = one_text(checkout_task_request(s.peer(), wanted.clone()).await?, false);
        assert_eq!(restored, raw);
        let moved = root.with_extension("moved");
        fs::rename(&root, &moved)?;
        fs::create_dir(&root)?;
        fs::write(root.join("billing.ts"), OLD)?;
        let refusal = one_text(checkout_task_request(s.peer(), wanted.clone()).await?, true);
        assert!(refusal.contains("checkout identity changed") && !refusal.contains("P215_MATCHED"));
        assert_eq!(compare_task(s.peer(), &reader, "r", wanted).await?, archive);
        s.finish().await;
        ordinary.finish().await;
        drop(reader);
        unchanged(&db, before)?;
    }
    Ok(())
}


fn task_call(args: Value) -> CallToolRequestParams {
    CallToolRequestParams::new(TASK_CONTEXT).with_arguments(args.as_object().unwrap().clone())
}
async fn task_request(
    peer: &Peer<RoleClient>,
    args: Value,
) -> std::result::Result<CallToolResult, ServiceError> {
    tokio::time::timeout(Duration::from_secs(10), peer.call_tool(task_call(args)))
        .await
        .expect("actual task-context reply")
}
fn task_arguments(revision: &str, query: &str) -> Value {
    json!({"atRevision":revision,"query":query})
}
async fn compare_task(
    peer: &Peer<RoleClient>,
    archive: &Store,
    repo: &str,
    args: Value,
) -> Result<Value> {
    let mut query = args.clone();
    query.as_object_mut().unwrap().remove("atRevision").unwrap();
    // Public, existing SDK path; deliberately not the new scoped adapter.
    let expected = archive.query(Some(repo), "task_context", &query)?;
    let raw = one_text(task_request(peer, args).await?, false);
    assert!(raw.len() <= cg_core::task_context::JSON_BOUND);
    assert!(!raw.contains('\n'), "one compact JSON text item");
    let actual: Value = serde_json::from_str(&raw)?;
    assert_eq!(actual, expected);
    assert_eq!(actual["repo"], repo);
    Ok(actual)
}

#[tokio::test]
async fn local_task_context_grant_catalog_and_preworker_validation() -> Result<()> {
    assert!(Catalog::new(Some(TASK_CONTEXT)).is_err());
    let f = Fixture::new(false, false)?;
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let revision = reader.revision("r")?.unwrap();
    for (list, adaptive, old) in [
        (None, false, &["spannercg_explore"][..]),
        (Some("all"), false, OLD_ALL),
        (Some("all"), true, OLD_SMALL),
    ] {
        for grant in [false, true] {
            let session = Session::start(
                handler(
                    &f.db,
                    "r",
                    list,
                    adaptive,
                    false,
                    Arc::new(Semaphore::new(SLOTS)),
                )
                .with_task_context(grant),
            )
            .await;
            let listing = session.peer().list_tools(None).await?;
            let mut expected = old.to_vec();
            if grant {
                expected.push(TASK_CONTEXT);
            }
            assert_eq!(
                listing
                    .tools
                    .iter()
                    .map(|t| t.name.as_ref())
                    .collect::<Vec<_>>(),
                expected
            );
            if grant {
                let tool = serde_json::to_value(listing.tools.last().unwrap())?;
                let schema = &tool["inputSchema"];
                assert_eq!(schema["type"], "object");
                assert_eq!(schema["additionalProperties"], false);
                assert_eq!(schema["required"], json!(["atRevision", "query"]));
                assert_eq!(
                    schema["properties"]
                        .as_object()
                        .unwrap()
                        .keys()
                        .map(String::as_str)
                        .collect::<BTreeSet<_>>(),
                    BTreeSet::from([
                        "atRevision",
                        "query",
                        "maxNodes",
                        "depth",
                        "maxCodeBlocks",
                        "maxCodeBlockSize",
                        "includeCode"
                    ])
                );
                assert_eq!(tool["annotations"]["readOnlyHint"], true);
                assert_eq!(tool["annotations"]["destructiveHint"], false);
                assert_eq!(tool["annotations"]["openWorldHint"], false);
                compare_task(
                    session.peer(),
                    &reader,
                    "r",
                    task_arguments(&revision, "processValue"),
                )
                .await?;
            } else {
                assert_eq!(
                    invalid(
                        task_request(session.peer(), task_arguments(&revision, "processValue"))
                            .await
                    ),
                    "unknown or disabled tool"
                );
            }
            session.finish().await;
        }
    }
    drop(reader);
    unchanged(&f.db, before)?;

    // No DB and no worker permit: malformed input must still fail validation.
    let missing = f._dir.path().join("not-created.sqlite");
    let slots = Arc::new(Semaphore::new(0));
    let invalid_session = Session::start(
        handler(&missing, "r", None, false, false, slots.clone()).with_task_context(true),
    )
    .await;
    for args in [
        json!({"query":"x"}),
        json!({"atRevision":null,"query":"x"}),
        json!({"atRevision":" \n","query":"x"}),
        json!({"atRevision":"one","query":null}),
        json!({"atRevision":"one","query":123}),
        json!({"atRevision":"one","query":"é".repeat(2049)}),
        json!({"atRevision":"one","query":"x","repo":"foreign"}),
        json!({"atRevision":"one","query":"x","projectPath":"/tmp/foreign"}),
        json!({"atRevision":"one","query":"x","includeCode":null}),
        json!({"atRevision":"one","query":"x","maxNodes":33}),
        json!({"atRevision":"one","query":"x","depth":3}),
        json!({"atRevision":"one","query":"x","maxCodeBlocks":9}),
        json!({"atRevision":"one","query":"x","maxCodeBlockSize":4097}),
    ] {
        assert!(!invalid(task_request(invalid_session.peer(), args).await).is_empty());
    }
    invalid_session.finish().await;
    assert!(!missing.exists());
    assert_eq!(slots.available_permits(), 0);
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_task_context_matches_indexed_projection_and_rejects_stale_revision() -> Result<()> {
    let d = tempdir()?;
    let root = d.path().canonicalize()?.join("repo");
    let peer = d.path().canonicalize()?.join("peer");
    for dir in [&root, &peer] {
        fs::create_dir(dir)?;
        fs::write(
            dir.join("a.ts"),
            concat!(
                "export function contextRoot(): number {\n",
                "  /* P79_ARCHIVED_CONTEXT */\n",
                "  return helper();\n}\n",
                "function helper(): number { return 7; }\n"
            ),
        )?;
        fs::write(
            dir.join("application.yaml"),
            "guardedSetting: P79_PRIVATE_CONFIG\n",
        )?;
    }
    let db = d.path().join("graph.sqlite");
    let mut writer = Store::open(&db)?;
    for (dir, repo, store_source) in [(&root, "retained", true), (&peer, "bare", false)] {
        cg_indexer::index_held(
            &mut writer,
            dir,
            fs::File::open(dir)?,
            repo,
            &cg_indexer::IndexOptions {
                store_source,
                ..Default::default()
            },
        )?;
    }
    writer.create_repository("empty")?;
    drop(writer);
    fs::write(
        root.join("a.ts"),
        "export function changedRoot(): number { return 99; }\n",
    )?;
    fs::remove_file(peer.join("a.ts"))?;

    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let original = reader.revision("retained")?.unwrap();
    for (repo, dir, retained) in [("retained", &root, true), ("bare", &peer, false)] {
        let local = Service {
            db: db.clone(),
            repo: Some(repo.into()),
            root: Some(dir.clone()),
            catalog: Catalog::new(Some("all"))?,
        };
        // Coexist with the ordinary node/explore freshness grant; task context
        // itself must remain archived-only and not sample the checkout.
        let s = Session::start(
            GraphHandler::new(local, Arc::new(Semaphore::new(SLOTS)))
                .with_local_freshness(Some(dir))?
                .with_task_context(true),
        )
        .await;
        let rev = reader.revision(repo)?.unwrap();
        let wanted = task_arguments(&rev, "contextRoot");
        let answer = compare_task(s.peer(), &reader, repo, wanted.clone()).await?;
        assert!(answer.get("sourceFreshness").is_none());
        assert_eq!(answer["revision"], rev);
        assert!(answer["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["repo"] == repo));
        let target = answer["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["name"] == "contextRoot")
            .expect("entry declaration");
        assert!(target["entryEvidence"].is_string());
        assert_eq!(target["code"]["available"], retained);
        assert_eq!(
            answer.to_string().contains("P79_ARCHIVED_CONTEXT"),
            retained
        );
        assert!(!answer.to_string().contains("changedRoot"));
        let mut no_code = wanted.clone();
        no_code["includeCode"] = json!(false);
        no_code["maxNodes"] = json!(1);
        no_code["depth"] = json!(0);
        no_code["maxCodeBlocks"] = json!(0);
        no_code["maxCodeBlockSize"] = json!(0);
        let compact = compare_task(s.peer(), &reader, repo, no_code).await?;
        assert_eq!(compact["includeCode"], false);
        assert!(compact["nodes"].as_array().unwrap().len() <= 1);
        assert!(!compact.to_string().contains("P79_ARCHIVED_CONTEXT"));
        let snapshot = reader.snapshot(repo)?.unwrap();
        let config = snapshot
            .files
            .iter()
            .find(|f| f.path == "application.yaml")
            .expect("indexed configuration");
        assert_eq!(config.source.is_some(), retained);
        assert!(config.nodes.iter().any(
            |n| n.name == "guardedSetting" && n.metadata["configKeyOrigin"] == "structural-v1"
        ));
        let protected = compare_task(
            s.peer(),
            &reader,
            repo,
            task_arguments(&rev, "guardedSetting"),
        )
        .await?;
        let key = protected["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["name"] == "guardedSetting")
            .expect("structural configuration key");
        assert_eq!(key["filePath"], "application.yaml");
        assert_eq!(
            key["code"],
            json!({"available":false,"reason":"configuration values withheld"})
        );
        assert!(!protected.to_string().contains("P79_PRIVATE_CONFIG"));
        let empty = compare_task(s.peer(), &reader, repo, task_arguments(&rev, "")).await?;
        assert_eq!(empty["nodes"], json!([]));
        assert!(one_text(
            task_request(s.peer(), task_arguments("stale", "contextRoot")).await?,
            true
        )
        .contains("expected revision"));
        let mut foreign = wanted;
        foreign["repo"] = json!(if retained { "bare" } else { "retained" });
        assert!(invalid(task_request(s.peer(), foreign).await).contains("repository is selected"));
        s.finish().await;
    }
    let rev = reader.revision("empty")?.unwrap();
    let empty_session = Session::start(
        handler(
            &db,
            "empty",
            None,
            false,
            false,
            Arc::new(Semaphore::new(SLOTS)),
        )
        .with_task_context(true),
    )
    .await;
    assert!(one_text(
        task_request(empty_session.peer(), task_arguments(&rev, "contextRoot")).await?,
        true
    )
    .contains("repository is not published"));
    empty_session.finish().await;
    drop(reader);
    unchanged(&db, before)?;

    let mut writer = Store::open(&db)?;
    cg_indexer::index_held(
        &mut writer,
        &root,
        fs::File::open(&root)?,
        "retained",
        &cg_indexer::IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )?;
    drop(writer);
    let reader = Store::open_read_only(&db)?;
    let new_revision = reader.revision("retained")?.unwrap();
    assert_ne!(original, new_revision);
    let new_session = Session::start(
        handler(
            &db,
            "retained",
            None,
            false,
            false,
            Arc::new(Semaphore::new(SLOTS)),
        )
        .with_task_context(true),
    )
    .await;
    assert!(one_text(
        task_request(new_session.peer(), task_arguments(&original, "contextRoot")).await?,
        true
    )
    .contains("expected revision"));
    let changed = compare_task(
        new_session.peer(),
        &reader,
        "retained",
        task_arguments(&new_revision, "changedRoot"),
    )
    .await?;
    assert!(changed["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "changedRoot"));
    assert!(!changed.to_string().contains("P79_ARCHIVED_CONTEXT"));
    new_session.finish().await;
    Ok(())
}

#[tokio::test]
async fn local_task_context_queued_cancellation_recovers() -> Result<()> {
    use crate::read_admission::{PENDING_LIMIT, WAIT_LIMIT};
    let f = Fixture::new(false, false)?;
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let revision = reader.revision("r")?.unwrap();
    let request = task_arguments(&revision, "processValue");
    let slots = Arc::new(Semaphore::new(1));
    let h = handler(&f.db, "r", None, false, false, slots.clone())
        .with_task_context(true)
        .with_queue(true);
    let observer = h.clone();
    let s = Session::start(h).await;
    let held = slots.clone().acquire_owned().await?;
    let started = std::time::Instant::now();
    let queued = s
        .peer()
        .send_cancellable_request(
            ClientRequest::CallToolRequest(CallToolRequest::new(task_call(request.clone()))),
            PeerRequestOptions::no_options(),
        )
        .await?;
    tokio::time::timeout(Duration::from_secs(2), async {
        while observer.pending_available() != Some(PENDING_LIMIT - 1) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("actual queued context admission");
    queued.cancel(Some("fixture cancellation".into())).await?;
    tokio::time::timeout(Duration::from_secs(2), async {
        while observer.pending_available() != Some(PENDING_LIMIT) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("actual cancelled context queue exit");
    assert!(
        started.elapsed() < WAIT_LIMIT,
        "natural queue timeout is not cancellation evidence"
    );
    assert_eq!(
        slots.available_permits(),
        0,
        "held worker permit released early"
    );
    drop(held);
    let result = compare_task(s.peer(), &reader, "r", request).await?;
    assert!(result["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "processValue"));
    assert_eq!(slots.available_permits(), 1);
    s.finish().await;
    drop(reader);
    unchanged(&f.db, before)?;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_project_aliases_route_exact_published_archives_without_source_reads() -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("graph.sqlite");
    let billing = d.path().join("billing");
    let admin = d.path().join("admin");
    let mut writer = Store::open(&db)?;
    let mut revisions = Vec::new();
    for (root, repo, marker, retain) in [
        (&billing, "billing", "BILLING_ARCHIVE", true),
        (&admin, "admin", "ADMIN_PRIVATE", false),
    ] {
        fs::create_dir(root)?;
        fs::write(
            root.join("same.ts"),
            format!("export function sharedName(): string {{ return '{marker}'; }}\n"),
        )?;
        let published = cg_indexer::index(
            &mut writer,
            root,
            repo,
            &cg_indexer::IndexOptions {
                store_source: retain,
                ..Default::default()
            },
        )?;
        assert!(published.published);
        revisions.push(published.revision);
        fs::remove_dir_all(root)?;
    }
    writer.create_repository("empty")?;
    drop(writer);
    let alias = |path: &Path, repo: &str| format!("{}={repo}", path.display());
    let entries = [alias(&billing, "billing"), alias(&admin, "admin")];
    let aliases = crate::project_alias::ProjectAliases::new(&entries, &db)?;
    let handler = || {
        GraphHandler::new(
            Service {
                db: db.clone(),
                repo: None,
                root: None,
                catalog: Catalog::new(Some("all")).unwrap(),
            },
            Arc::new(Semaphore::new(SLOTS)),
        )
    };
    let q = json!({"symbol":"sharedName","includeCode":true});
    let baseline = Session::start(handler()).await;
    let catalog = baseline.peer().list_tools(None).await?.tools;
    assert_eq!(catalog.len(), 9);
    assert!(catalog
        .iter()
        .all(
            |tool| serde_json::to_value(tool).unwrap()["inputSchema"]["properties"]
                .get("projectPath")
                .is_none()
        ));
    baseline.finish().await;
    let session = Session::start(handler().with_project_aliases(Some(aliases))).await;
    let peer = session.peer();
    let catalog = peer.list_tools(None).await?.tools;
    assert_eq!(catalog.len(), 9);
    for tool in &catalog {
        let schema = serde_json::to_value(tool)?;
        let property = &schema["inputSchema"]["properties"]["projectPath"];
        assert_eq!(property.is_object(), tool.name != "spannercg_list_repos");
        if property.is_object() {
            assert!(property["description"]
                .as_str()
                .unwrap()
                .contains("Exact operator-configured"));
        }
    }
    let snapshot = archive_bytes(&db)?;
    for (i, root, repo, retained) in [(0, &billing, "billing", true), (1, &admin, "admin", false)] {
        let direct = Store::open_read_only(&db)?.query(Some(repo), "node", &q)?;
        for args in [
            json!({"symbol":"sharedName","includeCode":true,"projectPath":root}),
            json!({"symbol":"sharedName","includeCode":true,"repo":repo,"projectPath":root}),
            json!({"symbol":"sharedName","includeCode":true,"repo":repo}),
        ] {
            let response = validation_call(peer, "spannercg_node", args).await?;
            let actual: Value = serde_json::from_str(&one_text(response, false))?;
            assert_eq!(actual, direct);
            assert_eq!(actual["repo"], repo);
            assert_eq!(actual["revision"], revisions[i]);
            assert_eq!(actual["nodes"][0]["code"]["available"], retained);
            assert_eq!(actual.to_string().contains("BILLING_ARCHIVE"), retained);
            assert!(!actual.to_string().contains("ADMIN_PRIVATE"));
        }
    }
    for (path, repo, message) in [
        (billing.clone(), Some("admin"), "different repositories"),
        (billing.join("nested"), None, "not a configured alias"),
        (d.path().join("elsewhere"), None, "not a configured alias"),
        (billing.join("../admin"), None, "invalid absolute lexical"),
    ] {
        let mut args = json!({"symbol":"sharedName","projectPath":path});
        if let Some(repo) = repo {
            args["repo"] = json!(repo);
        }
        assert!(
            one_text(validation_call(peer, "spannercg_node", args).await?, true).contains(message)
        );
    }
    session.finish().await;
    unchanged(&db, snapshot)?;

    // Unknown, unindexed, duplicated and overlapping entries are startup errors.
    for invalid in [
        vec![alias(&billing, "missing")],
        vec![alias(&billing, "empty")],
        vec![entries[0].clone(), entries[0].clone()],
        vec![entries[0].clone(), alias(&billing.join("nested"), "admin")],
        vec!["relative=billing".into()],
        vec!["/a/../b=billing".into()],
        vec!["/a//=billing".into()],
        vec!["/a/=billing".into()],
        vec!["/a=\n".into()],
        vec![format!("/{}=billing", "x".repeat(4096))],
        (0..33).map(|i| format!("/alias{i}=billing")).collect(),
        (0..20)
            .map(|i| format!("/{}{}=billing", i, "x".repeat(2000)))
            .collect(),
    ] {
        assert!(crate::project_alias::ProjectAliases::new(&invalid, &db).is_err());
    }
    let aliases = crate::project_alias::ProjectAliases::new(&entries, &db)?;
    let session = Session::start(handler().with_project_aliases(Some(aliases))).await;
    let mut writer = Store::open(&db)?;
    writer.clear_repository("admin", &revisions[1])?;
    drop(writer);
    let reply = validation_call(
        session.peer(),
        "spannercg_node",
        json!({"symbol":"sharedName","projectPath":admin}),
    )
    .await?;
    assert!(one_text(reply, true).contains("requires a published repository"));
    session.finish().await;
    Ok(())
}

#[tokio::test]
async fn local_omit_success_is_error_preserves_typed_results_and_failures() -> Result<()> {
    let f = Fixture::new(true, false)?;
    let snapshot = Store::open_read_only(&f.db)?.snapshot("peer")?.unwrap();
    let peer = id(&snapshot, "peerOnly");
    let revision = snapshot.revision;
    let root = f.peer.as_ref().unwrap();
    fs::remove_dir_all(root)?;
    let make_handler = |enabled, validation| {
        handler(
            &f.db,
            "peer",
            Some("node"),
            false,
            true,
            Arc::new(Semaphore::new(SLOTS)),
        )
        .with_task_context(true)
        .with_tool_validation_result(validation)
        .with_omit_success_is_error(enabled)
    };
    // Basic helper also leaves SDK protocol metadata intact; the real daemon
    // never enables this local-only flag.
    let meta = Some(MetaObject(serde_json::Map::from_iter([(
        "fixture/receipt".into(),
        json!({"revision":revision}),
    )])));
    let normal = make_handler(false, false)
        .successful_result("fixture".into())
        .with_meta(meta.clone());
    let compact = make_handler(true, false)
        .successful_result("fixture".into())
        .with_meta(meta);
    assert_eq!(normal.is_error, Some(false));
    let mut expected = normal;
    expected.is_error = None;
    assert_eq!(compact, expected);

    for validation in [false, true] {
        let normal = Session::start(make_handler(false, validation)).await;
        let compatible = Session::start(make_handler(true, validation)).await;
        assert_eq!(
            normal.peer().list_tools(None).await?,
            compatible.peer().list_tools(None).await?
        );
        for (tool, args) in [
            (
                "spannercg_node",
                json!({"symbol":"peerOnly","includeCode":true}),
            ),
            (TASK_CONTEXT, task_arguments(&revision, "peerOnly")),
            (
                NAV,
                args(
                    &revision,
                    &json!({"operation":"bfs","id":peer,"options":{"maxDepth":0}}),
                ),
            ),
        ] {
            let before = validation_call(normal.peer(), tool, args.clone()).await?;
            let after = validation_call(compatible.peer(), tool, args).await?;
            assert_eq!(before.is_error, Some(false));
            assert_eq!(after.is_error, None);
            let wire = serde_json::to_value(&after)?;
            assert!(wire.get("isError").is_none());
            if tool == "spannercg_node" {
                assert!(wire["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains(RETAINED));
            }
            let mut expected = before;
            expected.is_error = None;
            assert_eq!(after, expected);
        }
        // Missing repository, stale exact revision, and malformed received
        // arguments retain their original tool/protocol error behavior.
        for (tool, args) in [
            (
                "spannercg_node",
                json!({"symbol":"peerOnly","repo":"unknown"}),
            ),
            (TASK_CONTEXT, task_arguments("wrong-revision", "peerOnly")),
        ] {
            let before = validation_call(normal.peer(), tool, args.clone()).await?;
            let after = validation_call(compatible.peer(), tool, args).await?;
            assert_eq!(before.is_error, Some(true));
            assert_eq!(after, before);
        }
        let invalid_args = json!({"symbol":123});
        let before = validation_call(normal.peer(), "spannercg_node", invalid_args.clone()).await;
        let after = validation_call(compatible.peer(), "spannercg_node", invalid_args).await;
        if validation {
            let before = before?;
            assert_eq!(before.is_error, Some(true));
            assert_eq!(after?, before);
        } else {
            assert_eq!(invalid(before), invalid(after));
        }
        let disabled = json!({"query":"peerOnly"});
        assert_eq!(
            invalid(validation_call(normal.peer(), "spannercg_search", disabled.clone()).await),
            invalid(validation_call(compatible.peer(), "spannercg_search", disabled).await)
        );
        normal.finish().await;
        compatible.finish().await;
    }
    Ok(())
}

#[tokio::test]
async fn local_navigation_active_cancellation_withholds_completed_read_and_drains() -> Result<()> {
    use crate::local_navigation_cli::McpRequest;
    use tokio::sync::oneshot;

    let fixture = Fixture::new(false, false)?;
    let before = archive_bytes(&fixture.db)?;
    let (revision, query, expected) = {
        let reader = Store::open_read_only(&fixture.db)?;
        let root = id(&reader.snapshot("r")?.unwrap(), "main");
        let view = reader.read_view()?;
        let graph = view.local_graph("r")?;
        let query = json!({"operation":"bfs","id":root,"options":{"maxDepth":0}});
        let expected = oracle(&graph, &query)?;
        assert!(has_node(&expected, &root));
        (graph.revision.clone(), query, expected)
    }; // No live reader/view when finally comparing raw archive bytes.

    let slots = Arc::new(Semaphore::new(1));
    let local = handler(&fixture.db, "r", None, false, true, slots.clone());
    let parent = CancellationToken::new();
    let request = McpRequest::decode(args(&revision, &query))?;
    let (ready, entered) = oneshot::channel::<Value>();
    let (release, held) = std::sync::mpsc::channel::<()>();
    let (finished, exited_read) = oneshot::channel::<bool>();
    let active = local.clone();
    let caller = parent.clone();
    let mut task = tokio::spawn(async move {
        active
            .run_local_request(caller, move |store, repo, stopped| {
                assert_eq!(repo, "r");
                let read_stop = stopped.clone();
                let text = request.execute(store, repo, move || read_stop.is_cancelled())?;
                let actual: Value = serde_json::from_str(&text)?;
                ready
                    .send(actual)
                    .map_err(|_| anyhow::anyhow!("active read observer dropped"))?;
                // Barrier after the real indexed query, before its response leaves
                // the actual application handler. Cancellation is driven outside.
                held.recv_timeout(Duration::from_secs(8))?;
                finished
                    .send(stopped.is_cancelled())
                    .map_err(|_| anyhow::anyhow!("worker exit observer dropped"))?;
                Ok(text)
            })
            .await
    });

    let observed = tokio::time::timeout(Duration::from_secs(5), entered)
        .await
        .expect("actual active local read reached barrier")
        .expect("actual local read reply");
    // Save checks until after cleanup where possible; mutation must not leave a
    // blocked worker, even if cancellation never completes before release.
    let permits_at_read = slots.available_permits();
    parent.cancel();
    let before_release = tokio::time::timeout(Duration::from_secs(2), &mut task).await;
    let permits_at_cancel = slots.available_permits();
    release.send(())?;
    let worker_noticed_cancel = tokio::time::timeout(Duration::from_secs(5), exited_read)
        .await
        .expect("worker reached return after release")
        .expect("worker cancellation state");
    let late_completion = if before_release.is_err() {
        // Selected cancellation-select mutant cannot strand the real worker.
        Some(tokio::time::timeout(Duration::from_secs(5), task).await)
    } else {
        None
    };
    let permit = tokio::time::timeout(Duration::from_secs(5), slots.clone().acquire_owned())
        .await
        .expect("blocking worker returned active permit")
        .expect("active semaphore remained open");
    drop(permit);

    if let Some(late) = late_completion {
        let _ = late
            .expect("late handler task drained after release")
            .expect("late handler task panicked");
    }
    assert_eq!(
        observed, expected,
        "real indexed read at cancellation barrier"
    );
    assert_eq!(permits_at_read, 0, "active read did not own permit");
    assert_eq!(
        permits_at_cancel, 0,
        "cancelled active read released permit early"
    );
    assert!(
        worker_noticed_cancel,
        "active worker did not observe parent cancellation"
    );
    let err = before_release
        .expect("active cancellation must complete before worker release")
        .expect("handler task panicked")
        .expect_err("cancelled active read leaked a completed tool response");
    assert_eq!(err.code, ErrorCode::INTERNAL_ERROR);
    assert_eq!(err.message.as_ref(), "request cancelled");
    assert!(
        err.data.is_none(),
        "cancellation must not carry a response payload"
    );
    assert_eq!(slots.available_permits(), 1);

    // Reuse exact handler/archive/revision and real application query.
    let next = McpRequest::decode(args(&revision, &query))?;
    let complete = tokio::time::timeout(
        Duration::from_secs(5),
        local.run_local_request(CancellationToken::new(), move |store, repo, stopped| {
            next.execute(store, repo, move || stopped.is_cancelled())
        }),
    )
    .await
    .expect("same handler recovers after active worker drain")
    .expect("follow-up local read");
    let CallToolResponse::Complete(reply) = complete else {
        panic!("follow-up local read did not complete");
    };
    let got: Value = serde_json::from_str(&one_text(reply, false))?;
    assert_eq!(got, expected, "same handler changed indexed navigation");
    assert_eq!(slots.available_permits(), 1);
    {
        let reader = Store::open_read_only(&fixture.db)?;
        assert_eq!(reader.revision("r")?.as_deref(), Some(revision.as_str()));
    }
    unchanged(&fixture.db, before)?;
    Ok(())
}

#[cfg(unix)]
fn verified_source_handler(db: &Path, root: &Path, markdown: bool) -> Result<GraphHandler> {
    let service = Service {
        db: db.to_owned(), repo: Some("fresh".into()), root: Some(root.canonicalize()?),
        catalog: Catalog::new(Some("all"))?,
    };
    let service = if markdown {
        service.with_response_format(crate::navigation_markdown::ResponseFormat::Markdown)
    } else { service };
    GraphHandler::new(service, Arc::new(Semaphore::new(SLOTS)))
        .with_local_verified_source(Some(root))
}

#[cfg(unix)]
#[tokio::test]
async fn local_verified_navigation_is_explicit_and_never_uses_unmatched_source() -> Result<()> {
    use std::fs::{File, FileTimes};
    const OLD: &str = "export function verificationRoot() {\n  return 'MATCHED_207';\n}\n";
    const NEW: &str = "export function verificationRoot() {\n  return 'CHANGED_207';\n}\n";
    assert_eq!(OLD.len(), NEW.len());
    let d = tempdir()?;
    let root = d.path().canonicalize()?.join("repo");
    let foreign = d.path().canonicalize()?.join("foreign");
    fs::create_dir(&root)?;
    fs::create_dir(&foreign)?;
    let file = root.join("a.ts");
    fs::write(&file, OLD)?;
    fs::write(root.join("private.yml"), "password: P207_PROTECTED\n")?;
    fs::write(foreign.join("a.ts"), OLD)?;
    let indexed_mtime = file.metadata()?.modified()?;
    let db = d.path().join("graph.sqlite");
    let mut writer = Store::open(&db)?;
    let opts = cg_indexer::IndexOptions { store_source: false, ..Default::default() };
    cg_indexer::index_held(&mut writer, &root, File::open(&root)?, "fresh", &opts)?;
    cg_indexer::index_held(&mut writer, &foreign, File::open(&foreign)?, "other", &opts)?;
    let snapshot = writer.snapshot("fresh")?.unwrap();
    assert!(snapshot.files.iter().all(|f| f.source.is_none()));
    drop(writer);
    let s = Session::start(verified_source_handler(&db, &root, false)?).await;
    let m = Session::start(verified_source_handler(&db, &root, true)?).await;
    let default = Session::start(freshness_handler(&db, &root, false, false)?).await;
    let file_args = json!({"file":"a.ts","offset":2,"limit":1});
    let symbol_args = json!({"symbol":"verificationRoot","includeCode":true});
    let explore_args = json!({"query":"verificationRoot"});
    let file_result: Value = serde_json::from_str(&freshness_text(s.peer(),"spannercg_node",file_args.clone()).await?)?;
    assert_eq!(file_result["code"]["origin"], "verifiedCheckout");
    assert_eq!(file_result["code"]["startLine"], 2);
    assert_eq!(file_result["code"]["endLine"], 2);
    assert!(file_result["code"]["text"].as_str().unwrap().contains("MATCHED_207"));
    let ordinary: Value = serde_json::from_str(&freshness_text(default.peer(),"spannercg_node",file_args.clone()).await?)?;
    assert_eq!(ordinary["code"]["available"], false);
    assert!(ordinary.get("verifiedCheckoutSource").is_none());
    let ex: Value = serde_json::from_str(&freshness_text(s.peer(),"spannercg_explore",explore_args.clone()).await?)?;
    assert_eq!(ex["revision"], file_result["revision"]);
    assert!(ex["nodes"].as_array().unwrap().iter().any(|n| n["name"]=="verificationRoot" && n["code"]["origin"]=="verifiedCheckout"));
    assert!(serde_json::to_vec(&ex)?.len() <= ex["outputByteBudget"].as_u64().unwrap() as usize);
    let text = freshness_text(m.peer(),"spannercg_node",symbol_args.clone()).await?;
    assert!(text.contains("MATCHED_207") && text.contains("verified checkout sample"));
    let protected = freshness_text(s.peer(),"spannercg_node",json!({"file":"private.yml"})).await?;
    assert!(!protected.contains("P207_PROTECTED"));
    let no_code = freshness_text(s.peer(),"spannercg_node",json!({"file":"a.ts","includeCode":false})).await?;
    assert!(!no_code.contains("MATCHED_207"));
    let other: Value = serde_json::from_str(&freshness_text(s.peer(),"spannercg_node",
        json!({"repo":"other","symbol":"verificationRoot","includeCode":true})).await?)?;
    assert_eq!(other["nodes"][0]["code"]["available"], false);
    assert!(other.get("verifiedCheckoutSource").is_none());

    fs::write(&file, NEW)?;
    File::options().write(true).open(&file)?.set_times(FileTimes::new().set_modified(indexed_mtime))?;
    for (tool,args) in [("spannercg_node",file_args.clone()),("spannercg_node",symbol_args.clone()),("spannercg_explore",explore_args.clone())] {
        let drift = freshness_text(s.peer(),tool,args).await?;
        assert!(!drift.contains("MATCHED_207") && !drift.contains("CHANGED_207"));
        assert!(drift.contains("drifted"));
    }
    fs::remove_file(&file)?;
    let absent = freshness_text(s.peer(),"spannercg_node",file_args.clone()).await?;
    assert!(absent.contains("absent") && !absent.contains("MATCHED_207"));
    fs::write(&file, OLD)?;
    let restored: Value=serde_json::from_str(&freshness_text(s.peer(),"spannercg_node",file_args.clone()).await?)?;
    assert_eq!(restored,file_result);
    fs::remove_file(&file)?;
    std::os::unix::fs::symlink(foreign.join("a.ts"), &file)?;
    let error = one_text(validation_call(s.peer(),"spannercg_node",file_args.clone()).await?,true);
    assert!(!error.contains("MATCHED_207"));
    fs::remove_file(&file)?;
    fs::hard_link(foreign.join("a.ts"),&file)?;
    let error = one_text(validation_call(s.peer(),"spannercg_node",file_args).await?,true);
    assert!(!error.contains("MATCHED_207"));
    let reader=Store::open_read_only(&db)?;
    assert_eq!(reader.snapshot("fresh")?.unwrap(),snapshot);
    s.finish().await; m.finish().await; default.finish().await;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_verified_navigation_drift_never_falls_back_to_retained_source() -> Result<()> {
    let d=tempdir()?;
    let root=d.path().canonicalize()?.join("repo");
    fs::create_dir(&root)?;
    let path=root.join("a.ts");
    let old="export function retainedRoot() { return 'P207_OLD'; }\n";
    let changed="export function retainedRoot() { return 'P207_NEW'; }\n";
    fs::write(&path,old)?;
    let db=d.path().join("graph.sqlite");
    let mut store=Store::open(&db)?;
    let opts=cg_indexer::IndexOptions {store_source:true,..Default::default()};
    cg_indexer::index_held(&mut store,&root,fs::File::open(&root)?,"fresh",&opts)?;
    let before=store.snapshot("fresh")?.unwrap();
    assert!(before.files.iter().any(|f| f.source.as_deref()==Some(old)));
    drop(store);
    let s=Session::start(verified_source_handler(&db,&root,false)?).await;
    let archive=Session::start(freshness_handler(&db,&root,false,false)?).await;
    let entries = [format!("{}=fresh", root.display())];
    let aliases = crate::project_alias::ProjectAliases::new(&entries, &db)?;
    let explicit_alias = Session::start(
        verified_source_handler(&db, &root, false)?.with_project_aliases(Some(aliases)),
    ).await;
    let query=json!({"file":"a.ts"});
    let matched: Value=serde_json::from_str(&freshness_text(s.peer(),"spannercg_node",query.clone()).await?)?;
    assert_eq!(matched["code"]["origin"],"verifiedCheckout");
    fs::write(&path,changed)?;
    // Neither ordinary lexical selection nor a configured exact alias may
    // bypass the explicit profile into the retained archived body.
    for session in [&explicit_alias, &s] {
        for (tool, mut args) in [
            ("spannercg_node", query.clone()),
            ("spannercg_explore", json!({"query":"retainedRoot"})),
        ] {
            args["projectPath"] = json!(root);
            let reply = validation_call(session.peer(), tool, args).await?;
            let wire = serde_json::to_string(&reply)?;
            assert!(
                !wire.contains("P207_OLD") && !wire.contains("P207_NEW"),
                "projectPath revealed source despite the verified profile"
            );
            let error = one_text(reply, true);
            assert!(error.contains("projectPath is unavailable"));
        }
    }
    let ordinary: Value=serde_json::from_str(&freshness_text(archive.peer(),"spannercg_node",query.clone()).await?)?;
    assert_eq!(ordinary["code"]["origin"],"indexedSnapshot");
    assert!(ordinary["code"]["text"].as_str().unwrap().contains("P207_OLD"));
    for (tool,args) in [("spannercg_node",query),("spannercg_explore",json!({"query":"retainedRoot"}))] {
        let response=freshness_text(s.peer(),tool,args).await?;
        assert!(response.contains("drifted"));
        assert!(!response.contains("P207_OLD") && !response.contains("P207_NEW"));
    }
    assert_eq!(Store::open_read_only(&db)?.snapshot("fresh")?.unwrap(),before);
    s.finish().await;
    archive.finish().await;
    explicit_alias.finish().await;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_verified_navigation_refuses_foreign_paths_and_wrong_or_replaced_roots() -> Result<()> {
    let dir = tempdir()?;
    let base = dir.path().canonicalize()?;
    let root = base.join("repo");
    let other = base.join("other");
    let replacement = base.join("renamed");
    fs::create_dir(&root)?;
    fs::create_dir(&other)?;
    const SOURCE: &str = "export function boundRoot() { return 'P207_BOUND_BODY'; }\n";
    fs::write(root.join("a.ts"), SOURCE)?;
    // Same exact content at a different checkout is not a primary authority grant.
    fs::write(other.join("a.ts"), SOURCE)?;
    let db = base.join("graph.sqlite");
    let mut store = Store::open(&db)?;
    let opts = cg_indexer::IndexOptions { store_source: true, ..Default::default() };
    cg_indexer::index_held(&mut store, &root, fs::File::open(&root)?, "fresh", &opts)?;
    cg_indexer::index_held(&mut store, &other, fs::File::open(&other)?, "other", &opts)?;
    let primary = store.snapshot("fresh")?.unwrap();
    let foreign = store.snapshot("other")?.unwrap();
    drop(store);
    let s = Session::start(verified_source_handler(&db, &root, false)?).await;
    let wrong = Session::start(verified_source_handler(&db, &other, false)?).await;
    for tool in s.peer().list_tools(None).await?.tools {
        let schema = serde_json::to_value(&tool)?;
        if matches!(tool.name.as_ref(), "spannercg_node" | "spannercg_explore") {
            assert!(schema["inputSchema"]["properties"].get("projectPath").is_none());
        } else if tool.name != "spannercg_list_repos" {
            assert!(schema["inputSchema"]["properties"].get("projectPath").is_some());
        }
    }
    for (tool, args) in [
        ("spannercg_node", json!({"file":"a.ts"})),
        ("spannercg_explore", json!({"query":"boundRoot"})),
    ] {
        let mut foreign_args = args.clone();
        foreign_args["repo"] = json!("other");
        let archive = freshness_text(s.peer(), tool, foreign_args.clone()).await?;
        assert!(archive.contains("P207_BOUND_BODY") && archive.contains("indexedSnapshot"));
        assert!(!archive.contains("verifiedCheckoutSource") && !archive.contains("verifiedCheckout"));

        foreign_args["projectPath"] = json!(other);
        let error = one_text(validation_call(s.peer(), tool, foreign_args).await?, true);
        assert!(error.contains("projectPath is unavailable") && !error.contains("P207_BOUND_BODY"));

        let error = one_text(validation_call(wrong.peer(), tool, args).await?, true);
        assert!(error.contains("checkout is not uniquely bound") && !error.contains("P207_BOUND_BODY"));
    }
    fs::rename(&root, &replacement)?;
    // A replacement with identical bytes still is not the held directory.
    fs::create_dir(&root)?;
    fs::write(root.join("a.ts"), SOURCE)?;
    for (tool, args) in [
        ("spannercg_node", json!({"file":"a.ts"})),
        ("spannercg_explore", json!({"query":"boundRoot"})),
    ] {
        let error = one_text(validation_call(s.peer(), tool, args).await?, true);
        assert!(error.contains("checkout identity changed") && !error.contains("P207_BOUND_BODY"));
    }
    let reader = Store::open_read_only(&db)?;
    assert_eq!(reader.snapshot("fresh")?.unwrap(), primary);
    assert_eq!(reader.snapshot("other")?.unwrap(), foreign);
    s.finish().await;
    wrong.finish().await;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_verified_dynamic_syntax_uses_only_complete_matched_primary_bodies() -> Result<()> {
    use std::fs::{File, FileTimes};
    const ROUTER: &str = concat!(
        "type Handler = (p: unknown) => void;\n",
        "export class Router {\n",
        "  private table: Record<string, Handler> = {};\n",
        "  add(key: string, fn: Handler) { this.table[key] = fn; }\n",
        "  routeSave(payload: unknown) {\n",
        "    this.table['save'](payload);\n",
        "  }\n",
        "}",
    );
    const WIRED: &str = concat!(
        "import { Router } from './router';\n",
        "export function onSave(payload: unknown) { return payload; }\n",
        "export function wire(r: Router) { r.add(\"save\", onSave); }",
    );
    const BUS: &str = concat!(
        "type Action = { type: string; payload?: unknown };\n",
        "type Handler = (p: unknown) => void;\n",
        "export class Bus {\n",
        "  private table: Record<string, Handler> = {};\n",
        "  route(action: Action) {\n",
        "    this.table[action.type](action.payload);\n",
        "  }\n",
        "}",
    );
    const HANDLER: &str = "export function onSave(payload: unknown) { return payload; }";
    const SERVICE: &str = concat!(
        "class Service:\n",
        "    def handle_save(self, payload):\n",
        "        return payload\n",
        "\n",
        "    def process(self, kind, payload):\n",
        "        handler = getattr(self, 'handle_' + kind)\n",
        "        return handler(payload)",
    );
    struct Case {
        files: &'static [(&'static str, &'static str)],
        query: &'static str,
        owner: &'static str,
        path: &'static str,
        column: u32,
        form: &'static str,
        key: Option<(&'static str, &'static str, &'static str)>,
    }
    let cases = [
        Case {
            files: &[("src/router.ts", ROUTER), ("src/handlers.ts", WIRED)],
            query: "routeSave onSave", owner: "routeSave", path: "src/router.ts",
            column: 4, form: "computed-call", key: Some(("save", "literal spelling", "onSave")),
        },
        Case {
            files: &[("src/bus.ts", BUS), ("src/handlers.ts", HANDLER)],
            query: "route onSave", owner: "route", path: "src/bus.ts",
            column: 4, form: "computed-call", key: None,
        },
        Case {
            files: &[("src/bus.ts", BUS)],
            query: "route processPayment", owner: "route", path: "src/bus.ts",
            column: 4, form: "computed-call", key: None,
        },
        Case {
            files: &[("src/service.py", SERVICE)],
            query: "process handle_save", owner: "process", path: "src/service.py",
            column: 8, form: "getattr-assign", key: Some(("handle_", "literal prefix", "handle_save")),
        },
    ];
    for case in cases {
        let d = tempdir()?;
        let root = d.path().canonicalize()?.join("repo");
        let foreign = d.path().canonicalize()?.join("foreign");
        fs::create_dir_all(root.join("src"))?;
        fs::create_dir_all(foreign.join("src"))?;
        for (path, body) in case.files {
            fs::write(root.join(path), body)?;
            fs::write(foreign.join(path), body)?;
        }
        fs::write(root.join("private.yml"), "password: P208_PROTECTED\n")?;
        let owner_path = root.join(case.path);
        let mtime = owner_path.metadata()?.modified()?;
        let source = fs::read_to_string(&owner_path)?;

        let db = d.path().join("graph.sqlite");
        let mut writer = Store::open(&db)?;
        let opts = cg_indexer::IndexOptions { store_source: false, ..Default::default() };
        cg_indexer::index_held(&mut writer, &root, File::open(&root)?, "fresh", &opts)?;
        cg_indexer::index_held(&mut writer, &foreign, File::open(&foreign)?, "other", &opts)?;
        let baseline = writer.snapshot("fresh")?.unwrap();
        assert!(baseline.files.iter().all(|f| f.source.is_none()));
        drop(writer);

        let default = Session::start(freshness_handler(&db, &root, false, false)?).await;
        let s = Session::start(verified_source_handler(&db, &root, false)?).await;
        let m = Session::start(verified_source_handler(&db, &root, true)?).await;
        let args = json!({"query":case.query});
        let ordinary_text = freshness_text(default.peer(), "spannercg_explore", args.clone()).await?;
        let ordinary: Value = serde_json::from_str(&ordinary_text)?;
        assert!(ordinary.get("dynamicSites").is_none());
        assert_eq!(ordinary["sourceBytes"], 0);
        let reply: Value = serde_json::from_str(&freshness_text(s.peer(), "spannercg_explore", args.clone()).await?)?;
        assert_eq!(reply["revision"], ordinary["revision"]);
        assert_eq!(reply["edges"], ordinary["edges"]);
        let sites = reply["dynamicSites"].as_array().expect("verified dynamic syntax site");
        assert_eq!(sites.len(), 1, "{}", case.query);
        let site = &sites[0];
        let owner = reply["nodes"].as_array().unwrap().iter().find(|n| n["id"] == site["ownerId"]).unwrap();
        assert_eq!(owner["name"], case.owner);
        assert_eq!(owner["code"]["origin"], "verifiedCheckout");
        assert_eq!(owner["code"]["checkoutEvidence"], "matched");
        assert_eq!(owner["code"]["byteTruncated"], false);
        assert_eq!(site["filePath"], case.path);
        assert_eq!(site["line"], 6);
        assert_eq!(site["column"], case.column);
        assert_eq!(site["form"], case.form);
        assert_eq!(site["evidence"], "source syntax only; not a call edge");
        assert_eq!(site["sourceOrigin"], "verifiedCheckout");
        assert_eq!(site["checkoutEvidence"], "matched");
        assert_eq!(site["revision"], reply["revision"]);
        if let Some((key, basis, peer)) = case.key {
            assert_eq!(site["key"], key);
            assert_eq!(site["keyBasis"], basis);
            let labels = site["lexicalSuggestions"].as_array().unwrap();
            assert_eq!(labels.len(), 1);
            assert_eq!(labels[0]["name"], peer);
            assert_eq!(labels[0]["basis"], "named in query; lexical match only");
        } else {
            assert!(site.get("key").is_none());
            assert!(site.get("lexicalSuggestions").is_none());
        }
        assert!(serde_json::to_vec(&reply)?.len() <= reply["outputByteBudget"].as_u64().unwrap() as usize);
        let md = freshness_text(m.peer(), "spannercg_explore", args.clone()).await?;
        assert!(md.contains("Dynamic boundaries (verified checkout syntax at indexed digest; not resolved targets)"));
        assert!(md.contains(&format!("{}:6:{}", case.path, case.column)));
        assert!(md.contains("Named lexical match") == case.key.is_some());
        assert!(!md.contains("P208_PROTECTED"));
        let foreign_reply: Value = serde_json::from_str(&freshness_text(s.peer(), "spannercg_explore",
            json!({"repo":"other","query":case.query})).await?)?;
        assert!(foreign_reply.get("dynamicSites").is_none());
        assert!(foreign_reply.get("verifiedCheckoutSource").is_none());
        let protected = freshness_text(s.peer(), "spannercg_node", json!({"file":"private.yml"})).await?;
        assert!(!protected.contains("P208_PROTECTED"));

        // Changed content with the same size and timestamp must not expose
        // either the old or the new dynamic key from an unverified owner.
        let changed = if case.path.ends_with(".py") {
            source.replacen("return payload", "return payloaD", 1)
        } else {
            source.replacen("unknown", "Unknown", 1)
        };
        assert_ne!(changed, source);
        assert_eq!(changed.len(), source.len());
        fs::write(&owner_path, changed)?;
        File::options().write(true).open(&owner_path)?.set_times(FileTimes::new().set_modified(mtime))?;
        let drift: Value = serde_json::from_str(&freshness_text(s.peer(), "spannercg_explore", args.clone()).await?)?;
        assert!(drift.get("dynamicSites").is_none());
        let drift_md = freshness_text(m.peer(), "spannercg_explore", args.clone()).await?;
        assert!(!drift_md.contains("Dynamic boundaries"));
        fs::write(&owner_path, &source)?;
        let restored: Value = serde_json::from_str(&freshness_text(s.peer(), "spannercg_explore", args.clone()).await?)?;
        assert_eq!(restored, reply);
        assert_eq!(freshness_text(default.peer(), "spannercg_explore", args).await?, ordinary_text);
        let reader = Store::open_read_only(&db)?;
        assert_eq!(reader.snapshot("fresh")?.unwrap(), baseline);
        s.finish().await;
        m.finish().await;
        default.finish().await;
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn local_verified_dynamic_syntax_withholds_clipped_owner_even_when_site_is_visible() -> Result<()> {
    use std::fs::File;
    let d = tempdir()?;
    let root = d.path().canonicalize()?.join("repo");
    fs::create_dir(&root)?;
    let source = format!(
        "export function routeClipped(table: Record<string, (p: unknown) => void>, payload: unknown) {{\n    table['save'](payload);\n    /* {} */\n}}\nexport function onSave(payload: unknown) {{ return payload; }}\n",
        "x".repeat(3600)
    );
    fs::write(root.join("long.ts"), source)?;
    let db = d.path().join("graph.sqlite");
    let mut writer = Store::open(&db)?;
    let opts = cg_indexer::IndexOptions { store_source: false, ..Default::default() };
    cg_indexer::index_held(&mut writer, &root, File::open(&root)?, "fresh", &opts)?;
    drop(writer);
    let s = Session::start(verified_source_handler(&db, &root, false)?).await;
    let reply: Value = serde_json::from_str(&freshness_text(s.peer(), "spannercg_explore",
        json!({"query":"routeClipped onSave"})).await?)?;
    let owner = reply["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "routeClipped").unwrap();
    assert_eq!(owner["code"]["origin"], "verifiedCheckout");
    assert_eq!(owner["code"]["byteTruncated"], true);
    assert!(owner["code"]["text"].as_str().unwrap().contains("table['save']"));
    assert!(reply.get("dynamicSites").is_none());
    s.finish().await;
    Ok(())
}
