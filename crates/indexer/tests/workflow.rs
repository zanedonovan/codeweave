use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{census, index, IndexOptions};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
fn put(root: &Path, path: &str, data: impl AsRef<[u8]>) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}
fn edge(s: &Snapshot, src: &str, dst: &str, kind: &str) -> bool {
    let ids: Vec<_> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name == src)
        .map(|n| &n.id)
        .collect();
    let targets: Vec<_> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.name == dst)
        .map(|n| &n.id)
        .collect();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .any(|e| e.kind == kind && ids.contains(&&e.source) && targets.contains(&&e.target))
}
#[test]
fn incremental_rebind_and_purge_without_source_retention() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    put(
        d.path(),
        "app.py",
        "from helper import run as invoke\n\ndef start():\n    return invoke()\n",
    );
    put(d.path(), "helper.py", "def run():\n    return 17\n");
    let o = IndexOptions::default();
    let r = index(&mut st, d.path(), "app", &o).unwrap();
    assert_eq!((r.extracted, r.files), (2, 2));
    let s = st.snapshot("app").unwrap().unwrap();
    assert!(edge(&s, "start", "run", "calls"), "{s:?}");
    assert!(s.files.iter().all(|f| f.source.is_none()));
    let r2 = index(&mut st, d.path(), "app", &o).unwrap();
    assert_eq!((r2.published, r2.extracted, r2.reused), (false, 0, 2));
    fs::remove_file(d.path().join("helper.py")).unwrap();
    put(d.path(), "unrelated.py", "def run():\n    return 2\n");
    let r3 = index(&mut st, d.path(), "app", &o).unwrap();
    assert_eq!((r3.reused, r3.extracted, r3.deleted), (1, 1, 1));
    let s = st.snapshot("app").unwrap().unwrap();
    assert!(!edge(&s, "start", "run", "calls"));
    assert!(st
        .raw_cache("app")
        .unwrap()
        .iter()
        .all(|(_, f)| f.path != "helper.py" && f.source.is_none()));
    let mut opts = IndexOptions {
        store_source: true,
        ..Default::default()
    };
    index(&mut st, d.path(), "app", &opts).unwrap();
    assert!(st
        .snapshot("app")
        .unwrap()
        .unwrap()
        .files
        .iter()
        .all(|f| f.source.is_some()));
    opts.store_source = false;
    index(&mut st, d.path(), "app", &opts).unwrap();
    assert!(st
        .snapshot("app")
        .unwrap()
        .unwrap()
        .files
        .iter()
        .all(|f| f.source.is_none()));
}
#[test]
fn census_ignores_nested_rules_excludes_and_symlinks() {
    let d = tempdir().unwrap();
    let external = tempdir().unwrap();
    put(external.path(), "secret.py", "SECRET=1");
    for p in [
        "src/a.rs",
        "src/excluded.rs",
        "src/skip.rs",
        "skipdir/a.rs",
        "node_modules/app.js",
        "tests/test_public.py",
        "fixtures/example.py",
        "ignored/keep.ts",
        "vendor/a.ts",
    ] {
        put(d.path(), p, "");
    }
    put(d.path(), ".gitignore", "skipdir/\nignored/\n");
    put(d.path(), "src/.gitignore", "skip.rs\n");
    put(
        d.path(),
        "spannercg.json",
        r#"{"include":["ignored/keep.ts"],"exclude":["vendor/","**/excluded.rs"]}"#,
    );
    #[cfg(unix)]
    std::os::unix::fs::symlink(external.path(), d.path().join("external")).unwrap();
    let c = census(d.path(), &[]).unwrap();
    assert_eq!((c.total_files, c.total_test, c.total_fixture), (4, 1, 1));
    assert_eq!(c.recommended_excludes, vec!["**/fixtures/"]);
    let c = census(d.path(), &["fixtures/".into()]).unwrap();
    assert_eq!(c.total_files, 3);
}
#[test]
fn go_pkg_scope_and_go_mod_keys_not_same_named_external() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    put(
        d.path(),
        "go.mod",
        "module example.invalid/fixture\n\ngo 1.24\n",
    );
    put(
        d.path(),
        "pkg/service.go",
        "package pkg\nfunc Work() int { return 1 }\n",
    );
    put(d.path(),"cli/job.go","package cli\nimport alias \"example.invalid/fixture/pkg\"\nfunc Job() int { return alias.Work() }\n");
    index(&mut st, d.path(), "go", &Default::default()).unwrap();
    assert!(edge(
        &st.snapshot("go").unwrap().unwrap(),
        "Job",
        "Work",
        "calls"
    ));
    put(d.path(), "go.mod", "module somewhere.invalid/different\n");
    let r = index(&mut st, d.path(), "go", &Default::default()).unwrap();
    assert!(r.published);
    assert_eq!(r.extracted, 0);
    assert!(!edge(
        &st.snapshot("go").unwrap().unwrap(),
        "Job",
        "Work",
        "calls"
    ));
}

