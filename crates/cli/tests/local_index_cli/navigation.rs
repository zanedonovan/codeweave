//! Ordinary local navigation transport compared to the existing SDK.
//! The normal positive project uses exact upstream indexed-source fixture bytes.
//! Hostile/cyclic/SCIP boundary rows below are explicitly authored controls.
use super::*;
use cg_core::{Edge, LocalGraph, Reference};
use std::collections::BTreeSet;
mod inspection_fixture {
    include!("inspection_fixture.rs");
}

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

fn put_navigation(root: &Path) -> Result<()> {
    fs::create_dir_all(root.join("src"))?;
    for (name, data) in NAV_SOURCE {
        fs::write(root.join("src").join(name), data)?;
    }
    Ok(())
}

struct NavFixture {
    dir: TempDir,
    root: PathBuf,
    db: PathBuf,
}

impl NavFixture {
    fn new(peer: bool, retain: bool) -> Result<Self> {
        let dir = tempdir()?;
        let root = dir.path().join("primary");
        put_navigation(&root)?;
        // Real valid default decoy, but publication uses the explicit archive.
        let db = dir.path().join(".spannercg/index.sqlite3");
        assert_eq!(
            index(dir.path(), &db, "r", &root, "index", retain)?["files"],
            4
        );
        if peer {
            let other = dir.path().join("peer");
            put_navigation(&other)?;
            fs::write(
                other.join("src/peer.ts"),
                format!(
                    "export function peerOnly(): void {{ /* {RETAINED} */ }}\nexport function formatValue(): number {{ return 99; }}\n"
                ),
            )?;
            assert_eq!(
                index(dir.path(), &db, "peer", &other, "index", true)?["files"],
                5
            );
        }
        Ok(Self { dir, root, db })
    }

    fn cwd(&self) -> &Path {
        self.dir.path()
    }

    fn ask(&self, repo: &str, rev: Option<&str>, q: &Value) -> Result<Value> {
        nav(self.cwd(), &self.db, repo, rev, q)
    }

    fn reject(&self, repo: &str, rev: Option<&str>, bytes: &[u8]) -> Result<()> {
        refuse(nav_output(self.cwd(), &self.db, repo, rev, bytes)?);
        Ok(())
    }
}

fn nav_output(
    cwd: &Path,
    db: &Path,
    repo: &str,
    rev: Option<&str>,
    bytes: &[u8],
) -> Result<Output> {
    let mut cmd = selected(cwd, db, repo);
    cmd.arg("navigate-index");
    if let Some(rev) = rev {
        cmd.args(["--revision", rev]);
    }
    stdin(cmd, bytes)
}

fn nav(cwd: &Path, db: &Path, repo: &str, rev: Option<&str>, q: &Value) -> Result<Value> {
    compact(nav_output(cwd, db, repo, rev, &serde_json::to_vec(q)?)?)
}

fn oracle(graph: &LocalGraph, q: &Value) -> Result<Value> {
    // Construct the exact SDK arguments independently of the CLI transport.
    let mut args = q.as_object().expect("authored request object").clone();
    let op = args.remove("operation").expect("authored operation");
    graph.navigate(op.as_str().expect("operation string"), &Value::Object(args))
}

fn has_node(response: &Value, id: &str) -> bool {
    response["result"]["nodes"]
        .as_array()
        .expect("walk nodes")
        .iter()
        .any(|n| n["id"] == id)
}

fn names(response: &Value) -> BTreeSet<&str> {
    response["result"]["nodes"]
        .as_array()
        .expect("walk nodes")
        .iter()
        .map(|n| n["name"].as_str().expect("name string"))
        .collect()
}

fn equal_navigation(f: &NavFixture, g: &LocalGraph, query: &Value) -> Result<Value> {
    let expected = oracle(g, query)?;
    let actual = f.ask(&g.repo, Some(&g.revision), query)?;
    assert_eq!(actual, expected, "exact SDK navigation: {query}");
    assert_eq!(actual["repo"], g.repo);
    assert_eq!(actual["revision"], g.revision);
    assert_eq!(actual["partial"], g.partial());
    Ok(actual)
}

