use super::{routes, run};
use cg_core::{CatalogNodeSelector, LocalIndexRequest, Snapshot, Store};
use cg_indexer::{index, index_with_provenance, IndexOptions};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

// Exact ordinary inputs from the independently measured old CLI baseline.
const CJS_MANIFEST: &str =
    "{\"name\":\"fixture-cjs\",\"type\":\"commonjs\",\"dependencies\":{\"express\":\"4.21.2\"}}\n";
const CJS: &str = "const app = require('express')();\nfunction marker() { return 'marker'; }\napp.get('/api/health', (req, res) => res.send('ok'));\n";
const ESM_MANIFEST: &str =
    "{\"name\":\"fixture-esm\",\"type\":\"module\",\"dependencies\":{\"express\":\"4.21.2\"}}\n";
const ESM: &str = "import { Router } from 'express';\nconst router = Router();\nfunction handleHealth(req, res) { res.send('ok'); }\nrouter.get('/api/ready', handleHealth);\n";

fn put(root: &Path, path: &str, body: &str) {
    let target = root.join(path);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(target, body).unwrap();
}
fn assert_no_derived_raw(store: &Store, repo: &str, snapshot: &Snapshot) {
    let raw = store.raw_cache(repo).unwrap();
    assert!(!raw.is_empty());
    let derived: Vec<_> = snapshot
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.kind == "route")
        .map(|n| n.id.as_str())
        .collect();
    for (_, file) in &raw {
        assert!(file.source.is_none());
        assert!(file.nodes.iter().all(|n| n.kind != "route"));
        assert!(file
            .references
            .iter()
            .all(|r| !derived.contains(&r.from_node_id.as_str())));
        assert!(file
            .edges
            .iter()
            .all(|e| !derived.contains(&e.source.as_str())));
    }
}

#[test]
fn ordinary_express_exact_root_factories_and_real_handler_sites() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    for (manifest, filename, source, route, target) in [
        (CJS_MANIFEST, "app.js", CJS, "GET /api/health", None),
        (ESM_MANIFEST, "router.js", ESM, "GET /api/ready", Some("handleHealth")),
        (CJS_MANIFEST, "router.js", "const router = require('express').Router();\nrouter.get('/router', () => {});\n", "GET /router", None),
        (ESM_MANIFEST, "app.ts", "import express from 'express';\nconst app = express();\nfunction ready(){return 'ok'}\napp.get('/typed', ready);\n", "GET /typed", Some("ready")),
    ] {
        let root = p.join(filename).with_extension(format!("{}-fixture", route.len()));
        fs::create_dir_all(&root).unwrap();
        put(&root, "package.json", manifest);
        put(&root, filename, source);
        // A same-name foreign file cannot become this route's target.
        put(&root, "foreign.ts", "function handleHealth() {}\nfunction ready() {}\n");
        let mut store = Store::memory().unwrap();
        let snapshot = run(&mut store, &root);
        let expected = target.map(|n| vec![format!("{filename}:{n}")]).unwrap_or_default();
        assert_eq!(routes(&snapshot), BTreeMap::from([(route.to_owned(), expected)]), "{filename}: {source}");
        let file = snapshot.files.iter().find(|f| f.path == filename).unwrap();
        let node = file.nodes.iter().find(|n| n.kind == "route").unwrap();
        assert_eq!(node.metadata["framework"], "express");
        assert_eq!(node.metadata["registrationVerified"], false);
        assert!(node.id.len() < 100 && file.source.is_none());
        let edges: Vec<_> = file.edges.iter().filter(|e| e.source == node.id).collect();
        if let Some(name) = target {
            let declaration = file.nodes.iter().find(|n| n.kind == "function" && n.name == name).unwrap();
            let call = source.lines().last().unwrap();
            let column = call[..call.rfind(name).unwrap()].encode_utf16().count() as u32;
            assert_eq!(edges.len(), 1);
            let edge = edges[0];
            assert_eq!((edge.kind.as_str(), edge.target.as_str()), ("references", declaration.id.as_str()));
            assert_eq!((edge.line, edge.column), (Some(source.lines().count() as u32), Some(column)));
        } else {
            assert!(edges.is_empty(), "inline handler supplied a fabricated target");
        }
        assert!(file.references.iter().all(|r| r.from_node_id != node.id));
        assert_no_derived_raw(&store, "sample", &snapshot);
        let same = index(&mut store, &root, "sample", &Default::default()).unwrap();
        assert!(!same.published);
        assert_eq!(same.revision, snapshot.revision);
    }
}

