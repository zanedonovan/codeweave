//! Ordinary CLI transport against direct production SDK reads of the same view.
//! Positive graph fixtures are normally indexed source, not seeded SQL rows.
use anyhow::Result;
use cg_core::{GraphFile, LocalIndexRequest, Node, ReadView, Snapshot, Store};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};
use tempfile::{tempdir, tempfile, TempDir};

// The retained three-file local source oracle, not the upstream test body.
const SOURCE: [(&str, &str); 3] = [
    ("base.ts", "export class BaseService {\n  start(): void {\n    this.configure();\n  }\n  configure(): void {}\n}\nexport interface Runner {\n  run(): void;\n}\n"),
    ("worker.ts", "import { BaseService, Runner } from './base';\n\nexport class WorkerService extends BaseService implements Runner {\n  run(): void {\n    this.start();\n    helper();\n  }\n}\n\nexport function helper(): number {\n  return 42;\n}\n"),
    ("main.ts", "import { WorkerService } from './worker';\n\nexport function main(): void {\n  const w = new WorkerService();\n  w.run();\n}\n"),
];
const RETAINED: &str = "P41_PRIVATE_RETAINED_TEXT";
const LIVE: &str = "P41_PRIVATE_LIVE_TEXT";

fn command(cwd: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_codeweave"));
    c.current_dir(cwd)
        .env_remove("SPANNERCG_DB")
        .env_remove("SPANNERCG_REPO")
        .env_remove("SPANNERCG_MCP_TOOLS")
        .env_remove("SPANNERCG_TOKEN_FILE");
    c
}
fn selected(cwd: &Path, db: &Path, repo: &str) -> Command {
    let mut c = command(cwd);
    c.arg("--db").arg(db).args(["--repo", repo]);
    c
}
fn stdin(mut c: Command, bytes: &[u8]) -> Result<Output> {
    // Use a private input handle so a pre-read refusal does not cause a
    // broken-pipe race in the test (including the >2 MiB input control).
    let mut input = tempfile()?;
    input.write_all(bytes)?;
    input.seek(SeekFrom::Start(0))?;
    Ok(c.stdin(Stdio::from(input)).output()?)
}
fn ok(o: Output) -> Result<Value> {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    Ok(serde_json::from_slice(&o.stdout)?)
}
fn compact(o: Output) -> Result<Value> {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(o.stdout.last(), Some(&b'\n'));
    let value: Value = serde_json::from_slice(&o.stdout)?;
    // Re-serialization may order object keys differently. Compactness is
    // determined by the single newline and absence of insignificant spaces.
    assert_eq!(o.stdout.iter().filter(|&&b| b == b'\n').count(), 1);
    assert_eq!(o.stdout.len(), serde_json::to_vec(&value)?.len() + 1);
    assert!(!String::from_utf8_lossy(&o.stdout).contains(RETAINED));
    assert!(!String::from_utf8_lossy(&o.stdout).contains(LIVE));
    Ok(value)
}
fn refuse(o: Output) {
    assert!(
        !o.status.success(),
        "unexpected success: {} stdout bytes",
        o.stdout.len()
    );
    assert!(
        o.stdout.is_empty(),
        "refused request emitted a partial reply"
    );
    assert!(!String::from_utf8_lossy(&o.stderr).contains(RETAINED));
    assert!(!String::from_utf8_lossy(&o.stderr).contains(LIVE));
}
fn inspect(cwd: &Path, db: &Path, repo: &str, rev: Option<&str>, req: &Value) -> Result<Value> {
    let mut c = selected(cwd, db, repo);
    c.arg("inspect-index");
    if let Some(rev) = rev {
        c.args(["--revision", rev]);
    }
    compact(stdin(c, &serde_json::to_vec(req)?)?)
}
fn index(
    cwd: &Path,
    db: &Path,
    repo: &str,
    root: &Path,
    mode: &str,
    retain: bool,
) -> Result<Value> {
    ok(selected(cwd, db, repo)
        .arg(mode)
        .arg(root)
        .arg(if retain {
            "--store-source"
        } else {
            "--no-store-source"
        })
        .output()?)
}
fn direct(view: &ReadView<'_>, repo: &str, req: &Value) -> Result<Value> {
    let req: LocalIndexRequest = serde_json::from_value(req.clone())?;
    Ok(serde_json::to_value(view.inspect_index(repo, &req)?)?)
}
fn batch(view: &ReadView<'_>, repo: &str, ids: &[String]) -> Result<Value> {
    Ok(
        json!({"repo":repo,"revision":view.snapshot_revision(repo)?,"operation":"nodesByIds","nodes":view.nodes_by_ids(repo, ids)?}),
    )
}
fn sidecar(db: &Path, suffix: &str) -> PathBuf {
    let mut path = db.as_os_str().to_os_string();
    path.push(suffix);
    path.into()
}
fn archive_bytes(db: &Path) -> Result<Vec<Option<Vec<u8>>>> {
    // Call only with every SQLite connection in this process closed. Raw
    // open/close of a database inode can release POSIX locks held by another
    // descriptor in the same process. Do not read SHM coordination bytes.
    ["", "-wal", ".writer.lock", "-journal"]
        .iter()
        .map(|s| match fs::read(sidecar(db, s)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        })
        .collect()
}
fn assert_archive_unchanged(db: &Path, before: Vec<Option<Vec<u8>>>) -> Result<()> {
    let after = archive_bytes(db)?;
    assert!(before[0].is_some());
    assert_eq!(before[0], after[0], "main database changed");
    assert_eq!(
        before[2..],
        after[2..],
        "writer lease or rollback journal changed"
    );
    // SQLite may establish/remove an empty WAL coordination file during a
    // read-only open/close. Never forgive a changed/nonempty WAL payload.
    match (&before[1], &after[1]) {
        (None, Some(bytes)) | (Some(bytes), None) => {
            assert!(bytes.is_empty(), "WAL payload changed")
        }
        (a, b) => assert_eq!(a, b, "WAL payload changed"),
    }
    Ok(())
}
fn put(root: &Path) -> Result<()> {
    fs::create_dir_all(root.join("src"))?;
    for (name, data) in SOURCE {
        fs::write(root.join("src").join(name), data)?;
    }
    Ok(())
}
struct Fixture {
    dir: TempDir,
    root: PathBuf,
    db: PathBuf,
}
impl Fixture {
    fn new(peer: bool) -> Result<Self> {
        let dir = tempdir()?;
        let root = dir.path().join("primary");
        put(&root)?;
        // Make a *real* valid default archive, with explicit absolute --db
        // at publication. This is the non-vacuous missing --db decoy.
        let db = dir.path().join(".spannercg/index.sqlite3");
        assert_eq!(
            index(dir.path(), &db, "r", &root, "index", false)?["files"],
            3
        );
        if peer {
            let other = dir.path().join("peer");
            put(&other)?;
            fs::write(other.join("src/peer.ts"), format!("export function peerOnly(): void {{ /* {RETAINED} */ }}\nexport function helper(): number {{ return 99; }}\n"))?;
            assert_eq!(
                index(dir.path(), &db, "peer", &other, "index", true)?["files"],
                4
            );
        }
        Ok(Self { dir, root, db })
    }
    fn cwd(&self) -> &Path {
        self.dir.path()
    }
    fn inspect(&self, repo: &str, rev: Option<&str>, q: &Value) -> Result<Value> {
        inspect(self.cwd(), &self.db, repo, rev, q)
    }
    fn reject(&self, repo: &str, rev: Option<&str>, bytes: &[u8]) -> Result<()> {
        let mut c = selected(self.cwd(), &self.db, repo);
        c.arg("inspect-index");
        if let Some(rev) = rev {
            c.args(["--revision", rev]);
        }
        refuse(stdin(c, bytes)?);
        Ok(())
    }
}
fn id(s: &Snapshot, name: &str) -> String {
    let hits: Vec<_> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.qualified_name == name)
        .collect();
    assert_eq!(hits.len(), 1, "fixture node {name}");
    hits[0].id.clone()
}