#[test]
fn local_navigation_cli_interface_family_matches_exact_sdk() -> Result<()> {
    let f=NavFixture::new(false,false)?;
    fs::write(f.root.join("src/family.ts"),"export interface Port { serve(): void; }\nexport class App implements Port { serve() {} }\n")?;
    fs::write(f.root.join("src/cross-family.ts"),"import { Port as Alias } from './family';\nexport class Cross implements Alias { serve() {} }\n")?;
    index(f.cwd(),&f.db,"r",&f.root,"index",false)?;
    let store=Store::open_read_only(&f.db)?;
    let snapshot=store.snapshot("r")?.unwrap();
    let signature=snapshot.files.iter().filter(|f|f.path=="src/family.ts").flat_map(|f|&f.nodes)
        .find(|n|n.is_ts_interface_signature()).unwrap();
    let expected=store.read_view()?.navigate_local("r","interfaceFamily",&json!({"id":signature.id}))?;
    let request=json!({"operation":"interfaceFamily","id":signature.id});
    assert_eq!(f.ask("r",Some(&snapshot.revision),&request)?,expected);
    assert_eq!(expected["result"]["declaredClassCount"],1);
    assert_eq!(expected["result"]["uniqueIndexedDirectMethodCount"],1);
    assert_eq!(expected["result"]["omittedCrossFileSources"],1);
    let expanded=store.read_view()?.navigate_local("r","interfaceFamily",&json!({"id":signature.id,"includeDirectNamedEsm":true}))?;
    let expanded_request=json!({"operation":"interfaceFamily","id":signature.id,"includeDirectNamedEsm":true});
    assert_eq!(expanded["result"]["declaredClassCount"],2);
    assert_eq!(f.ask("r",Some(&snapshot.revision),&expanded_request)?,expanded);
    f.reject("r",Some("stale"),&serde_json::to_vec(&expanded_request)?)?;
    let invalid=json!({"operation":"interfaceFamily","id":signature.id,"includeDirectNamedEsm":"true"});
    f.reject("r",Some(&snapshot.revision),&serde_json::to_vec(&invalid)?)?;
    assert_eq!(store.snapshot("r")?.unwrap(),snapshot);
    Ok(())
}