#[test]
fn ordinary_express_manifest_authority_refuses_ambiguous_or_nonexact_versions() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    put(p, "app.js", CJS);
    let mut store = Store::memory().unwrap();
    put(p, "package.json", CJS_MANIFEST);
    assert_eq!(routes(&run(&mut store, p)).len(), 1);
    for manifest in [
        r#"{"dependencies":{"express":"^4.21.2"}}"#,
        r#"{"dependencies":{"express":"*"}}"#,
        r#"{"dependencies":{"express":"npm:other@4.21.2"}}"#,
        r#"{"dependencies":{"express":"workspace:4.21.2"}}"#,
        r#"{"dependencies":{"express":"file:../express"}}"#,
        r#"{"dependencies":{"express":"git+https://example.invalid/express"}}"#,
        r#"{"dependencies":{"express":"4.021.2"}}"#,
        r#"{"dependencies":{"express":"4.21.2","express":"4.21.2"}}"#,
        r#"{"dependencies":{"express":"4.21.2","expre\u0073s":"4.21.2"}}"#,
        r#"{"dependencies":{"express":"4.21.2"},"dependencies":{"express":"4.21.2"}}"#,
        r#"{"dependencies":{"express":"4.21.2"},"devDependencies":{"express":"4.21.2"}}"#,
        r#"{"dependencies":{"express":"4.21.2"},"optionalDependencies":{"express":"4.21.2"}}"#,
        r#"{"dependencies":{"express":"4.21.2"},"overrides":{"express":"4.21.1"}}"#,
        r#"{"dependencies":{"express":"4.21.2"},"workspaces":["packages/*"]}"#,
        r#"{"name":"express","dependencies":{"express":"4.21.2"}}"#,
        r#"{"type":"module","dependencies":{"express":"4.21.2"}}"#,
        r#"{"dependencies":{"express-lookalike":"4.21.2"}}"#,
    ] {
        put(p, "package.json", manifest);
        assert!(
            routes(&run(&mut store, p)).is_empty(),
            "invalid Express manifest qualified: {manifest}"
        );
    }
    // The oversized JSON remains valid syntax and eligible only as ordinary package data.
    let huge = format!(
        "{{\"dependencies\":{{\"express\":\"4.21.2\"}},\"description\":\"{}\"}}",
        "x".repeat(65_536)
    );
    put(p, "package.json", &huge);
    assert!(routes(&run(&mut store, p)).is_empty());
    fs::remove_file(p.join("package.json")).unwrap();
    assert!(routes(&run(&mut store, p)).is_empty());
    put(p, "package.json", CJS_MANIFEST);
    let omitted = IndexOptions {
        excludes: vec!["package.json".into()],
        ..Default::default()
    };
    index(&mut store, p, "sample", &omitted).unwrap();
    assert!(routes(&store.snapshot("sample").unwrap().unwrap()).is_empty());
    assert_eq!(routes(&run(&mut store, p)).len(), 1);
    // The existing independent Astro manifest parser must not inherit the new
    // Express rejection of duplicate Express declarations or exact-version ranges.
    put(p, "src/pages/index.astro", "<main></main>\n");
    put(
        p,
        "package.json",
        r#"{"dependencies":{"astro":"^5.3.2","express":"4.21.2","express":"^4.21.2"}}"#,
    );
    assert_eq!(
        routes(&run(&mut store, p)),
        BTreeMap::from([("/".into(), vec![])])
    );
}

