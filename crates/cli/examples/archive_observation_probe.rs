//! Non-service bridge for the unchanged JavaScript SDK fixture inputs. Does not
//! accept arbitrary SQL. Production observations are made by observe_source.
use anyhow::{bail, ensure, Context, Result};
use cg_core::{GraphFile, ReadOnlyArchive, ScanEnd, Snapshot, Store};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::ops::ControlFlow;
use std::path::Path;

fn emit(x: Value) -> Result<()> {
    println!("{x}");
    std::io::stdout().flush()?;
    Ok(())
}
fn input() -> Result<String> {
    let mut b = vec![];
    let n = std::io::stdin()
        .lock()
        .take(16385)
        .read_until(b'\n', &mut b)?;
    ensure!(n > 0 && n <= 16384, "invalid fixture input");
    Ok(String::from_utf8(b)?.trim_end().to_owned())
}
fn source_fixture() -> Result<Value> {
    let doc: Value = serde_json::from_str(&input()?)?;
    let path = doc["path"].as_str().context("missing file name")?;
    let root = doc["root"].as_str().map(Path::new);
    let mut s = Store::memory()?;
    let files = if let Some(rec) = doc["record"].as_object() {
        let text = |k: &str| {
            rec.get(k)
                .and_then(|v| v.as_str())
                .context("incomplete file record")
                .map(str::to_owned)
        };
        vec![GraphFile {
            path: text("path")?,
            language: text("language")?,
            content_hash: text("contentHash")?,
            source: doc["stored"].as_str().map(str::to_owned),
            ..Default::default()
        }]
    } else {
        vec![]
    };
    s.replace(&Snapshot {
        repo: "r".into(),
        revision: "fixture".into(),
        files,
    })?;
    if let Some(root) = root {
        let r = root.canonicalize()?;
        ensure!(
            r == root
                && r.parent() == Some(std::env::temp_dir().canonicalize()?.as_path())
                && r.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with("cg-srcprov-"),
            "not an isolated original fixture root"
        );
        let digest = cg_indexer::checkout_identity(&r, &std::fs::File::open(&r)?)?;
        s.set_provenance("r", "fixture", &json!({"_localCliRoot":digest}))?;
    }
    let view = s.read_view()?;
    Ok(serde_json::to_value(codeweave_cli::observe_source(
        &view, "r", path, root,
    )?)?)
}
fn stream(store: &Store, kind: &str) -> Result<()> {
    let view = store.read_view()?;
    emit(json!({"open":true,"revision":view.snapshot_revision("r")?}))?;
    ensure!(input()? == "next", "expected initial advance");
    let end = view.visit_node_ids_by_kind("r", kind, 4096, |id| {
        emit(json!({"id":id}))?;
        loop {
            let cmd = input()?;
            if cmd == "next" {
                return Ok(ControlFlow::Continue(()));
            }
            if cmd == "close" {
                return Ok(ControlFlow::Break(()));
            }
            let v: Value = serde_json::from_str(&cmd)?;
            ensure!(v[0] == "lookup", "expected lookup");
            let id = v[1].as_str().context("id")?.to_owned();
            emit(json!(view
                .nodes_by_ids("r", std::slice::from_ref(&id))?
                .remove(&id)))?;
        }
    })?;
    if end == ScanEnd::Stopped {
        return Ok(());
    }
    ensure!(end == ScanEnd::Complete, "incomplete scan");
    emit(json!({"done":true}))?;
    ensure!(input()? == "close", "expected close");
    Ok(())
}
fn archive(mode: &str, file: &str) -> Result<()> {
    let open = if mode == "initialize" {
        Store::open(file)
    } else {
        Store::open_read_only(file)
    };
    let mut store = match open {
        Ok(s) => s,
        Err(e) => {
            emit(json!({"error":e.to_string()}))?;
            ensure!(input()? == "close", "expected close");
            return Ok(());
        }
    };
    if let Some(kind) = mode.strip_prefix("stream:") {
        return stream(&store, kind);
    }
    emit(json!(store.connection_info()?))?;
    loop {
        let c = input()?;
        if c == "close" {
            return Ok(());
        }
        let result = (|| -> Result<Value> {
            let v: Value = serde_json::from_str(&c)?;
            let db = store.verification_connection();
            match v[0].as_str().context("missing operation")? {
                "open"=>Ok(json!(db.query_row("SELECT 1",[],|r|r.get::<_,u8>(0))?==1)),
                "version"=>Ok(json!({"version":db.pragma_query_value(None,"user_version",|r|r.get::<_,u32>(0))?})),
                "begin"|"commit"|"rollback"=>{ensure!(mode=="initialize","read-only");db.execute_batch(match v[0].as_str(){Some("begin")=>"BEGIN IMMEDIATE",Some("commit")=>"COMMIT",_=>"ROLLBACK"})?;Ok(Value::Null)},
                "optimize"=>{store.optimize_planner()?;Ok(Value::Null)},
                "clear"=>Ok(json!(store.drop_repo("r")?)),
                "stats"=>Ok(db.query_row("SELECT (SELECT count(*) FROM node),(SELECT count(*) FROM edge),(SELECT count(*) FROM file),p.page_count*s.page_size FROM pragma_page_count p, pragma_page_size s",[],|r|Ok(json!({"nodeCount":r.get::<_,u64>(0)?,"edgeCount":r.get::<_,u64>(1)?,"fileCount":r.get::<_,u64>(2)?,"dbSizeBytes":r.get::<_,u64>(3)?})))?),
                "eager"=>{let view=store.read_view()?;let g=view.local_graph("r")?;
                    let k=v[1].as_str().context("kind")?;
                    Ok(json!(g.nodes().values().filter(|n|n.kind==k).map(|n|json!({"id":n.id})).collect::<Vec<_>>()))},
                _=>bail!("unknown fixture operation")
            }
        })();
        emit(match result {
            Ok(v) => json!({"ok":true,"value":v}),
            Err(e) => json!({"ok":false,"error":e.to_string()}),
        })?;
    }
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.as_slice() {
        [mode] if mode == "source-fixture" => {
            let v = source_fixture()?;
            emit(v)
        }
        [mode, db, repo, path, root] if mode == "observe" => {
            let reader = ReadOnlyArchive::open(db)?;
            let value = codeweave_cli::observe_source(
                &reader.store().read_view()?,
                repo,
                path,
                (root != "-").then(|| Path::new(root)),
            )?;
            reader.verify_current()?;
            emit(json!(value))
        }
        [mode, db]
            if ["initialize", "read"].contains(&mode.as_str()) || mode.starts_with("stream:") =>
        {
            archive(mode, db)
        }
        _ => bail!("unknown fixture mode"),
    }
}