#[test]
fn local_navigation_cli_matches_sdk_on_real_graph_and_foreign_ids() -> Result<()> {
    let f = NavFixture::new(true, false)?;
    let before = archive_bytes(&f.db)?;
    let store = Store::open_read_only(&f.db)?;
    let primary = store.snapshot("r")?.expect("published primary");
    let peer = store.snapshot("peer")?.expect("published peer");
    let main = id(&primary, "main");
    let consumer = id(&primary, "processValue");
    let target = id(&primary, "formatValue");
    let base = id(&primary, "BaseClass");
    let derived = id(&primary, "DerivedClass");
    let printable = id(&primary, "Printable");
    let disconnected = id(&primary, "unusedHelper");
    let foreign = id(&peer, "peerOnly");
    let [same_name]: [&Node; 1] = peer
        .files
        .iter()
        .filter(|f| f.path == "src/peer.ts")
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name == "formatValue")
        .collect::<Vec<_>>()
        .try_into()
        .expect("one peer-only same-name decoy");
    assert_ne!(same_name.id, target);
    let view = store.read_view()?;
    let graph = view.local_graph("r")?;
    let peer_graph = view.local_graph("peer")?;
    assert!(graph.node(&foreign).is_none());
    assert!(graph.node(&same_name.id).is_none());
    assert_eq!(
        peer_graph.node(&target).expect("same exact source ID").name,
        "formatValue"
    );
    assert_eq!(
        peer_graph.node(&same_name.id).expect("decoy").name,
        "formatValue"
    );

    // Nonvacuous historic real call: processValue -> formatValue. This
    // distinguishes incoming/outgoing, not traversal of an isolated node.
    assert!(graph
        .outgoing(&consumer)
        .any(|e| e.target == target && e.kind == "calls"));
    let incoming = json!({"operation":"bfs","id":target,"options":{
        "direction":"incoming","maxDepth":1,"edgeKinds":["calls"]
    }});
    let outgoing = json!({"operation":"bfs","id":target,"options":{
        "direction":"outgoing","maxDepth":1,"edgeKinds":["calls"]
    }});
    let expected_in = oracle(&graph, &incoming)?;
    let expected_out = oracle(&graph, &outgoing)?;
    assert!(has_node(&expected_in, &consumer) && !has_node(&expected_out, &consumer));
    let actual_in = f.ask("r", Some(&graph.revision), &incoming)?;
    assert!(
        has_node(&actual_in, &consumer),
        "incoming navigation lost actual source caller"
    );
    assert_eq!(actual_in, expected_in);
    assert_eq!(equal_navigation(&f, &graph, &outgoing)?, expected_out);

    for op in ["bfs", "dfs"] {
        for direction in ["outgoing", "incoming", "both"] {
            equal_navigation(
                &f,
                &graph,
                &json!({"operation":op,"id":consumer,
                "options":{"direction":direction,"maxDepth":2,"limit":32,
                    "edgeKinds":["calls"],"nodeKinds":["function"]}}),
            )?;
        }
        let hidden = equal_navigation(
            &f,
            &graph,
            &json!({"operation":op,"id":consumer,
            "options":{"includeStart":false,"maxDepth":1,"edgeKinds":["calls"]}}),
        )?;
        assert!(!has_node(&hidden, &consumer));
        assert!(has_node(&hidden, &target));
        let limited = equal_navigation(
            &f,
            &graph,
            &json!({"operation":op,"id":consumer,
            "options":{"limit":1,"maxDepth":1,"edgeKinds":["calls"]}}),
        )?;
        assert_eq!(limited["result"]["truncated"], true);
        let depth_zero = equal_navigation(
            &f,
            &graph,
            &json!({"operation":op,"id":main,
            "options":{"maxDepth":0}}),
        )?;
        assert_eq!(depth_zero["result"]["nodes"].as_array().unwrap().len(), 1);
    }
    equal_navigation(&f, &graph, &json!({"operation":"bfs","id":main}))?;
    let path = equal_navigation(
        &f,
        &graph,
        &json!({"operation":"path","id":consumer,"to":target,"edgeKinds":["calls"]}),
    )?;
    assert_eq!(path["result"].as_array().unwrap().len(), 2);
    assert_eq!(path["result"][0]["node"]["id"], consumer);
    assert!(path["result"][0]["edge"].is_null());
    assert_eq!(path["result"][1]["node"]["id"], target);
    assert_eq!(path["result"][1]["edge"]["kind"], "calls");
    for q in [
        json!({"operation":"path","id":target,"to":consumer}),
        json!({"operation":"path","id":consumer,"to":target,"edgeKinds":["extends"]}),
        json!({"operation":"path","id":consumer,"to":disconnected,"edgeKinds":["calls"]}),
    ] {
        assert!(equal_navigation(&f, &graph, &q)?["result"].is_null());
    }
    let h = equal_navigation(&f, &graph, &json!({"operation":"hierarchy","id":derived}))?;
    assert_eq!(
        names(&h),
        BTreeSet::from(["BaseClass", "DerivedClass", "Printable"])
    );
    assert!(has_node(&h, &base) && has_node(&h, &printable));
    let calls = equal_navigation(&f, &graph, &json!({"operation":"callGraph","id":consumer}))?;
    assert!(has_node(&calls, &target));
    equal_navigation(
        &f,
        &graph,
        &json!({"operation":"callGraph","id":consumer,"depth":0}),
    )?;
    let uses = equal_navigation(&f, &graph, &json!({"operation":"usages","id":target}))?;
    assert!(uses["result"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["node"]["id"] == consumer && r["edge"]["kind"] == "calls"));

    for missing in [foreign.as_str(), same_name.id.as_str(), "absent-id"] {
        for op in ["bfs", "dfs", "hierarchy", "callGraph", "usages"] {
            let actual = equal_navigation(&f, &graph, &json!({"operation":op,"id":missing}))?;
            if op == "usages" {
                assert_eq!(actual["result"]["rows"], json!([]));
            } else {
                assert_eq!(actual["result"]["nodes"], json!([]));
                assert_eq!(actual["result"]["roots"], json!([]));
            }
        }
        let actual = equal_navigation(
            &f,
            &graph,
            &json!({"operation":"path","id":missing,"to":target}),
        )?;
        assert!(actual["result"].is_null());
    }
    let actual = equal_navigation(
        &f,
        &peer_graph,
        &json!({"operation":"bfs","id":same_name.id,"options":{"maxDepth":0}}),
    )?;
    assert!(has_node(&actual, &same_name.id) && !has_node(&actual, &target));
    assert_eq!(f.inspect_retention("r", "src/base.ts")?, false);
    assert_eq!(f.inspect_retention("peer", "src/peer.ts")?, true);
    drop(view);
    drop(store);
    assert_archive_unchanged(&f.db, before)?;
    Ok(())
}

impl NavFixture {
    fn inspect_retention(&self, repo: &str, path: &str) -> Result<bool> {
        Ok(inspect(
            self.cwd(),
            &self.db,
            repo,
            None,
            &json!({"operation":"files","paths":[path]}),
        )?["files"][0]["sourceRetained"]
            .as_bool()
            .expect("published file retention flag"))
    }
}

