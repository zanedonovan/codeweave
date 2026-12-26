//! The exact pinned local SQLite source fixture; no Spanner backend invoked.
use super::*;
use cg_core::Edge;
const BASE: &str = "export class BaseService {\n  start(): void {\n    this.configure();\n  }\n  configure(): void {}\n}\nexport interface Runner {\n  run(): void;\n}\n";
const WORKER: &str = "import { BaseService, Runner } from './base';\n\nexport class WorkerService extends BaseService implements Runner {\n  run(): void {\n    this.start();\n    helper();\n  }\n}\n\nexport function helper(): number {\n  return 42;\n}\n";
const MAIN: &str = "import { WorkerService } from './worker';\n\nexport function main(): void {\n  const w = new WorkerService();\n  w.run();\n}\n";
fn project(root: &Path) {
    for (p, s) in [
        ("src/base.ts", BASE),
        ("src/worker.ts", WORKER),
        ("src/main.ts", MAIN),
    ] {
        put(root, p, s);
    }
}
fn read(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}
fn name<'a>(s: &'a Snapshot, id: &str) -> &'a str {
    let mut nodes = s.files.iter().flat_map(|f| &f.nodes).filter(|n| n.id == id);
    let n = nodes.next().unwrap();
    assert!(nodes.next().is_none());
    &n.qualified_name
}
fn at<'a>(s: &'a Snapshot, path: &str, line: u32, col: u32) -> Vec<(&'a str, &'a Edge)> {
    s.files
        .iter()
        .find(|f| f.path == path)
        .unwrap()
        .edges
        .iter()
        .filter(|e| e.kind == "calls" && e.line == Some(line) && e.column == Some(col))
        .map(|e| (name(s, &e.target), e))
        .collect()
}
fn candidate(s: &Snapshot, path: &str, line: u32, col: u32, target: &str) {
    let rows = at(s, path, line, col);
    assert_eq!(rows.len(), 1, "{path}:{line}:{col} {rows:?}");
    assert_eq!(rows[0].0, target);
    let e = rows[0].1;
    assert_eq!(
        e.metadata,
        serde_json::json!({"basis":"ts-source-declared-receiver","dispatch":"possible-virtual","runtimeVerified":false})
    );
    assert_eq!(e.provenance, "heuristic");
    assert_eq!(e.dispatch_semantics(), Some("possible-virtual"));
}
fn consistent(st: &mut Store, root: &Path) -> Snapshot {
    let s = read(st, root);
    let mut fresh = Store::memory().unwrap();
    let f = read(&mut fresh, root);
    assert_eq!(s.revision, f.revision);
    assert_eq!(s.files, f.files);
    assert!(!index(st, root, "r", &Default::default()).unwrap().published);
    s
}
#[cfg(target_os = "linux")]
#[test]
fn exact_ts_nominal_receiver_occurrences_and_ordinary_calls() {
    let d = tempdir().unwrap();
    project(d.path());
    let mut st = Store::memory().unwrap();
    let s = consistent(&mut st, d.path());
    let separate = tempdir().unwrap();
    project(separate.path());
    let mut portable = Store::memory().unwrap();
    let copy = read(&mut portable, separate.path());
    assert_eq!(s.files, copy.files);
    assert_eq!(s.revision, copy.revision);
    assert!(st.derivation_evidence("r", &s.revision).unwrap().unwrap()["units"].is_null());
    assert_eq!(
        s.files.iter().map(|f| f.references.len()).sum::<usize>(),
        12
    );
    let declarations: Vec<_> = s.files.iter().flat_map(|f| &f.nodes)
        .filter(|n| n.metadata["model"] == "ts-interface-method-signature").collect();
    assert_eq!(declarations.len(), 1);
    assert_eq!(declarations[0].qualified_name, "Runner::run");
    assert_eq!(s.files.iter().map(|f| f.nodes.len()).sum::<usize>(), 14);
    assert!(s.files.iter().all(|f| f.source.is_none()));
    candidate(&s, "src/main.ts", 5, 2, "WorkerService::run");
    candidate(&s, "src/worker.ts", 5, 4, "BaseService::start");
    for (path, line, col, target) in [
        ("src/base.ts", 3, 4, "BaseService::configure"),
        ("src/worker.ts", 6, 4, "helper"),
    ] {
        let rows = at(&s, path, line, col);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, target);
        assert_ne!(rows[0].1.metadata["basis"], "ts-source-declared-receiver");
    }
    for (path, line, col, spelling) in [
        ("src/main.ts", 5, 2, "w.run"),
        ("src/worker.ts", 5, 4, "start"),
    ] {
        let f = s.files.iter().find(|f| f.path == path).unwrap();
        let mut refs = f
            .references
            .iter()
            .filter(|r| r.reference_kind == "calls" && r.line == line && r.column == col);
        let r = refs.next().unwrap();
        assert_eq!(r.reference_name, spelling);
        assert!(refs.next().is_none());
    }
    let r = st
        .query(
            Some("r"),
            "callees",
            &serde_json::json!({"symbol":"main","file":"src/main.ts"}),
        )
        .unwrap();
    assert!(r.to_string().contains("possible-virtual"), "{r}");
    // A competing ordinary free function must not receive the normalized this.start reference.
    let worker = format!("{WORKER}\nexport function start(): void {{}}\n");
    put(d.path(), "src/worker.ts", &worker);
    let edited = consistent(&mut st, d.path());
    candidate(&edited, "src/worker.ts", 5, 4, "BaseService::start");
    put(
        d.path(),
        "src/worker.ts",
        &worker.replace("extends BaseService", ""),
    );
    let edited = consistent(&mut st, d.path());
    assert!(at(&edited, "src/worker.ts", 5, 4).is_empty());
    put(
        d.path(),
        "src/worker.ts",
        &worker.replace(" extends BaseService implements Runner", ""),
    );
    let edited = consistent(&mut st, d.path());
    assert!(at(&edited, "src/worker.ts", 5, 4).is_empty());
    assert!(st
        .derivation_evidence("r", &edited.revision)
        .unwrap()
        .unwrap()["units"]
        .is_null());
    // Restore exact source and its old publication; a new local override wins instead of ancestor.
    let override_ = WORKER.replace("  run(): void {", "  start(): void {}\n  run(): void {");
    put(d.path(), "src/worker.ts", &override_);
    candidate(
        &consistent(&mut st, d.path()),
        "src/worker.ts",
        6,
        4,
        "WorkerService::start",
    );
    put(d.path(), "src/worker.ts", WORKER);
    let restored = consistent(&mut st, d.path());
    assert_eq!(restored.revision, s.revision);
    assert_eq!(restored.files, s.files);
}
#[cfg(target_os = "linux")]
#[test]
fn ts_nominal_module_competitors_and_shadowed_receiver_retract() {
    let d = tempdir().unwrap();
    let root = d.path();
    project(root);
    let mut st = Store::memory().unwrap();
    let original = consistent(&mut st, root);
    // These are physical authority markers; .d.ts may be excluded and an
    // extensionless/dir competitor is not necessarily a graph node.
    for p in [
        "src/worker.d.ts",
        "src/worker.js",
        "src/Worker.ts",
        "src/worker/index.ts",
        "src/tsconfig.json",
        "package.json",
    ] {
        let renamed = p == "src/Worker.ts" && root.join(p).exists();
        if renamed {
            fs::rename(root.join("src/worker.ts"), root.join("src/rename-temp")).unwrap();
            fs::rename(root.join("src/rename-temp"), root.join(p)).unwrap();
        } else {
            put(
                root,
                p,
                if p.ends_with("json") {
                    "{}"
                } else {
                    "export {};"
                },
            );
        }
        let s = consistent(&mut st, root);
        assert!(at(&s, "src/main.ts", 5, 2).is_empty(), "{p}");
        if renamed {
            fs::rename(root.join(p), root.join("src/rename-temp")).unwrap();
            fs::rename(root.join("src/rename-temp"), root.join("src/worker.ts")).unwrap();
        } else {
            fs::remove_file(root.join(p)).unwrap();
        }
        if p.ends_with("/index.ts") {
            fs::remove_dir(root.join("src/worker")).unwrap();
        }
        let restored = consistent(&mut st, root);
        assert_eq!(restored.revision, original.revision, "{p}");
        candidate(&restored, "src/main.ts", 5, 2, "WorkerService::run");
    }
    // Named alias binds the actual exported class, never the alias as a global name.
    put(
        root,
        "src/main.ts",
        &MAIN
            .replace("{ WorkerService }", "{ WorkerService as Worker }")
            .replace("new WorkerService()", "new Worker()"),
    );
    candidate(
        &consistent(&mut st, root),
        "src/main.ts",
        5,
        2,
        "WorkerService::run",
    );
    for source in [
        MAIN.replace("const w", "let w"),
        MAIN.replace("import {", "import type {"),
        MAIN.replace("w.run()", "w.run(1)"),
        MAIN.replace("w.run();", "w.run?.();"),
        MAIN.replace("w.run();", "w.run``;"),
        MAIN.replace("w.run();", "w = new WorkerService();\n  w.run();"),
    ] {
        put(root, "src/main.ts", &source);
        let s = consistent(&mut st, root);
        assert!(!s
            .files
            .iter()
            .find(|f| f.path == "src/main.ts")
            .unwrap()
            .edges
            .iter()
            .any(|e| e.metadata["basis"] == "ts-source-declared-receiver"));
    }
    put(root, "src/main.ts", MAIN);
    let shadow = WORKER.replace(
        "  run(): void {",
        "  private start(): void {}\n  run(): void {",
    );
    put(root, "src/worker.ts", &shadow);
    assert!(at(&consistent(&mut st, root), "src/worker.ts", 6, 4).is_empty());
    put(root, "src/worker.ts", WORKER);
    candidate(
        &consistent(&mut st, root),
        "src/main.ts",
        5,
        2,
        "WorkerService::run",
    );
}
#[cfg(target_os = "linux")]
#[test]
fn ts_nominal_nearest_signature_and_local_declaration_order() {
    let d = tempdir().unwrap();
    let root = d.path();
    project(root);
    let mut st = Store::memory().unwrap();
    let leading = "export class Middle { start(): void {} }\n";
    let good=format!("{leading}export class WorkerService extends Middle {{ run(): void {{ this.start(); }} }}\n");
    put(root, "src/worker.ts", &good);
    let x = consistent(&mut st, root);
    candidate(&x, "src/main.ts", 5, 2, "WorkerService::run");
    let forward=format!("export class WorkerService extends Middle {{ run(): void {{ this.start(); }} }}\n{leading}");
    put(root, "src/worker.ts", &forward);
    let x = consistent(&mut st, root);
    assert!(at(&x, "src/main.ts", 5, 2).is_empty());
    // Explicit incompatible return across a declared override, not just a
    // different (but TypeScript-assignable-to-void) signature.
    let changed_base = BASE
        .replace("start(): void", "start(): string")
        .replace("this.configure();", "return 'base';");
    put(root, "src/base.ts", &changed_base);
    let incompatible = WORKER.replace(
        "  run(): void {",
        "  start(): number { return 1; }\n  run(): void {",
    );
    put(root, "src/worker.ts", &incompatible);
    let x = consistent(&mut st, root);
    assert!(at(&x, "src/main.ts", 5, 2).is_empty());
    assert!(at(&x, "src/worker.ts", 6, 4).is_empty());
    put(root, "src/base.ts", BASE);
    put(root, "src/worker.ts", WORKER);
    let fixed = consistent(&mut st, root);
    candidate(&fixed, "src/main.ts", 5, 2, "WorkerService::run");
    candidate(&fixed, "src/worker.ts", 5, 4, "BaseService::start");
}
#[cfg(not(target_os = "linux"))]
#[test]
fn ts_nominal_without_held_metadata_authority_is_not_qualified() {
    let d = tempdir().unwrap();
    project(d.path());
    let mut st = Store::memory().unwrap();
    let x = read(&mut st, d.path());
    assert!(x
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .all(|e| e.metadata["basis"] != "ts-source-declared-receiver"));
}
#[cfg(target_os = "linux")]
#[test]
fn ts_nominal_opaque_module_spelling_and_compiler_authority_abstain() {
    use std::os::unix::fs::symlink;
    let d = tempdir().unwrap();
    let root = d.path();
    project(root);
    let mut st = Store::memory().unwrap();
    symlink("base.ts", root.join("src/base.d.ts")).unwrap();
    let s = consistent(&mut st, root);
    assert!(at(&s, "src/main.ts", 5, 2).is_empty());
    assert!(at(&s, "src/worker.ts", 5, 4).is_empty());
    fs::remove_file(root.join("src/base.d.ts")).unwrap();
    // Actual source-bearing synthetic SCIP ownership control (not an official compiler output).
    fn var(mut n: usize) -> Vec<u8> {
        let mut b = vec![];
        while n >= 128 {
            b.push((n as u8 & 127) | 128);
            n >>= 7;
        }
        b.push(n as u8);
        b
    }
    fn msg(k: usize, b: &[u8]) -> Vec<u8> {
        let mut out = var((k << 3) | 2);
        out.extend(var(b.len()));
        out.extend(b);
        out
    }
    for (path, text) in [
        ("src/main.ts", MAIN),
        ("src/worker.ts", WORKER),
        ("src/base.ts", BASE),
    ] {
        let mut doc = msg(1, path.as_bytes());
        doc.extend(msg(5, text.as_bytes()));
        doc.extend([48, 1]);
        let artifact = root.join("actual-owned.scip");
        fs::write(&artifact, msg(2, &doc)).unwrap();
        let mut options = cg_indexer::IndexOptions::default();
        options.scip.push(artifact.clone());
        options.no_scip_guard = true;
        index(&mut st, root, "r", &options).unwrap();
        let s = st.snapshot("r").unwrap().unwrap();
        let relevant = if path == "src/main.ts" {
            vec![("src/main.ts", 5, 2)]
        } else {
            vec![("src/main.ts", 5, 2), ("src/worker.ts", 5, 4)]
        };
        for (f, l, c) in relevant {
            assert!(
                at(&s, f, l, c)
                    .iter()
                    .all(|(_, e)| e.metadata["basis"] != "ts-source-declared-receiver"),
                "{path}"
            );
        }
        fs::remove_file(artifact).unwrap();
        let mut un = cg_indexer::IndexOptions::default();
        un.no_scip_guard = true;
        index(&mut st, root, "r", &un).unwrap();
        candidate(
            &st.snapshot("r").unwrap().unwrap(),
            "src/main.ts",
            5,
            2,
            "WorkerService::run",
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn ts_nominal_transitive_owner_and_type_only_contract_remain_exact() {
    // All variants are ordinary TypeScript source. The published call links
    // are conservative possible-virtual evidence, not compiler or runtime
    // dispatch claims.
    const ROOT_BASE: &str = "export class Base {\n  run(): void {}\n}\n";
    const ROOT_NUMBER: &str = "export class Base {\n  run(): number { return 1; }\n}\n";
    const MIDDLE: &str =
        "import { Base as Parent } from '../core/base';\nexport class Middle extends Parent {}\n";
    const CONTRACT: &str = "export interface Runner { run(): void; }\n";
    const LEAF: &str = "import { Middle } from './middle';\nimport type { Runner as Contract } from '../contracts/runner';\n\nexport class Worker extends Middle implements Contract {\n  start(): void {\n    this.run();\n  }\n}\n";
    const ENTRY: &str = "import { Worker } from './services/worker';\n\nexport function main(): void {\n  const w = new Worker();\n  w.run();\n}\n";
    let d = tempdir().unwrap();
    let root = d.path();
    for (p, s) in [
        ("src/core/base.ts", ROOT_BASE),
        ("src/services/middle.ts", MIDDLE),
        ("src/contracts/runner.ts", CONTRACT),
        ("src/services/worker.ts", LEAF),
        ("src/main.ts", ENTRY),
        // Same exported class/method spelling; not the source-imported base.
        ("src/decoy/base.ts", ROOT_BASE),
    ] {
        put(root, p, s);
    }
    let sites = [
        ("src/main.ts", 5, 2, "w.run", "main"),
        ("src/services/worker.ts", 6, 4, "run", "Worker::start"),
    ];
    let raw = |snapshot: &Snapshot| {
        for (path, line, col, spelling, caller) in sites {
            let f = snapshot.files.iter().find(|f| f.path == path).unwrap();
            let refs = f
                .references
                .iter()
                .filter(|r| r.reference_kind == "calls" && r.line == line && r.column == col)
                .collect::<Vec<_>>();
            assert_eq!(refs.len(), 1, "{path}:{line}:{col}");
            assert_eq!(refs[0].reference_name, spelling);
            assert_eq!(name(snapshot, &refs[0].from_node_id), caller);
        }
    };
    let qualified = |db: &Store, snapshot: &Snapshot| {
        raw(snapshot);
        for (path, line, col, _, caller) in sites {
            candidate(snapshot, path, line, col, "Base::run");
            let rows = at(snapshot, path, line, col);
            let e = rows[0].1;
            let target = snapshot
                .files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .unwrap();
            assert_eq!(target.file_path, "src/core/base.ts");
            assert_eq!(name(snapshot, &e.source), caller);
            let response = db
                .query(
                    Some("r"),
                    "callees",
                    &serde_json::json!({"symbol":caller,"file":path,"depth":1}),
                )
                .unwrap();
            assert!(
                response["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|n| { n["id"] == e.target && n["filePath"] == "src/core/base.ts" }),
                "{response}"
            );
            assert!(
                response["edges"].as_array().unwrap().iter().any(|edge| {
                    edge["to"]["id"] == e.target
                        && edge["kind"] == "calls"
                        && edge["semantics"] == "possible-virtual"
                        && edge["provenance"] == "heuristic"
                        && edge["line"] == line
                        && edge["column"] == col
                }),
                "{response}"
            );
        }
    };
    let mut st = Store::memory().unwrap();
    let first = consistent(&mut st, root);
    qualified(&st, &first);
    assert!(first.files.iter().all(|f| f.source.is_none()));

    // TypeScript allows a method returning a value to satisfy a void-returning
    // interface. This source-only nominal profile deliberately needs an exact
    // contract return signature, so both inherited receiver links are withheld.
    // The raw lexical observations remain; no same-name fallback may replace
    // either one, including an identically spelled unrelated Base::run.
    put(root, "src/core/base.ts", ROOT_NUMBER);
    let mismatched = consistent(&mut st, root);
    assert_ne!(mismatched.revision, first.revision);
    raw(&mismatched);
    for (path, line, col, _, caller) in sites {
        assert!(
            at(&mismatched, path, line, col).is_empty(),
            "{path}:{line}:{col}"
        );
        let response = st
            .query(
                Some("r"),
                "callees",
                &serde_json::json!({"symbol":caller,"file":path,"depth":1}),
            )
            .unwrap();
        assert!(
            !response["edges"].as_array().unwrap().iter().any(|edge| {
                edge["kind"] == "calls" && edge["line"] == line && edge["column"] == col
            }),
            "{response}"
        );
    }

    put(root, "src/core/base.ts", ROOT_BASE);
    let restored = consistent(&mut st, root);
    assert_eq!(restored, first);
    qualified(&st, &restored);
}