#[test]
fn local_catalog_cli_matches_existing_sdk_on_real_primary_and_peer() -> Result<()> {
    let f = Fixture::new(true)?;
    let before = archive_bytes(&f.db)?;
    let store = Store::open_read_only(&f.db)?;
    let primary = store.snapshot("r")?.unwrap();
    let peer = store.snapshot("peer")?.unwrap();
    let owner = id(&primary, "WorkerService");
    let member = id(&primary, "WorkerService::run");
    assert_eq!(owner, id(&peer, "WorkerService"));
    let foreign = id(&peer, "peerOnly");
    let helper = id(&primary, "helper");
    let [same_name_decoy]: [&Node; 1] = peer
        .files
        .iter()
        .filter(|f| f.path == "src/peer.ts")
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name == "helper")
        .collect::<Vec<_>>()
        .try_into()
        .expect("one actual peer-only same-name helper");
    let decoy = same_name_decoy.id.clone();
    assert_ne!(helper, decoy);
    assert!(peer
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .any(|n| n.id == helper && n.name == "helper"));
    assert!(!primary
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .any(|n| n.id == decoy));
    assert!(!primary
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .any(|n| n.id == foreign));
    let view = store.read_view()?;
    let rev = view.snapshot_revision("r")?;
    let mut requests = vec![
        json!({"operation":"stats"}),
        json!({"operation":"nodes","selector":{"match":"names","names":["WorkerService","helper","WorkerService"]}}),
        json!({"operation":"nodes","selector":{"match":"lowerName","name":"WORKERSERVICE"}}),
        json!({"operation":"nodes","selector":{"match":"prefix","prefix":"Worker"}}),
        json!({"operation":"nodes","selector":{"match":"substring","literal":"Service"}}),
        json!({"operation":"nodes","selector":{"match":"kind","kind":"class"}}),
        json!({"operation":"nodes","selector":{"match":"files","paths":["src/worker.ts"]}}),
        json!({"operation":"files","paths":["src/base.ts","src/worker.ts"]}),
        json!({"operation":"namesByFiles","paths":["src/main.ts","src/worker.ts"]}),
        json!({"operation":"scipInventory","paths":["src/worker.ts"]}),
    ];
    for scope in ["outgoing", "incoming", "both", "induced"] {
        requests.push(json!({"operation":"edges","ids":[owner,member],"scope":scope}));
    }
    requests.push(
        json!({"operation":"edges","ids":[owner,member],"scope":"both","kinds":["contains"]}),
    );
    for q in &requests {
        let expected = direct(&view, "r", q)?;
        let result = f.inspect("r", Some(&rev), q)?;
        assert_eq!(result, expected, "{q}");
        match q["operation"].as_str().unwrap() {
            "stats" => assert_eq!(result["stats"]["files"], 3),
            "scipInventory" => {
                assert_eq!(result["pins"], json!([]));
                assert_eq!(result["referenceGroups"], json!([]));
            }
            "nodes" | "edges" | "files" | "namesByFiles" => {
                let field = if q["operation"] == "namesByFiles" {
                    "names"
                } else {
                    q["operation"].as_str().unwrap()
                };
                assert!(!result[field].as_array().unwrap().is_empty(), "vacuous {q}");
            }
            _ => unreachable!(),
        }
        assert!(!result.to_string().contains("peerOnly"));
    }
    let ids = vec![
        owner.clone(),
        owner.clone(),
        helper.clone(),
        foreign.clone(),
        decoy.clone(),
        "missing-local-id".into(),
    ];
    let q = json!({"operation":"nodesByIds","ids":ids});
    let actual = f.inspect("r", Some(&rev), &q)?;
    assert_eq!(actual, batch(&view, "r", &ids)?);
    assert_eq!(actual["nodes"].as_object().unwrap().len(), 2);
    assert_eq!(actual["nodes"][&owner]["id"], owner);
    assert_eq!(actual["nodes"][&helper]["id"], helper);
    assert_eq!(actual["nodes"][&helper]["name"], "helper");
    assert_eq!(actual["nodes"][&helper]["filePath"], "src/worker.ts");
    assert!(actual["nodes"].get(&foreign).is_none());
    assert!(actual["nodes"].get(&decoy).is_none());
    let exact = f.inspect("peer", None, &q)?;
    assert_eq!(exact, batch(&view, "peer", &ids)?);
    assert_eq!(exact["nodes"].as_object().unwrap().len(), 4);
    assert_eq!(exact["nodes"][&decoy]["name"], "helper");
    assert_eq!(exact["nodes"][&decoy]["filePath"], "src/peer.ts");
    assert_eq!(
        f.inspect(
            "peer",
            None,
            &json!({"operation":"files","paths":["src/peer.ts"]})
        )?["files"][0]["sourceRetained"],
        true
    );
    assert_eq!(
        f.inspect(
            "r",
            None,
            &json!({"operation":"files","paths":["src/main.ts"]})
        )?["files"][0]["sourceRetained"],
        false
    );
    assert_eq!(
        f.inspect("r", None, &json!({"operation":"nodesByIds","ids":[]}))?["nodes"],
        json!({})
    );
    drop(view);
    drop(store);
    assert_archive_unchanged(&f.db, before)?;
    Ok(())
}