#[test]
fn local_navigation_refuses_stale_and_nonexplicit_authority() -> Result<()> {
    let f = NavFixture::new(false, false)?;
    let authority_before = archive_bytes(&f.db)?;
    let store = Store::open_read_only(&f.db)?;
    let snap = store.snapshot("r")?.expect("published graph");
    let root = id(&snap, "main");
    let view = store.read_view()?;
    let graph = view.local_graph("r")?;
    let q = json!({"operation":"bfs","id":root,"options":{"maxDepth":0}});
    let bytes = serde_json::to_vec(&q)?;
    let expected = oracle(&graph, &q)?;
    assert!(has_node(&expected, &root));
    assert_eq!(f.ask("r", Some(&graph.revision), &q)?, expected);
    // Exact wrong revision on the otherwise valid published graph/ID.
    f.reject("r", Some("not-the-current-revision"), &bytes)?;
    f.reject("unknown", None, &bytes)?;
    let mut missing_db = command(f.cwd());
    missing_db.args(["--repo", "r", "navigate-index"]);
    refuse(stdin(missing_db, &bytes)?);
    let mut missing_repo = command(f.cwd());
    missing_repo.arg("--db").arg(&f.db).arg("navigate-index");
    refuse(stdin(missing_repo, &bytes)?);
    let mut env = command(f.cwd());
    env.env("SPANNERCG_DB", &f.db)
        .env("SPANNERCG_REPO", "r")
        .arg("navigate-index");
    assert_eq!(compact(stdin(env, &bytes)?)?, expected);
    drop(view);
    drop(store);
    assert_archive_unchanged(&f.db, authority_before)?;

    // Check unpublished and invalid storage on their own exact scope.
    ok(selected(f.cwd(), &f.db, "r")
        .args(["setup", "--create-repo", "empty"])
        .output()?)?;
    let before = archive_bytes(&f.db)?;
    f.reject("empty", None, &bytes)?;
    let missing = f.cwd().join("missing.sqlite");
    let blank = f.cwd().join("empty.sqlite");
    let invalid = f.cwd().join("invalid.sqlite");
    fs::write(&blank, [])?;
    fs::write(&invalid, b"not a SQLite archive")?;
    for db in [
        missing.as_path(),
        blank.as_path(),
        invalid.as_path(),
        f.cwd(),
        Path::new(":memory:"),
    ] {
        refuse(nav_output(f.cwd(), db, "r", None, &bytes)?);
    }
    assert!(!missing.exists());
    for suffix in ["-wal", "-shm", ".writer.lock", "-journal"] {
        assert!(!sidecar(&missing, suffix).exists());
    }
    assert_eq!(fs::metadata(&blank)?.len(), 0);
    assert_eq!(fs::read(&invalid)?, b"not a SQLite archive");
    assert_archive_unchanged(&f.db, before)?;
    Ok(())
}