#[test]
fn ordinary_express_refuses_unbound_effectful_nested_and_oversized_sites() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    put(p, "package.json", CJS_MANIFEST);
    let mut store = Store::memory().unwrap();
    put(p, "app.js", CJS);
    assert_eq!(routes(&run(&mut store, p)).len(), 1);
    for source in [
        "const app = require('express-like')(); app.get('/fake', () => {});",
        "function require(x){return x;} const app = require('express')(); app.get('/shadow', () => {});",
        "const exports=require('express')(); exports.get('/x',()=>1);",
        "const module=require('express')(); module.get('/x',()=>1);",
        "const app = require('express')(); app = other; app.get('/rebound', () => {});",
        "const app = require('express')(); mutate(app); app.get('/effect', () => {});",
        "const app = require('express')(); if (flag) app.get('/conditional', () => {});",
        "const app = require('express')(); function setup(){ app.get('/nested', () => {}); }",
        "const app = require('express')(); app[verb]('/computed', () => {});",
        "const app = require('express')(); app.get(path, () => {});",
        "const app = require('express')(); app.get('/middleware', guard, () => {});",
        "const app = require('express')(); app.get('/spread', ...handlers);",
        "const app = require('express')(); app.get('/missing', handler);",
        "const app = require('express')(); app.get('/member', handlers.ready);",
    ] {
        put(p, "app.js", source);
        assert!(routes(&run(&mut store, p)).is_empty(), "unsupported source qualified: {source}");
    }
    let path = format!("/{}", "x".repeat(1023));
    let source = format!("const app = require('express')(); app.get('{path}', () => {{}});");
    put(p, "app.js", &source);
    assert_eq!(
        routes(&run(&mut store, p)),
        BTreeMap::from([(format!("GET {path}"), vec![])])
    );
    let too_long = format!("{path}x");
    put(p, "app.js", &source.replace(&path, &too_long));
    assert!(routes(&run(&mut store, p)).is_empty());
    fs::remove_file(p.join("app.js")).unwrap();
    put(p, "nested/package.json", CJS_MANIFEST);
    put(p, "nested/app.js", CJS);
    assert!(routes(&run(&mut store, p)).is_empty());
    put(p, "app.js", CJS);
    let outside = tempfile::tempdir().unwrap();
    fs::hard_link(p.join("app.js"), outside.path().join("alias.js")).unwrap();
    let snapshot = run(&mut store, p);
    assert!(routes(&snapshot).is_empty());
    // Ordinary extraction of the admitted input survives lack of a new proof.
    assert!(snapshot
        .files
        .iter()
        .any(|f| f.path == "app.js" && f.nodes.iter().any(|n| n.name == "marker")));
    fs::remove_file(outside.path().join("alias.js")).unwrap();
    assert_eq!(routes(&run(&mut store, p)).len(), 1);

    let typed = tempfile::tempdir().unwrap();
    let t = typed.path();
    put(t, "package.json", ESM_MANIFEST);
    // The pinned TS grammar accepts this shape as syntax but a declaration
    // file cannot supply an ordinary runtime source declaration here.
    put(t, "router.d.ts", ESM);
    assert!(routes(&run(&mut store, t)).is_empty());
    fs::remove_file(t.join("router.d.ts")).unwrap();
    put(t, "router.ts", ESM);
    assert_eq!(routes(&run(&mut store, t)).len(), 1);
    let alternate = r#"{"compilerOptions":{"baseUrl":".","paths":{"express":["./fake"]}}}"#;
    for name in ["tsconfig.json", "jsconfig.json"] {
        put(t, name, alternate);
        assert!(
            routes(&run(&mut store, t)).is_empty(),
            "alternate compiler config {name}"
        );
        let omitted = IndexOptions {
            excludes: vec![name.into()],
            ..Default::default()
        };
        index(&mut store, t, "sample", &omitted).unwrap();
        assert!(routes(&store.snapshot("sample").unwrap().unwrap()).is_empty());
        fs::remove_file(t.join(name)).unwrap();
        assert_eq!(routes(&run(&mut store, t)).len(), 1);
    }
    let old = store.snapshot("sample").unwrap().unwrap();
    let result = index_with_provenance(&mut store, t, None, "sample", &Default::default(), || {
        fs::write(t.join("tsconfig.json"), alternate)?;
        Ok(serde_json::json!({"origin":"worktree"}))
    });
    assert!(
        format!("{:#}", result.unwrap_err()).contains("Express TypeScript config absence changed")
    );
    assert_eq!(store.snapshot("sample").unwrap().unwrap(), old);
    assert!(routes(&run(&mut store, t)).is_empty());
    // This compiler-specific abstention must not suppress a qualified JS root.
    fs::remove_file(t.join("router.ts")).unwrap();
    put(t, "package.json", CJS_MANIFEST);
    put(t, "app.js", CJS);
    assert_eq!(routes(&run(&mut store, t)).len(), 1);
}