#[test]
fn local_catalog_requires_explicit_db_and_repo_even_with_valid_default_archive() -> Result<()> {
    let f = Fixture::new(false)?;
    assert!(f.db.is_file());
    let body = b"{\"operation\":\"stats\"}\n";
    let expected = f.inspect("r", None, &json!({"operation":"stats"}))?;
    assert_eq!(expected["stats"]["files"], 3);
    let mut missing_db = command(f.cwd());
    missing_db.args(["--repo", "r", "inspect-index"]);
    refuse(stdin(missing_db, body)?);
    let mut missing_repo = command(f.cwd());
    missing_repo.arg("--db").arg(&f.db).arg("inspect-index");
    refuse(stdin(missing_repo, body)?);
    let mut env = command(f.cwd());
    env.env("SPANNERCG_DB", &f.db)
        .env("SPANNERCG_REPO", "r")
        .arg("inspect-index");
    assert_eq!(compact(stdin(env, body)?)?, expected);
    let missing = f.cwd().join("missing.sqlite");
    let mut c = selected(f.cwd(), &missing, "r");
    c.arg("inspect-index");
    refuse(stdin(c, body)?);
    assert!(!missing.exists());
    for suffix in ["-wal", "-shm", ".writer.lock", "-journal"] {
        assert!(!sidecar(&missing, suffix).exists());
    }
    for path in [Path::new(":memory:"), f.cwd()] {
        let mut c = selected(f.cwd(), path, "r");
        c.arg("inspect-index");
        refuse(stdin(c, body)?);
    }
    let empty = f.cwd().join("empty.sqlite");
    fs::write(&empty, [])?;
    let mut c = selected(f.cwd(), &empty, "r");
    c.arg("inspect-index");
    refuse(stdin(c, body)?);
    assert_eq!(fs::metadata(&empty)?.len(), 0);
    let invalid = f.cwd().join("invalid.sqlite");
    fs::write(&invalid, b"not a SQLite archive")?;
    let mut c = selected(f.cwd(), &invalid, "r");
    c.arg("inspect-index");
    refuse(stdin(c, body)?);
    assert_eq!(fs::read(invalid)?, b"not a SQLite archive");
    Ok(())
}