#[test]
fn local_navigation_rejects_nested_wire_shapes_and_bounds() -> Result<()> {
    let f = NavFixture::new(false, false)?;
    let before = archive_bytes(&f.db)?;
    let store = Store::open_read_only(&f.db)?;
    let snap = store.snapshot("r")?.expect("published graph");
    let root = id(&snap, "main");
    let view = store.read_view()?;
    let graph = view.local_graph("r")?;
    let valid = json!({"operation":"bfs","id":root});
    equal_navigation(&f, &graph, &valid)?;
    // The positional representation would deserialize the SDK options
    // struct by field order. The CLI must reject any non-object options.
    let positional = json!({"operation":"bfs","id":root,
        "options":[64,1000,true,"outgoing",[],[]]});
    let positional_bytes = serde_json::to_vec(&positional)?;
    let direct = oracle(&graph, &positional)?;
    assert_eq!(direct, oracle(&graph, &valid)?);
    f.reject("r", None, &positional_bytes)?;

    for bytes in [
        b"".as_slice(), b"\xff", b"{", b"[]", b"null",
        br#"{"operation":"bfs","operation":"dfs","id":"n"}"#,
        br#"{"operation":"bfs","oper\u0061tion":"bfs","id":"n"}"#,
        br#"{"operation":"usages","id":"n","\u0069d":"m"}"#,
        br#"{"operation":"bfs","id":"n","options":{"maxDepth":1,"max\u0044epth":2}}"#,
        br#"{"operation":"bfs","id":"n","options":{"direction":"outgoing","direction":"incoming"}}"#,
        br#"{"operation":"bfs","id":"n","options":{"unknown":true}}"#,
        br#"{"operation":"dfs","id":"n","options":[]}"#,
        br#"{"operation":"bfs","id":"n","options":null}"#,
        br#"{"operation":"path","id":"n","to":"m","edgeKinds":null}"#,
        br#"{"operation":"hierarchy","id":"n","options":{}}"#,
        br#"{"operation":"callGraph","id":"n","depth":null}"#,
        br#"{"operation":"unsupportedGraphOperation","id":"n"}"#,
        br#"{"operation":"usages","id":"n","includeCode":true}"#,
        br#"{"operation":"bfs","id":"n"} {"operation":"bfs","id":"n"}"#,
    ] {
        f.reject("r", None, bytes)?;
    }
    for q in [
        json!({"operation":"callGraph","id":"absent","depth":4097}),
        json!({"operation":"bfs","id":"absent","options":{"limit":4097}}),
        json!({"operation":"dfs","id":"absent","options":{"maxDepth":4097}}),
        json!({"operation":"bfs","id":"absent","options":{"direction":"reverse"}}),
        json!({"operation":"bfs","id":"absent","options":{"nodeKinds":[""]}}),
        json!({"operation":"path","id":"absent","to":"missing","edgeKinds":vec!["calls";65]}),
        json!({"operation":"path","id":"absent","to":"missing","edgeKinds":["x".repeat(129)]}),
        json!({"operation":"path","id":"absent","to":123}),
        json!({"operation":"bfs","id":"x".repeat(4097)}),
        json!({"operation":"bfs","id":" "}),
        json!({"operation":"bfs","id":"bad\nID"}),
    ] {
        f.reject("r", None, &serde_json::to_vec(&q)?)?;
    }
    equal_navigation(
        &f,
        &graph,
        &json!({"operation":"callGraph","id":"absent","depth":4096}),
    )?;
    let mut encoded = serde_json::to_vec(&valid)?;
    encoded.resize(2 * 1024 * 1024, b' ');
    assert_eq!(
        compact(nav_output(f.cwd(), &f.db, "r", None, &encoded)?)?,
        oracle(&graph, &valid)?
    );
    encoded.push(b' ');
    f.reject("r", None, &encoded)?;
    drop(view);
    drop(store);
    assert_archive_unchanged(&f.db, before)?;
    Ok(())
}

#[test]
fn local_navigation_retained_moved_source_and_pinned_publication() -> Result<()> {
    let f = NavFixture::new(false, false)?;
    let extra = f.root.join("src/extra.ts");
    let original = format!("export function extra(): string {{ return '{RETAINED}'; }}\n");
    fs::write(&extra, &original)?;
    index(f.cwd(), &f.db, "r", &f.root, "sync", true)?;
    assert!(f.inspect_retention("r", "src/extra.ts")?);
    let reader = Store::open_read_only(&f.db)?;
    let snapshot = reader.snapshot("r")?.expect("published retained graph");
    let root = id(&snapshot, "extra");
    let pinned = reader.read_view()?;
    let prior = pinned.local_graph("r")?;
    let revision = prior.revision.clone();
    let q = json!({"operation":"bfs","id":root,"options":{"maxDepth":0}});
    let old = oracle(&prior, &q)?;
    assert!(has_node(&old, &root));
    assert_eq!(f.ask("r", Some(&revision), &q)?, old);
    let moved = f.root.with_file_name("moved");
    // Stat-only observation while the pinned SQLite reader owns locks.
    let bytes = fs::metadata(&f.db)?.len();
    fs::rename(&f.root, &moved)?;
    fs::write(
        moved.join("src/extra.ts"),
        format!("export function liveOnly(): string {{ return '{LIVE}'; }}\n"),
    )?;
    assert_eq!(f.ask("r", Some(&revision), &q)?, old);
    assert_eq!(fs::metadata(&f.db)?.len(), bytes);
    fs::rename(&moved, &f.root)?;
    fs::remove_file(&extra)?;
    assert_eq!(
        index(f.cwd(), &f.db, "r", &f.root, "sync", false)?["deleted"],
        1
    );
    let new = f.ask("r", None, &q)?;
    assert_eq!(new["result"]["nodes"], json!([]));
    assert_ne!(new["revision"], revision);
    f.reject("r", Some(&revision), &serde_json::to_vec(&q)?)?;
    assert_eq!(oracle(&pinned.local_graph("r")?, &q)?, old);
    let fresh = f.cwd().join("fresh.sqlite");
    index(f.cwd(), &fresh, "r", &f.root, "index", false)?;
    assert_eq!(nav(f.cwd(), &fresh, "r", None, &q)?, new);
    fs::write(&extra, &original)?;
    index(f.cwd(), &f.db, "r", &f.root, "sync", false)?;
    let restored = f.ask("r", None, &q)?;
    assert_eq!(restored["result"], old["result"]);
    assert!(!f.inspect_retention("r", "src/extra.ts")?);
    index(f.cwd(), &fresh, "r", &f.root, "sync", false)?;
    assert_eq!(nav(f.cwd(), &fresh, "r", None, &q)?, restored);
    assert_eq!(oracle(&pinned.local_graph("r")?, &q)?, old);
    Ok(())
}