#[test]
fn ordinary_express_held_change_retracts_and_keeps_pinned_view() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("repo");
    put(&p, "package.json", CJS_MANIFEST);
    put(&p, "app.js", CJS);
    let database = dir.path().join("graph.sqlite");
    let mut writer = Store::open(&database).unwrap();
    let before = run(&mut writer, &p);
    assert_eq!(routes(&before).len(), 1);
    let reader = Store::open_read_only(&database).unwrap();
    let pinned = reader.read_view().unwrap();
    let request = LocalIndexRequest::Nodes {
        selector: CatalogNodeSelector::Kind {
            kind: "route".into(),
        },
    };
    let old = serde_json::to_value(pinned.inspect_index("sample", &request).unwrap()).unwrap();
    assert_eq!(old["nodes"].as_array().unwrap().len(), 1);
    let changed = CJS.replace("/api/health", "/api/other1");
    assert_eq!(changed.len(), CJS.len());
    let path = p.join("app.js");
    let previous_mtime = fs::metadata(&path).unwrap().modified().unwrap();
    // The apparent no-op must not publish/reuse the old route after a same-size
    // write in the publisher's final observation boundary.
    let result =
        index_with_provenance(&mut writer, &p, None, "sample", &Default::default(), || {
            fs::write(&path, &changed)?;
            fs::File::open(&path)?.set_modified(previous_mtime)?;
            Ok(serde_json::json!({"origin":"worktree"}))
        });
    assert!(format!("{:#}", result.unwrap_err())
        .contains("Express declaration source changed before publication"));
    assert_eq!(writer.snapshot("sample").unwrap().unwrap(), before);
    let after = run(&mut writer, &p);
    assert_ne!(after.revision, before.revision);
    assert_eq!(
        routes(&after),
        BTreeMap::from([("GET /api/other1".into(), vec![])])
    );
    let mut fresh = Store::memory().unwrap();
    assert_eq!(after.files, run(&mut fresh, &p).files);
    put(
        &p,
        "package.json",
        r#"{"dependencies":{"express":"^4.21.2"}}"#,
    );
    let retracted = run(&mut writer, &p);
    assert!(routes(&retracted).is_empty());
    assert_ne!(retracted.revision, after.revision);
    assert_eq!(retracted.files, run(&mut fresh, &p).files);
    assert_eq!(
        serde_json::to_value(pinned.inspect_index("sample", &request).unwrap()).unwrap(),
        old
    );
    assert!(serde_json::to_value(
        writer
            .read_view()
            .unwrap()
            .inspect_index("sample", &request)
            .unwrap()
    )
    .unwrap()["nodes"]
        .as_array()
        .unwrap()
        .is_empty());
    put(&p, "package.json", CJS_MANIFEST);
    assert_eq!(routes(&run(&mut writer, &p)).len(), 1);
}

#[test]
fn ordinary_express_compiler_owned_source_withholds_new_route() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Artifact {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("repo");
    put(&p, "package.json", CJS_MANIFEST);
    put(&p, "app.js", CJS);
    let mut store = Store::memory().unwrap();
    assert_eq!(routes(&run(&mut store, &p)).len(), 1);
    let artifact = dir.path().join("index.scip");
    fs::write(
        &artifact,
        Artifact {
            docs: vec![Doc {
                path: "app.js".into(),
                text: CJS.into(),
                encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    let report = index(
        &mut store,
        &p,
        "sample",
        &IndexOptions {
            scip: vec![artifact],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(report.revision.starts_with("cg1-scip:"));
    let snapshot = store.snapshot("sample").unwrap().unwrap();
    assert!(routes(&snapshot).is_empty());
    assert_no_derived_raw(&store, "sample", &snapshot);
}