// A tiny independently encoded SCIP document fixture, not a compiler run.
// Numbered fields mirror scip.proto; uses packed (old) and typed (new) ranges.
fn var(mut n: usize) -> Vec<u8> {
    let mut o = vec![];
    while n > 127 {
        o.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    o.push(n as u8);
    o
}
fn field(tag: usize, b: &[u8]) -> Vec<u8> {
    [var(tag * 8 + 2), var(b.len()), b.to_vec()].concat()
}
fn num(tag: usize, n: usize) -> Vec<u8> {
    [var(tag * 8), var(n)].concat()
}
fn occ(l: usize, c: usize, e: usize, key: &str, def: bool, typed: bool) -> Vec<u8> {
    let r = if typed {
        field(8, &[num(1, l), num(2, c), num(3, e)].concat())
    } else {
        field(1, &[var(l), var(c), var(e)].concat())
    };
    field(
        2,
        &[r, field(2, key.as_bytes()), num(3, def as usize)].concat(),
    )
}
const KEY: &str = "scip-python pip local 1 module/run().";
fn doc(path: &str, occs: &[Vec<u8>], src: Option<&str>) -> Vec<u8> {
    let mut d = field(1, path.as_bytes());
    for x in occs {
        d.extend(x);
    }
    d.extend(num(6, 1));
    if let Some(s) = src {
        d.extend(field(5, s.as_bytes()));
    }
    field(2, &d)
}
fn matching_ref(f: &GraphFile, kind: &str) -> bool {
    f.references
        .iter()
        .any(|r| r.scip_symbol.as_deref() == Some(KEY) && r.reference_kind == kind)
}
#[test]
fn scip_identity_call_vs_value_guard_and_rollback() {
    let d = tempdir().unwrap();
    let input = tempdir().unwrap();
    let artifact = input.path().join("index.scip");
    let mut st = Store::memory().unwrap();
    let provider = "def run():\n    return 1\n";
    let client = "def call():\n    return run()\n\ndef value():\n    return run\n";
    put(d.path(), "lib.py", provider);
    put(d.path(), "user.py", client);
    let bin = [
        doc("lib.py", &[occ(0, 4, 7, KEY, true, true)], None),
        doc(
            "user.py",
            &[
                occ(1, 11, 14, KEY, false, false),
                occ(4, 11, 14, KEY, false, true),
            ],
            Some(client),
        ),
    ]
    .concat();
    fs::write(&artifact, &bin).unwrap();
    let o = IndexOptions {
        scip: vec![artifact.clone()],
        ..Default::default()
    };
    let r = index(&mut st, d.path(), "demo", &o).unwrap();
    assert_eq!(
        (r.scip.covered_files, r.scip.definitions, r.scip.references),
        (2, 1, 2)
    );
    let s = st.snapshot("demo").unwrap().unwrap();
    let api = s.files.iter().find(|f| f.path == "lib.py").unwrap();
    assert!(api
        .nodes
        .iter()
        .any(|n| n.scip_symbol.as_deref() == Some(KEY)));
    let user = s.files.iter().find(|f| f.path == "user.py").unwrap();
    assert!(matching_ref(user, "calls"));
    assert!(matching_ref(user, "references"));
    let old = s.revision;
    fs::write(
        &artifact,
        doc("lib.py", &[occ(0, 4, 7, KEY, true, true)], None),
    )
    .unwrap();
    assert!(index(&mut st, d.path(), "demo", &o).is_err());
    assert_eq!(st.revision("demo").unwrap(), Some(old.clone()));
    fs::write(&artifact, &bin).unwrap();
    assert!(index(&mut st, d.path(), "demo", &Default::default()).is_err());
    put(d.path(), "lib.py", "def run():\n    return 99\n");
    assert!(index(&mut st, d.path(), "demo", &o).is_err());
    assert_eq!(st.revision("demo").unwrap(), Some(old.clone()));
    fs::write(&artifact, [0xff, 0xff]).unwrap();
    assert!(index(&mut st, d.path(), "demo", &o).is_err());
    assert_eq!(st.revision("demo").unwrap(), Some(old));
    let r = index(
        &mut st,
        d.path(),
        "demo",
        &IndexOptions {
            no_scip_guard: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(r.published);
    assert_eq!(r.scip.definitions, 0);
}
#[test]
fn explicit_parse_tolerance_does_not_skip_scip_owned_sources() {
    let d=tempdir().unwrap();
    let input=tempdir().unwrap();
    let artifact=input.path().join("index.scip");
    let mut store=Store::memory().unwrap();
    put(d.path(),"lib.py","def run():\n    return 1\n");
    put(d.path(),"good.py","def good():\n    return 2\n");
    fs::write(&artifact,doc("lib.py",&[occ(0,4,7,KEY,true,true)],None)).unwrap();
    let options=IndexOptions { scip:vec![artifact], allow_parse_errors:true, ..Default::default() };
    let before=index(&mut store,d.path(),"r",&options).unwrap();
    put(d.path(),"lib.py","def run(\n    this is { not valid python\n");
    let error=index(&mut store,d.path(),"r",&options).unwrap_err();
    assert!(format!("{error:#}").contains("parse tree contains syntax errors"));
    assert_eq!(store.revision("r").unwrap(),Some(before.revision));
}

#[test]
fn source_free_local_repo_cross_repository_scip_binding_facts() {
    let a = tempdir().unwrap();
    let b = tempdir().unwrap();
    let tmp = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    put(a.path(), "provider.py", "def run():\n    return 17\n");
    put(b.path(), "consumer.py", "def use():\n    return run()\n");
    let pa = tmp.path().join("a.scip");
    let pb = tmp.path().join("b.scip");
    fs::write(
        &pa,
        doc("provider.py", &[occ(0, 4, 7, KEY, true, true)], None),
    )
    .unwrap();
    fs::write(
        &pb,
        doc("consumer.py", &[occ(1, 11, 14, KEY, false, true)], None),
    )
    .unwrap();
    for (repo, root, scip) in [("provider", a.path(), pa), ("client", b.path(), pb)] {
        index(
            &mut st,
            root,
            repo,
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
    }
    let p = st.snapshot("provider").unwrap().unwrap();
    let c = st.snapshot("client").unwrap().unwrap();
    assert!(p.files[0]
        .nodes
        .iter()
        .any(|n| n.scip_symbol.as_deref() == Some(KEY)));
    assert!(matching_ref(&c.files[0], "calls"));
}
#[test]
fn rust_analyzer_real_binary_artifact_matches_ast_and_call() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rust-compiler");
    let mut store = Store::memory().unwrap();
    let rep = index(
        &mut store,
        &root,
        "ra",
        &IndexOptions {
            scip: vec![root.join("graph.scip")],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(rep.scip.covered_files, 2);
    assert!(rep.scip.definitions >= 2);
    let q = store
        .query(
            Some("ra"),
            "callees",
            &serde_json::json!({"symbol":"invoice"}),
        )
        .unwrap();
    let s = q.to_string();
    assert!(
        s.contains("subtotal")
            && s.contains(r#""provenance":"scip""#)
            && s.contains(r#""kind":"calls""#),
        "{q:#}"
    );
}

#[test]
fn no_graph_wide_naked_name_or_nested_internals() {
    let d = tempdir().unwrap();
    let mut st = Store::memory().unwrap();
    put(
        d.path(),
        "unused.ts",
        "export function hidden() { return 1; }\n",
    );
    put(
        d.path(),
        "other.ts",
        "export function wrapper() { function inner() { return 2; } return inner(); }\n",
    );
    put(d.path(),"app.ts","import { wrapper } from './other';\nexport function run() { hidden(); return wrapper(); }\n");
    index(&mut st, d.path(), "ctx", &Default::default()).unwrap();
    let s = st.snapshot("ctx").unwrap().unwrap();
    assert!(edge(&s, "run", "wrapper", "calls"));
    assert!(!edge(&s, "run", "hidden", "calls"));
    assert!(edge(&s, "wrapper", "inner", "calls"));
}

#[test]
fn explicit_embedded_repo_opt_in_never_resurfaces_worktree_or_dependencies() {
    let d = tempdir().unwrap();
    put(d.path(), ".gitignore", "hidden/\n");
    put(
        d.path(),
        "spannercg.json",
        r#"{"includeIgnored":["hidden/"]}"#,
    );
    put(d.path(), "hidden/loose.py", "def loose(): pass\n");
    fs::create_dir_all(d.path().join("hidden/good/.git")).unwrap();
    put(d.path(), "hidden/good/.gitignore", "skip.py\n");
    put(d.path(), "hidden/good/a.py", "def good(): pass\n");
    put(d.path(), "hidden/good/skip.py", "def skip(): pass\n");
    put(
        d.path(),
        "hidden/wt/.git",
        "gitdir: ../../.git/worktrees/copy\n",
    );
    put(d.path(), "hidden/wt/a.py", "def skip(): pass\n");
    fs::create_dir_all(d.path().join("node_modules/vendor/.git")).unwrap();
    put(
        d.path(),
        "node_modules/vendor/a.py",
        "def skipped(): pass\n",
    );
    assert_eq!(census(d.path(), &[]).unwrap().total_files, 1);
}

#[test]
fn kotlin_receiver_needs_a_lexical_binding_and_unique_member() {
    let dir = tempdir().unwrap();
    // Two unrelated classes with the same method. Sources are not persisted.
    put(
        dir.path(),
        "sample.kt",
        r#"package demo
class WidgetK {
    fun render() {}
}
class Other {
    fun render() {}
}
class Overloaded {
    fun render() {}
    fun render(n: Int) {}
}
fun inspect(arg: Other) {
    val w = WidgetK()
    w.render()
    if (true) {
        val w = Other()
        w.render()
    }
    arg.render()
    val guessed = factory()
    guessed.render()
    var mutable = WidgetK()
    mutable.render()
    run { w -> w.render() }
    val twice = Overloaded()
    twice.render()
}
fun second() {
    w.render()
}
fun explicit() {
    val result: Other = produce()
    result.render()
}
fun array(vararg args: Other) {
    args.render()
}
"#,
    );
    let mut store = Store::memory().unwrap();
    index(&mut store, dir.path(), "k", &Default::default()).unwrap();
    let f = store.snapshot("k").unwrap().unwrap().files.remove(0);
    assert!(f.source.is_none());
    let mut got = f
        .edges
        .iter()
        .filter(|e| e.kind == "calls")
        .filter_map(|e| {
            let target = f
                .nodes
                .iter()
                .find(|n| n.id == e.target && n.name == "render")?;
            assert_eq!(e.metadata["basis"], "local-static-receiver");
            Some((e.line.unwrap(), target.qualified_name.as_str()))
        })
        .collect::<Vec<_>>();
    got.sort_unstable();
    assert_eq!(
        got,
        vec![
            (14, "demo::WidgetK::render"),
            (17, "demo::Other::render"),
            (19, "demo::Other::render"),
            (33, "demo::Other::render")
        ]
    );
}

#[test]
fn go_compiler_call_sites_are_not_function_values_or_type_conversions() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/go-compiler");
    let mut store = Store::memory().unwrap();
    let result = index(
        &mut store,
        &dir,
        "go-scip",
        &IndexOptions {
            scip: vec![dir.join("graph.scip")],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(result.scip.covered_files, 1);
    let snap = store.snapshot("go-scip").unwrap().unwrap();
    let file = &snap.files[0];
    let prefix = "scip-go gomod example.invalid/invocations v1.2.3 `example.invalid/invocations`/";
    for (name, descriptor) in [
        ("Token", "Token#"),
        ("Wallet", "Wallet#"),
        ("Pay", "Wallet#Pay()."),
        ("Number", "Token#Number()."),
        ("Value", "Value()."),
        ("Scalar", "Scalar()."),
        ("Callback", "Callback."),
        ("Callbacks", "Callbacks."),
    ] {
        let mut rows = file.nodes.iter().filter(|n| n.name == name);
        let row = rows.next().unwrap();
        assert!(rows.next().is_none(), "{name}");
        assert_eq!(
            row.scip_symbol.as_deref(),
            Some(format!("{prefix}{descriptor}").as_str())
        );
    }

    let refs = |owner: &str, kind: &str| {
        let n = file.nodes.iter().find(|n| n.name == owner).unwrap();
        let mut names = file
            .references
            .iter()
            .filter(|r| {
                r.from_node_id == n.id && r.reference_kind == kind && r.scip_symbol.is_some()
            })
            .map(|r| r.reference_name.as_str())
            .collect::<Vec<_>>();
        names.sort_unstable();
        names
    };
    for (owner, mut wanted) in [
        ("Typed", vec!["Value", "Number"]),
        ("Commented", vec!["Scalar"]),
        ("Wrapped", vec!["Scalar"]),
        ("Method", vec!["Pay"]),
        ("Pass", vec!["Take"]),
        ("Capture", vec![]),
        ("Instantiate", vec![]),
        ("Indirect", vec![]),
        ("Convert", vec![]),
    ] {
        wanted.sort_unstable();
        assert_eq!(refs(owner, "calls"), wanted, "{owner}");
    }
    for (owner, value) in [
        ("Typed", "Token"),
        ("Pass", "Scalar"),
        ("Capture", "Scalar"),
        ("Instantiate", "Value"),
        ("Indirect", "Callback"),
        ("Convert", "Token"),
    ] {
        assert!(
            refs(owner, "references").contains(&value),
            "{owner} should reference (not call) {value}"
        );
    }
}