// Authored stored evidence controls only. Do not equate any of these rows
// with source extraction, runtime reachability, or real producer output.
const FACTS: &str = "src/facts.ts";
const SYMBOL: &str = "scip-ts npm sample 1.0.0 Target#";

fn authored_node(id: &str) -> Node {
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

fn authored_edge(from: &str, to: &str, kind: &str, line: u32) -> Edge {
    Edge {
        source: from.into(),
        target: to.into(),
        kind: kind.into(),
        line: Some(line),
        column: Some(0),
        provenance: "tree-sitter".into(),
        ..Default::default()
    }
}

fn authored_snapshot(
    repo: &str,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    refs: Vec<Reference>,
) -> Snapshot {
    Snapshot {
        repo: repo.into(),
        revision: "authored-nav".into(),
        files: vec![GraphFile {
            path: FACTS.into(),
            language: "typescript".into(),
            content_hash: "a".repeat(64),
            nodes,
            edges,
            references: refs,
            ..Default::default()
        }],
    }
}

fn authored_equal(cwd: &Path, db: &Path, graph: &LocalGraph, q: &Value) -> Result<Value> {
    let expected = oracle(graph, q)?;
    let actual = nav(cwd, db, &graph.repo, Some(&graph.revision), q)?;
    // Avoid dumping a huge private response on the budget control.
    assert!(actual == expected, "authored CLI/SDK mismatch: {q}");
    Ok(actual)
}

#[test]
fn local_navigation_partial_parallel_truncated_and_scip_ambiguity() -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("authored.sqlite");
    let mut writer = Store::open(&db)?;
    let mut dense = authored_snapshot(
        "dense",
        vec![authored_node("A"), authored_node("B")],
        (1..=2050)
            .map(|line| authored_edge("A", "B", "calls", line))
            .collect(),
        vec![],
    );
    dense.files[0]
        .diagnostics
        .push(json!({"code":"parse_recovery","partial":true,"secret":RETAINED}).to_string());
    writer.replace(&dense)?;

    let mut other = authored_edge("R", "C", "function_ref", 8);
    other.provenance = "unverified-publisher".into();
    let mut possible = authored_edge("C", "D", "calls", 9);
    possible.provenance = "heuristic".into();
    possible.metadata = json!({"dispatch":"possible-virtual","runtimeVerified":false});
    let cycle = authored_snapshot(
        "cycle",
        ["R", "A", "B", "C", "D"]
            .into_iter()
            .map(authored_node)
            .collect(),
        vec![
            authored_edge("R", "A", "calls", 1),
            authored_edge("A", "B", "calls", 2),
            authored_edge("B", "C", "calls", 3),
            authored_edge("R", "C", "calls", 4),
            authored_edge("C", "D", "calls", 5),
            authored_edge("D", "R", "calls", 6),
            other,
            possible,
        ],
        vec![],
    );
    writer.replace(&cycle)?;

    let mut target = authored_node("T");
    target.scip_symbol = Some(SYMBOL.into());
    let app = authored_snapshot(
        "scip",
        vec![authored_node("caller"), target],
        vec![],
        vec![Reference {
            from_node_id: "caller".into(),
            reference_kind: "calls".into(),
            scip_symbol: Some(SYMBOL.into()),
            line: 11,
            column: 3,
            ..Default::default()
        }],
    );
    writer.replace(&app)?;
    drop(writer);

    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    let graph = view.local_graph("dense")?;
    let metrics = json!({"operation":"metrics","id":"A"});
    let inspected = nav(d.path(), &db, "dense", Some(&graph.revision), &metrics)?;
    assert_eq!(inspected, inspection_fixture::expected(&graph, &metrics)?);
    assert_eq!(inspected["partial"], true);
    assert_eq!(inspected["result"]["partial"], true);
    assert_eq!(inspected["result"]["callCount"], 2050);
    let q = json!({"operation":"bfs","id":"A","options":{"maxDepth":1,"edgeKinds":["calls"]}});
    let dense_result = authored_equal(d.path(), &db, &graph, &q)?;
    assert_eq!(dense_result["partial"], true);
    assert_eq!(dense_result["result"]["truncated"], true);
    let edges = dense_result["result"]["edges"].as_array().unwrap();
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
    let small = authored_equal(
        d.path(),
        &db,
        &graph,
        &json!({"operation":"bfs","id":"A","options":{"maxDepth":0}}),
    )?;
    assert_eq!(small["partial"], true);
    assert_eq!(small["result"]["truncated"], false);

    let graph = view.local_graph("cycle")?;
    let dfs = authored_equal(
        d.path(),
        &db,
        &graph,
        &json!({"operation":"dfs","id":"R","options":{"maxDepth":3,"edgeKinds":["calls"]}}),
    )?;
    // DFS first reaches C via the longer route, then must reopen the
    // shorter R -> C route to reach D before maxDepth.
    assert!(has_node(&dfs, "D"));
    let normalized = authored_equal(
        d.path(),
        &db,
        &graph,
        &json!({"operation":"bfs","id":"R","options":{"maxDepth":2}}),
    )?;
    let edges = normalized["result"]["edges"].as_array().unwrap();
    assert!(edges
        .iter()
        .any(|e| e["kind"] == "references" && e["provenance"] == "other" && e["line"] == 8));
    assert!(edges.iter().any(|e| e["semantics"] == "possible-virtual"
        && e["provenance"] == "heuristic"
        && e["line"] == 9));

    let graph = view.local_graph("scip")?;
    let q = json!({"operation":"usages","id":"T"});
    let unique = authored_equal(d.path(), &db, &graph, &q)?;
    let rows = unique["result"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["node"]["id"], "caller");
    assert_eq!(rows[0]["edge"]["provenance"], "scip");
    assert_eq!(rows[0]["edge"]["line"], 11);
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;

    // Same exact FULL key in a separate repository suppresses the local
    // effective SCIP relationship; no foreign target can enter the answer.
    let mut foreign = authored_node("foreign");
    foreign.scip_symbol = Some(SYMBOL.into());
    let mut writer = Store::open(&db)?;
    writer.replace(&authored_snapshot("peer", vec![foreign], vec![], vec![]))?;
    drop(writer);
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    let graph = view.local_graph("scip")?;
    assert!(graph.node("T").is_some() && graph.node("foreign").is_none());
    let ambiguous = authored_equal(d.path(), &db, &graph, &q)?;
    assert_eq!(ambiguous["result"]["rows"], json!([]));
    let foreign = authored_equal(
        d.path(),
        &db,
        &graph,
        &json!({"operation":"bfs","id":"foreign"}),
    )?;
    assert_eq!(foreign["result"]["nodes"], json!([]));
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;
    Ok(())
}