#[test]
fn local_catalog_refuses_stale_unpublished_and_malformed_requests_without_stdout() -> Result<()> {
    let f = Fixture::new(false)?;
    let stats = json!({"operation":"stats"});
    let rev = f.inspect("r", None, &stats)?["revision"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(f.inspect("r", Some(&rev), &stats)?["revision"], rev);
    for request in [stats, json!({"operation":"nodesByIds","ids":[]})] {
        let body = serde_json::to_vec(&request)?;
        f.reject("r", Some("not-the-current-revision"), &body)?;
        f.reject("unknown", None, &body)?;
    }
    let out = command(f.cwd())
        .arg("--db")
        .arg(&f.db)
        .args(["setup", "--create-repo", "empty"])
        .output()?;
    ok(out)?;
    for body in [
        b"{\"operation\":\"stats\"}".as_slice(),
        b"{\"operation\":\"nodesByIds\",\"ids\":[]}".as_slice(),
    ] {
        f.reject("empty", None, body)?;
    }
    let malformed: &[&[u8]] = &[
        b"", b"\xff", b"{", b"[]", b"{\"operation\":\"bogus\"}",
        br#"{"operation":"stats","operation":"stats"}"#,
        br#"{"operation":"stats","oper\u0061tion":"stats"}"#,
        br#"{"operation":"stats","includeCode":true}"#,
        br#"{"operation":"nodes","selector":{"match":"names","match":"names","names":["helper"]}}"#,
        br#"{"operation":"nodes","selector":{"match":"names","names":["helper"],"n\u0061mes":["helper"]}}"#,
        br#"{"operation":"nodes","selector":{"match":"names","names":["helper"],"bogus":0}}"#,
        br#"{"operation":"nodes","selector":["names",["helper"]]}"#,
        br#"{"operation":"nodesByIds","ids":[],"ids":[]}"#,
        br#"{"operation":"nodesByIds","ids":"helper"}"#,
        br#"{"operation":"nodesByIds","ids":[],"repo":"peer"}"#,
        br#"{"operation":"stats"} {"operation":"stats"}"#,
    ];
    let before = archive_bytes(&f.db)?;
    let reader = Store::open_read_only(&f.db)?;
    let view = reader.read_view()?;
    for bytes in malformed {
        f.reject("r", None, bytes)?;
    }
    let mut oversized = b"{\"operation\":\"stats\"}".to_vec();
    oversized.resize(2 * 1024 * 1024, b' ');
    let mut c = selected(f.cwd(), &f.db, "r");
    c.arg("inspect-index");
    assert_eq!(
        compact(stdin(c, &oversized)?)?,
        direct(&view, "r", &json!({"operation":"stats"}))?
    );
    oversized.push(b' ');
    f.reject("r", None, &oversized)?;
    for q in [
        json!({"operation":"nodesByIds","ids":vec!["absent";4097]}),
        json!({"operation":"edges","ids":vec!["absent";4097],"scope":"both"}),
        json!({"operation":"files","paths":["../private"]}),
    ] {
        f.reject("r", None, &serde_json::to_vec(&q)?)?;
    }
    drop(view);
    drop(reader);
    assert_archive_unchanged(&f.db, before)?;
    Ok(())
}

#[test]
fn local_catalog_source_free_and_revision_bound_across_normal_delete_restore() -> Result<()> {
    let f = Fixture::new(false)?;
    let path = f.root.join("src/extra.ts");
    let original = format!("export function extra(): string {{ return '{RETAINED}'; }}\n");
    fs::write(&path, &original)?;
    index(f.cwd(), &f.db, "r", &f.root, "sync", true)?;
    let reader = Store::open_read_only(&f.db)?;
    let pinned = reader.read_view()?;
    let q = json!({"operation":"nodes","selector":{"match":"files","paths":["src/extra.ts"]}});
    let old = direct(&pinned, "r", &q)?;
    let rev = pinned.snapshot_revision("r")?;
    assert!(old["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "extra"));
    assert_eq!(f.inspect("r", Some(&rev), &q)?, old);
    let moved = f.root.with_file_name("moved");
    fs::rename(&f.root, &moved)?;
    fs::write(
        moved.join("src/extra.ts"),
        format!("export function liveOnly(): string {{ return '{LIVE}'; }}\n"),
    )?;
    assert_eq!(f.inspect("r", Some(&rev), &q)?, old);
    fs::rename(&moved, &f.root)?;
    fs::remove_file(&path)?;
    let update = index(f.cwd(), &f.db, "r", &f.root, "sync", false)?;
    assert_eq!(update["deleted"], 1);
    let new = f.inspect("r", None, &q)?;
    assert_eq!(new["nodes"], json!([]));
    assert_ne!(new["revision"], rev);
    f.reject("r", Some(&rev), &serde_json::to_vec(&q)?)?;
    assert_eq!(direct(&pinned, "r", &q)?, old);
    let fresh = f.cwd().join("fresh.sqlite");
    index(f.cwd(), &fresh, "r", &f.root, "index", false)?;
    assert_eq!(inspect(f.cwd(), &fresh, "r", None, &q)?, new);
    fs::write(&path, &original)?;
    index(f.cwd(), &f.db, "r", &f.root, "sync", false)?;
    let restored = f.inspect("r", None, &q)?;
    assert_eq!(restored["nodes"], old["nodes"]);
    index(f.cwd(), &fresh, "r", &f.root, "sync", false)?;
    assert_eq!(inspect(f.cwd(), &fresh, "r", None, &q)?, restored);
    assert_eq!(direct(&pinned, "r", &q)?, old);
    Ok(())
}

// Deliberately authored wire-format fixture; normal CLI --scip publication,
// not a claimed compiler run. The separate authentic prior SCIP archive is
// compared by the outer acceptance driver, not embedded in this source test.
fn var(mut n: usize) -> Vec<u8> {
    let mut out = vec![];
    while n > 127 {
        out.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out
}
fn field(tag: usize, bytes: &[u8]) -> Vec<u8> {
    [var(tag * 8 + 2), var(bytes.len()), bytes.to_vec()].concat()
}
fn occ(line: usize, start: usize, end: usize, key: &str, def: bool) -> Vec<u8> {
    field(
        2,
        &[
            field(1, &[var(line), var(start), var(end)].concat()),
            field(2, key.as_bytes()),
            var(3 * 8),
            var(def as usize),
        ]
        .concat(),
    )
}
fn doc(path: &str, occurrences: &[Vec<u8>]) -> Vec<u8> {
    let mut body = field(1, path.as_bytes());
    for x in occurrences {
        body.extend(x);
    }
    body.extend([6 * 8, 1]);
    field(2, &body)
}
#[test]
fn local_catalog_scip_inventory_matches_normally_published_overlay() -> Result<()> {
    let d = tempdir()?;
    let root = d.path().join("checkout");
    fs::create_dir(&root)?;
    fs::write(root.join("lib.py"), "def run():\n    return 1\n")?;
    fs::write(
        root.join("user.py"),
        "def call():\n    return run()\n\ndef value():\n    return run\n",
    )?;
    let key = "scip-python pip local 1 module/run().";
    let artifact = d.path().join("authored.scip");
    fs::write(
        &artifact,
        [
            doc("lib.py", &[occ(0, 4, 7, key, true)]),
            doc(
                "user.py",
                &[occ(1, 11, 14, key, false), occ(4, 11, 14, key, false)],
            ),
        ]
        .concat(),
    )?;
    let db = d.path().join("graph.sqlite");
    let report = ok(selected(d.path(), &db, "r")
        .arg("index")
        .arg(&root)
        .arg("--no-store-source")
        .arg("--scip")
        .arg(&artifact)
        .output()?)?;
    assert_eq!(report["scip"]["coveredFiles"], 2);
    let before = archive_bytes(&db)?;
    let s = Store::open_read_only(&db)?;
    let view = s.read_view()?;
    let q = json!({"operation":"scipInventory","paths":["lib.py","user.py"]});
    let result = inspect(d.path(), &db, "r", None, &q)?;
    assert_eq!(result, direct(&view, "r", &q)?);
    assert!(result["pins"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["symbolFull"] == key));
    let groups = result["referenceGroups"].as_array().unwrap();
    assert!(groups.iter().any(|r| r["ownerFilePath"] == "user.py"
        && r["symbolFull"] == key
        && r["localStoredPinCount"] == 1));
    drop(view);
    drop(s);
    assert_archive_unchanged(&db, before)?;
    Ok(())
}

// Hostile transport-limit/legacy archive controls only. Use consistent
// authored stored rows via Store; these are not positive source-graph evidence.
fn stored(repo: &str, path: &str, language: &str, nodes: Vec<Node>) -> Snapshot {
    Snapshot {
        repo: repo.into(),
        revision: "authored-test".into(),
        files: vec![GraphFile {
            path: path.into(),
            language: language.into(),
            content_hash: "a".repeat(64),
            nodes,
            ..Default::default()
        }],
    }
}
fn row(i: usize, name: String, kind: &str, path: &str, language: &str) -> Node {
    Node {
        id: format!("n{i:04}"),
        name,
        qualified_name: format!("Hostile::n{i:04}"),
        kind: kind.into(),
        file_path: path.into(),
        language: language.into(),
        start_line: 1,
        end_line: 1,
        ..Default::default()
    }
}
#[test]
fn local_catalog_refuses_complete_encoded_reply_and_sdk_bounds_without_partial_stdout() -> Result<()>
{
    let d = tempdir()?;
    let db = d.path().join("hostile.sqlite");
    let mut writer = Store::open(&db)?;
    // Individually valid batch rows, raw projection <2 MiB, decoded rows <16 MiB,
    // but JSON escapes expand seven control-character names past 4 MiB.
    let ids: Vec<_> = (0..7).map(|i| format!("n{i:04}")).collect();
    writer.replace(&stored(
        "batch",
        "src/a.ts",
        "typescript",
        (0..7)
            .map(|i| {
                row(
                    i,
                    "\u{1}".repeat(110_000),
                    "function",
                    "src/a.ts",
                    "typescript",
                )
            })
            .collect(),
    ))?;
    writer.replace(&stored(
        "catalog",
        "src/a.ts",
        "typescript",
        (0..100)
            .map(|i| row(i, "\\\"".repeat(1500), "function", "src/a.ts", "typescript"))
            .collect(),
    ))?;
    writer.replace(&stored(
        "records",
        "src/a.ts",
        "typescript",
        (0..4097)
            .map(|i| row(i, "same".into(), "function", "src/a.ts", "typescript"))
            .collect(),
    ))?;
    let mut large = row(0, "decode".into(), "function", "src/a.ts", "typescript");
    large.docstring = Some("x".repeat(1_048_576));
    writer.replace(&stored("decode", "src/a.ts", "typescript", vec![large]))?;
    drop(writer);
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    let actual_batch = batch(&view, "batch", &ids)?;
    assert_eq!(actual_batch["nodes"].as_object().unwrap().len(), 7);
    assert!(
        serde_json::to_vec(&actual_batch)?.len() > 4 * 1024 * 1024,
        "must reach the serialized transport cap AFTER actual SDK acceptance"
    );
    let encoded = json!({"operation":"nodesByIds","ids":ids});
    let mut c = selected(d.path(), &db, "batch");
    c.arg("inspect-index");
    let refused = stdin(c, &serde_json::to_vec(&encoded)?)?;
    assert!(
        !refused.status.success(),
        "encoded batch transport cap admitted {} stdout bytes",
        refused.stdout.len()
    );
    assert!(String::from_utf8_lossy(&refused.stderr)
        .contains("encoded inspect-index reply exceeds budget"));
    refuse(refused);
    let small = batch(&view, "batch", &["n0000".into()])?;
    assert!(serde_json::to_vec(&small)?.len() < 4 * 1024 * 1024);
    assert_eq!(
        inspect(
            d.path(),
            &db,
            "batch",
            None,
            &json!({"operation":"nodesByIds","ids":["n0000"]})
        )?,
        small
    );
    let catalog = json!({"operation":"nodes","selector":{"match":"kind","kind":"function"}});
    assert!(direct(&view, "catalog", &catalog)
        .unwrap_err()
        .to_string()
        .contains("serialized reply"));
    assert!(direct(&view, "records", &catalog).is_err());
    assert!(view.nodes_by_ids("decode", &["n0000".into()]).is_err());
    for (repo, q) in [
        ("catalog", catalog.clone()),
        ("records", catalog),
        ("decode", json!({"operation":"nodesByIds","ids":["n0000"]})),
    ] {
        let mut c = selected(d.path(), &db, repo);
        c.arg("inspect-index");
        refuse(stdin(c, &serde_json::to_vec(&q)?)?);
    }
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;
    Ok(())
}

#[test]
fn local_catalog_legacy_configuration_guard_applies_to_catalog_and_batch() -> Result<()> {
    let d = tempdir()?;
    let db = d.path().join("legacy.sqlite");
    let mut writer = Store::open(&db)?;
    writer.replace(&stored(
        "r",
        "src/a.ts",
        "typescript",
        vec![row(
            0,
            "normal".into(),
            "function",
            "src/a.ts",
            "typescript",
        )],
    ))?;
    writer.replace(&stored(
        "peer",
        "legacy.yaml",
        "yaml",
        vec![row(1, RETAINED.into(), "constant", "legacy.yaml", "yaml")],
    ))?;
    drop(writer);
    let before = archive_bytes(&db)?;
    let reader = Store::open_read_only(&db)?;
    let view = reader.read_view()?;
    assert!(view.nodes_by_ids("r", &["n0000".into()]).is_err());
    assert!(direct(&view, "r", &json!({"operation":"stats"})).is_err());
    for q in [
        json!({"operation":"stats"}),
        json!({"operation":"nodesByIds","ids":["n0000"]}),
    ] {
        let mut c = selected(d.path(), &db, "r");
        c.arg("inspect-index");
        refuse(stdin(c, &serde_json::to_vec(&q)?)?);
    }
    drop(view);
    drop(reader);
    assert_archive_unchanged(&db, before)?;
    Ok(())
}

#[path = "local_index_cli/navigation.rs"]
mod navigation;
#[path = "local_index_cli/traversal_markdown.rs"]
mod traversal_markdown;
#[path = "local_index_cli/adaptive_markdown.rs"]
mod adaptive_markdown;

#[test]
fn task_context_cli_uses_only_indexed_revision_and_matches_public_store() -> Result<()> {
    let dir = tempdir()?;
    let root_retained = dir.path().join("retained");
    let root_bare = dir.path().join("bare");
    let db = dir.path().join("archive.sqlite3");
    let relative = "report[scope].ts";
    let source = "export function contextRoot(): number {\n  /* P63_INDEXED_CONTEXT ```` <tag> */\n  return contextHelper();\n}\nfunction contextHelper(): number { return 7; }\n";
    for (root, repo, retain) in [
        (&root_retained, "with-source", true),
        (&root_bare, "without-source", false),
    ] {
        fs::create_dir(root)?;
        fs::write(root.join(relative), source)?;
        // Let the actual structural YAML extractor/writer attest the key.
        fs::write(
            root.join("application.yaml"),
            "guardedSetting: P63_PRIVATE_CONFIG_TEST_VALUE\n",
        )?;
        let indexed = index(dir.path(), &db, repo, root, "index", retain)?;
        assert_eq!(indexed["files"], 2);
    }
    // A changed retained checkout and an entirely removed unretained source
    // are both outside the archived query's authority.
    fs::write(
        root_retained.join(relative),
        "export function contextRoot() { /* P63_DIRTY_CHECKOUT */ }",
    )?;
    fs::remove_file(root_bare.join(relative))?;
    let before = archive_bytes(&db)?;
    let args = json!({"query":"contextRoot","includeCode":true,"maxNodes":24,"depth":1,"maxCodeBlocks":3,"maxCodeBlockSize":2000});
    for repo in ["with-source", "without-source"] {
        let o = selected(dir.path(), &db, repo)
            .args(["--json", "context", "contextRoot"])
            .output()?;
        assert!(o.stdout.len() <= 25_001, "compact JSON plus final newline");
        let value = compact(o)?;
        let store = Store::open_read_only(&db)?;
        assert_eq!(value, store.query(Some(repo), "task_context", &args)?);
        drop(store);
        let ns = value["nodes"].as_array().unwrap();
        let entry = ns
            .iter()
            .find(|n| n["name"] == "contextRoot")
            .expect("root declaration");
        assert_eq!(entry["filePath"], relative);
        assert_eq!(entry["repo"], repo);
        assert!(entry["entryEvidence"].is_string());
        assert!(!value.to_string().contains("P63_DIRTY_CHECKOUT"));
        assert_eq!(value["includeCode"], true);
        if repo == "with-source" {
            assert_eq!(entry["code"]["origin"], "indexedSnapshot");
            assert!(entry["code"]["text"]
                .as_str()
                .unwrap()
                .contains("P63_INDEXED_CONTEXT"));
            assert!(ns.iter().any(|n| n["name"] == "contextHelper"));
        } else {
            assert_eq!(entry["code"]["reason"], "source not retained");
            assert!(!value.to_string().contains("P63_INDEXED_CONTEXT"));
        }
        let md = selected(dir.path(), &db, repo)
            .args(["context", "contextRoot", "--markdown"])
            .output()?;
        assert!(
            md.status.success(),
            "{}",
            String::from_utf8_lossy(&md.stderr)
        );
        let rendered = String::from_utf8(md.stdout)?;
        assert_eq!(rendered, cg_core::task_context::markdown(&value)?);
        assert!(!rendered.contains("P63_DIRTY_CHECKOUT"));
        assert!(rendered.contains("report\\[scope\\].ts"));
        if repo == "with-source" {
            assert!(rendered.contains("`````typescript\n"));
            assert!(rendered.contains("P63_INDEXED_CONTEXT ```` <tag>"));
        } else {
            assert!(rendered.contains("No displayable source blocks"));
            assert!(!rendered.contains("P63_INDEXED_CONTEXT"));
        }
    }
    for repo in ["with-source", "without-source"] {
        let o = selected(dir.path(), &db, repo)
            .args(["--json", "context", "guardedSetting"])
            .output()?;
        let protected = compact(o)?;
        let reader = Store::open_read_only(&db)?;
        let snapshot = reader.snapshot(repo)?.unwrap();
        let config = snapshot
            .files
            .iter()
            .find(|f| f.path == "application.yaml")
            .unwrap();
        assert_eq!(config.source.is_some(), repo == "with-source");
        assert!(config.nodes.iter().any(
            |n| n.name == "guardedSetting" && n.metadata["configKeyOrigin"] == "structural-v1"
        ));
        assert_eq!(
            protected,
            reader.query(
                Some(repo),
                "task_context",
                &json!({"query":"guardedSetting"})
            )?
        );
        drop(reader);
        let key = protected["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["name"] == "guardedSetting")
            .unwrap();
        assert_eq!(
            key["code"],
            json!({"available":false,"reason":"configuration values withheld"})
        );
        assert!(!protected
            .to_string()
            .contains("P63_PRIVATE_CONFIG_TEST_VALUE"));
        let md = selected(dir.path(), &db, repo)
            .args(["context", "guardedSetting", "--markdown"])
            .output()?;
        assert!(
            md.status.success(),
            "{}",
            String::from_utf8_lossy(&md.stderr)
        );
        let rendered = String::from_utf8(md.stdout)?;
        assert_eq!(rendered, cg_core::task_context::markdown(&protected)?);
        assert!(rendered.contains("No displayable source blocks"));
        assert!(!rendered.contains("P63_PRIVATE_CONFIG_TEST_VALUE"));
    }
    let escaped = selected(dir.path(), &db, "with-source")
        .args([
            "context",
            "contextRoot",
            "--description",
            "<note> [x](y) & text",
            "--markdown",
            "--no-code",
        ])
        .output()?;
    assert!(
        escaped.status.success(),
        "{}",
        String::from_utf8_lossy(&escaped.stderr)
    );
    let markdown = String::from_utf8(escaped.stdout)?;
    assert!(markdown.contains("**Query:** contextRoot: &lt;note&gt; \\[x\\]\\(y\\) &amp; text"));
    assert!(!markdown.contains("### Code\n"));
    assert!(!markdown.contains("P63_INDEXED_CONTEXT"));
    refuse(
        selected(dir.path(), &db, "with-source")
            .args(["context", "contextRoot", "--max-nodes", "33"])
            .output()?,
    );
    assert_archive_unchanged(&db, before)?;
    Ok(())
}

#[test]
fn markdown_witnesses_preserve_indexed_flow_and_event_registration_locations() -> Result<()> {
    // All witnesses are produced by ordinary source indexing; no SQL rows or
    // renderer response metadata are constructed by this test.
    const BUS: &str = "type Handler = (p: unknown) => void;\nexport class EventBus {\n  private listeners: Record<string, Handler[]> = {};\n  on(event: string, fn: Handler) { (this.listeners[event] ??= []).push(fn); }\n  emit(event: string, payload: unknown) { for (const fn of this.listeners[event] ?? []) fn(payload); }\n}\nexport const bus = new EventBus();";
    const BILLING: &str = "import { bus } from './bus';\nexport function settleInvoice(payload: unknown) { /* EVENT_ARCHIVED_MARKER */ return payload; }\n\nbus.on('invoice.settled', settleInvoice);";
    const CHECKOUT: &str = "import { bus } from './bus';\nexport function completeCheckout(order: unknown) {\n  bus.emit('invoice.settled', order);\n}";
    const A: &str = "import {mid} from './b';\nexport function first(){\n  return mid()\n}";
    const B: &str = "import {last} from './c';\nexport function mid(){\n  return last()\n}";
    const C: &str = "export function last(){ return 'FLOW_ARCHIVED_MARKER' }\n";
    let t = tempdir()?;
    let root = t.path().join("repo");
    fs::create_dir(&root)?;
    for (p, s) in [
        ("bus.ts", BUS),
        ("billing.ts", BILLING),
        ("checkout.ts", CHECKOUT),
        ("a.ts", A),
        ("b.ts", B),
        ("c.ts", C),
    ] {
        fs::write(root.join(p), s)?;
    }
    let db = t.path().join("graph.sqlite");
    let run =
        |db: &Path, terms: &str, format: &str, files: &str, numbers: &str| -> Result<Output> {
            Ok(selected(t.path(), db, "r")
                .env("SPANNERCG_EXPLORE_LINENUMS", numbers)
                .env("SPANNERCG_ADAPTIVE_EXPLORE", "1")
                .args(["explore", terms, "--max-files", files, format])
                .output()?)
        };
    let json_view = |db: &Path, terms: &str, files: &str| ok(run(db, terms, "--json", files, "1")?);
    let markdown = |db: &Path, terms: &str, files: &str, numbers: &str| -> Result<String> {
        let o = run(db, terms, "--markdown", files, numbers)?;
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        Ok(String::from_utf8(o.stdout)?)
    };
    let flow_terms = "first last";
    let event_terms = "completeCheckout settleInvoice";
    let coordinates = |view: &Value, id: &Value| {
        view["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| &n["id"] == id)
            .unwrap()["filePath"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let check = |retain: bool| -> Result<(Value, String, Value, String)> {
        let flow = json_view(&db, flow_terms, "6")?;
        assert_eq!(flow["staticFlow"]["kind"], "ordinary-indexed-call-path");
        assert_eq!(flow["staticFlow"]["runtimeVerified"], false);
        let hops = flow["staticFlow"]["sites"].as_array().unwrap();
        assert_eq!(hops.len(), 2);
        for (hop, from, to) in [(&hops[0], "a.ts", "b.ts"), (&hops[1], "b.ts", "c.ts")] {
            assert_eq!(coordinates(&flow, &hop["from"]), from);
            assert_eq!(coordinates(&flow, &hop["to"]), to);
            assert_eq!(hop["line"], 3);
            assert_eq!(hop["column"], 9);
        }
        let flow_md = markdown(&db, flow_terms, "6", "1")?;
        assert!(
            flow_md.contains("**Flow** (static indexed call sites; not runtime order)"),
            "{flow_md}"
        );
        for site in [
            " @ a\\.ts:3:9 (zero-based column)",
            " @ b\\.ts:3:9 (zero-based column)",
        ] {
            assert!(flow_md.contains(site), "{flow_md}");
        }
        assert_eq!(flow_md.contains("FLOW_ARCHIVED_MARKER"), retain);
        assert!(flow_md.len() as u64 <= flow["outputByteBudget"].as_u64().unwrap());

        let event = json_view(&db, event_terms, "6")?;
        assert_eq!(event["eventDispatch"]["kind"], "possible_event_callback");
        assert_eq!(
            event["eventDispatch"]["registrationExecutionVerified"],
            false
        );
        let sites = event["eventDispatch"]["sites"].as_array().unwrap();
        assert_eq!(sites.len(), 1);
        let site = &sites[0];
        assert_eq!(coordinates(&event, &site["from"]), "checkout.ts");
        assert_eq!(coordinates(&event, &site["to"]), "billing.ts");
        assert_eq!(site["line"], 3);
        assert_eq!(site["column"], 2);
        assert_eq!(
            site["registration"],
            json!({"filePath":"billing.ts","line":4,"column":0})
        );
        if retain {
            assert_eq!(site["eventKey"], "invoice.settled");
        } else {
            assert!(site.get("eventKey").is_none());
        }
        let event_md = markdown(&db, event_terms, "6", "1")?;
        assert!(
            event_md.contains("**Dynamic-dispatch links among your symbols**"),
            "{event_md}"
        );
        let witness = if retain {
            "[possible event invoice\\.settled; registration execution unverified]"
        } else {
            "[possible event; registration execution unverified]"
        };
        let witness_line = format!(
            "{witness} @ checkout\\.ts:3:2; registration billing\\.ts:4:0 (zero-based columns)"
        );
        assert!(event_md.contains(&witness_line), "{event_md}");
        assert_eq!(event_md.contains("EVENT_ARCHIVED_MARKER"), retain);
        assert!(event_md.len() as u64 <= event["outputByteBudget"].as_u64().unwrap());
        if retain {
            let without_numbers = markdown(&db, event_terms, "6", "0")?;
            assert!(without_numbers.contains(&witness_line), "{without_numbers}");
            assert!(event_md.contains("2\texport function settleInvoice"));
            assert!(!without_numbers.contains("2\texport function settleInvoice"));
            assert!(without_numbers.contains("EVENT_ARCHIVED_MARKER"));
        } else {
            assert!(!event_md.contains("invoice\\.settled"));
            assert!(!event_md.contains("invoice.settled"));
            assert!(!event_md.contains("```"));
            assert!(!flow_md.contains("```"));
        }
        Ok((flow, flow_md, event, event_md))
    };
    index(t.path(), &db, "r", &root, "index", false)?;
    check(false)?;
    index(t.path(), &db, "r", &root, "sync", true)?;
    let retained = check(true)?;

    // The real query ceiling excludes at least one endpoint of each witness.
    // The renderer must not recreate it from unrelated visible relationships.
    for (terms, field, heading) in [
        (flow_terms, "staticFlow", "**Flow**"),
        (event_terms, "eventDispatch", "[possible event"),
    ] {
        let bounded = json_view(&db, terms, "1")?;
        assert!(bounded[field].is_null(), "{bounded}");
        let text = markdown(&db, terms, "1", "1")?;
        assert!(!text.contains(heading), "{text}");
        assert!(text.len() as u64 <= bounded["outputByteBudget"].as_u64().unwrap());
    }

    // Ordinary read-only Markdown keeps the archived revision even after a
    // source edit; only explicit sync changes the graph and its witnesses.
    fs::write(
        root.join("billing.ts"),
        BILLING.replace("bus.on('invoice.settled', settleInvoice);", ""),
    )?;
    fs::write(
        root.join("b.ts"),
        B.replace("return last()", "return 'UPDATED_FLOW_MARKER'"),
    )?;
    assert_eq!(check(true)?, retained);
    index(t.path(), &db, "r", &root, "sync", true)?;
    for (terms, field, heading) in [
        (flow_terms, "staticFlow", "**Flow**"),
        (event_terms, "eventDispatch", "[possible event"),
    ] {
        let view = json_view(&db, terms, "6")?;
        assert!(view[field].is_null(), "{view}");
        let text = markdown(&db, terms, "6", "1")?;
        assert!(!text.contains(heading), "{text}");
    }

    let fresh = t.path().join("fresh.sqlite");
    index(t.path(), &fresh, "r", &root, "index", true)?;
    assert_eq!(
        Store::open_read_only(&db)?.snapshot("r")?,
        Store::open_read_only(&fresh)?.snapshot("r")?
    );
    fs::write(root.join("billing.ts"), BILLING)?;
    fs::write(root.join("b.ts"), B)?;
    index(t.path(), &db, "r", &root, "sync", true)?;
    assert_eq!(check(true)?, retained);
    Ok(())
}

#[path = "local_index_cli/exact_file_scope.rs"]
mod exact_file_scope;