#[test]
fn local_navigation_enforces_sdk_load_reply_and_legacy_guards() -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("budget.sqlite");
    let mut writer = Store::open(&db)?;
    let mut long = authored_node("large");
    long.name = "\u{1}".repeat(90_000);
    writer.replace(&authored_snapshot("large", vec![long], vec![], vec![]))?;
    // File count just beyond the existing loader limit, with tiny empty
    // authored file facts so no source/provider or large output is needed.
    writer.replace(&Snapshot {
        repo: "many".into(),
        revision: "authored-nav".into(),
        files: (0..16_385)
            .map(|i| GraphFile {
                path: format!("f{i:05}.ts"),
                language: "typescript".into(),
                content_hash: "a".repeat(64),
                ..Default::default()
            })
            .collect(),
    })?;
    drop(writer);
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    let graph = view.local_graph("large")?;
    assert_eq!(
        graph.node("large").expect("admitted large name").name.len(),
        90_000
    );
    let q = json!({"operation":"bfs","id":"large","options":{"maxDepth":0}});
    assert!(oracle(&graph, &q)
        .unwrap_err()
        .to_string()
        .contains("response exceeds byte budget"));
    let out = nav_output(d.path(), &db, "large", None, &serde_json::to_vec(&q)?)?;
    assert!(String::from_utf8_lossy(&out.stderr).contains("response exceeds byte budget"));
    refuse(out);
    let q = json!({"operation":"context","id":"large"});
    assert!(inspection_fixture::expected(&graph, &q)
        .unwrap_err()
        .to_string()
        .contains("response exceeds byte budget"));
    let out = nav_output(d.path(), &db, "large", None, &serde_json::to_vec(&q)?)?;
    assert!(String::from_utf8_lossy(&out.stderr).contains("response exceeds byte budget"));
    refuse(out);
    assert!(view
        .local_graph("many")
        .err()
        .expect("loader rejects actual excess files")
        .to_string()
        .contains("repository exceeds local graph read budget"));
    refuse(nav_output(
        d.path(),
        &db,
        "many",
        None,
        b"{\"operation\":\"bfs\",\"id\":\"absent\"}",
    )?);
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;

    // The existing database-wide configuration guard remains authoritative.
    let mut writer = Store::open(&db)?;
    writer.replace(&stored(
        "legacy",
        "legacy.yaml",
        "yaml",
        vec![row(7, RETAINED.into(), "constant", "legacy.yaml", "yaml")],
    ))?;
    drop(writer);
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    assert!(view
        .local_graph("large")
        .err()
        .expect("legacy guard")
        .to_string()
        .contains("withheld"));
    let out = nav_output(
        d.path(),
        &db,
        "large",
        None,
        b"{\"operation\":\"bfs\",\"id\":\"absent\"}",
    )?;
    assert!(String::from_utf8_lossy(&out.stderr).contains("withheld"));
    refuse(out);
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;
    Ok(())
}

#[test]
fn local_inspection_cli_matches_independent_sdk_and_refuses_inexact_authority() -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("inspect.sqlite");
    let primary = d.path().join("primary");
    let peer = d.path().join("peer");
    inspection_fixture::put(&primary, false)?;
    inspection_fixture::put(&peer, true)?;
    assert_eq!(
        index(d.path(), &db, "r", &primary, "index", false)?["files"],
        2
    );
    assert_eq!(
        index(d.path(), &db, "peer", &peer, "index", false)?["files"],
        1
    );
    let mut writer = Store::open(&db)?;
    writer.replace(&inspection_fixture::many_cycles())?;
    writer.create_repository("empty")?;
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
    let foreign = inspection_fixture::id(&peer_graph, "PeerOnly", "class", "src/peer.ts");
    for q in &inspection_fixture::requests(&graph) {
        let output = nav_output(
            d.path(),
            &db,
            "r",
            Some(&graph.revision),
            &serde_json::to_vec(q)?,
        )?;
        assert!(output.stdout.len() <= 512 * 1024 + 1);
        inspection_fixture::check(&graph, q, &compact(output)?)?;
    }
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
        let out = nav_output(
            d.path(),
            &db,
            "r",
            Some(&graph.revision),
            &serde_json::to_vec(&q)?,
        )?;
        assert!(String::from_utf8_lossy(&out.stderr).contains(message));
        refuse(out);
    }
    for q in inspection_fixture::invalid() {
        refuse(nav_output(
            d.path(),
            &db,
            "r",
            Some(&graph.revision),
            &serde_json::to_vec(&q)?,
        )?);
    }
    for raw in [
        br#"{"operation":"dependencies","path":"src/a.ts","p\u0061th":"src/b.ts"}"#.as_slice(),
        br#"{"operation":"unreferenced","kinds":[],"kinds":["function"]}"#,
        br#"{"operation":"cycles","operation":"cycles"}"#,
    ] {
        refuse(nav_output(d.path(), &db, "r", Some(&graph.revision), raw)?);
    }
    refuse(nav_output(
        d.path(),
        &db,
        "r",
        Some("stale"),
        br#"{"operation":"cycles"}"#,
    )?);
    refuse(nav_output(
        d.path(),
        &db,
        "unknown",
        None,
        br#"{"operation":"cycles"}"#,
    )?);
    refuse(nav_output(
        d.path(),
        &db,
        "empty",
        None,
        br#"{"operation":"cycles"}"#,
    )?);
    let cycles = view.local_graph("many-cycles")?;
    let q = json!({"operation":"cycles"});
    let v = nav(d.path(), &db, "many-cycles", Some(&cycles.revision), &q)?;
    assert_eq!(v, inspection_fixture::expected(&cycles, &q)?);
    assert_eq!(v["result"]["truncated"], true);
    assert_eq!(v["result"]["cycles"].as_array().unwrap().len(), 128);
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;
    Ok(())
}
