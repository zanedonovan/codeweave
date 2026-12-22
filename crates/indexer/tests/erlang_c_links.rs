use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const INPUTS: &[(&str, &str)] = &[
    (
        "worker_behaviour.erl",
        include_str!("erlang-c-fixtures/worker_behaviour.erl"),
    ),
    (
        "worker_a.erl",
        include_str!("erlang-c-fixtures/worker_a.erl"),
    ),
    (
        "worker_b.erl",
        include_str!("erlang-c-fixtures/worker_b.erl"),
    ),
    (
        "freeloader.erl",
        include_str!("erlang-c-fixtures/freeloader.erl"),
    ),
    ("runner.erl", include_str!("erlang-c-fixtures/runner.erl")),
    ("cmd.c", include_str!("erlang-c-fixtures/cmd.c")),
];
fn put(p: &Path, n: &str, s: &str) {
    fs::write(p.join(n), s).unwrap()
}
fn publish(dir: &Path) -> Snapshot {
    let mut store = Store::memory().unwrap();
    index(&mut store, dir, "s", &Default::default()).unwrap();
    store.snapshot("s").unwrap().unwrap()
}
fn edges(snapshot: &Snapshot, pass: &str) -> BTreeSet<(String, String, String)> {
    let ids = snapshot
        .files
        .iter()
        .flat_map(|g: &GraphFile| g.nodes.iter())
        .map(|n| (&n.id, (&n.name, &n.file_path)))
        .collect::<BTreeMap<_, _>>();
    snapshot
        .files
        .iter()
        .flat_map(|g| g.edges.iter())
        .filter(|e| e.metadata["synthesizedBy"] == pass)
        .map(|e| {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            assert!(e.column.is_some());
            assert!(e.line.is_some());
            assert!(e.metadata["registeredAt"]
                .as_str()
                .unwrap()
                .ends_with(&format!(":{}", e.line.unwrap())));
            let (src, _) = ids[&e.source];
            let (target, file) = ids[&e.target];
            (src.clone(), file.clone(), target.clone())
        })
        .collect()
}
fn row(a: &str, b: &str, c: &str) -> (String, String, String) {
    (a.into(), b.into(), c.into())
}
#[test]
fn original_gated_otp_callbacks_and_c_positional_dispatch() {
    let dir = tempdir().unwrap();
    for (n, s) in INPUTS {
        put(dir.path(), n, s)
    }
    let snapshot = publish(dir.path());
    let otp = edges(&snapshot, "erlang-behaviour");
    assert_eq!(
        otp,
        BTreeSet::from([
            row("dispatch", "worker_a.erl", "handle_thing"),
            row("dispatch", "worker_b.erl", "handle_thing"),
            row("run", "worker_a.erl", "handle_thing"),
            row("run", "worker_b.erl", "handle_thing")
        ])
    );
    assert_eq!(
        edges(&snapshot, "fn-pointer-dispatch"),
        BTreeSet::from([
            row("run_builtin", "cmd.c", "cmd_add"),
            row("run_builtin", "cmd.c", "cmd_rm")
        ])
    );
}
#[test]
fn same_name_ambiguity_unexported_arity_and_shadowed_receiver_never_bridge() {
    let dir = tempdir().unwrap();
    for (n, s) in INPUTS {
        put(dir.path(), n, s)
    }
    put(
        dir.path(),
        "other.erl",
        "-module(other).\n-callback handle_thing(term()) -> ok.\n",
    );
    put(
        dir.path(),
        "trap.c",
        r#"struct cb { int (*action)(int); };
struct other { int (*action)(int); };
static int hit(int x) {return x;}
static struct cb valid = { .action = hit };
int same(struct other *p, int x) {return p->action(x);}
int shadow(struct cb *p, int x) {{ struct other *p; return p->action(x); }}
int good(struct cb *p, int x) {return p->action(x);}
"#,
    );
    let snap = publish(dir.path());
    assert!(edges(&snap, "erlang-behaviour").is_empty());
    let c = edges(&snap, "fn-pointer-dispatch");
    assert!(c.contains(&row("good", "trap.c", "hit")));
    assert!(!c.iter().any(|x| x.0 == "shadow" || x.0 == "same"));
}

#[test]
fn duplicate_implementation_module_identity_is_not_two_real_targets() {
    let dir = tempdir().unwrap();
    for (name, src) in INPUTS {
        put(dir.path(), name, src);
    }
    put(
        dir.path(),
        "worker_a_copy.erl",
        include_str!("erlang-c-fixtures/worker_a.erl"),
    );
    let snap = publish(dir.path());
    let got = edges(&snap, "erlang-behaviour");
    assert_eq!(
        got,
        BTreeSet::from([
            row("dispatch", "worker_b.erl", "handle_thing"),
            row("run", "worker_b.erl", "handle_thing")
        ])
    );
    for e in snap.files.iter().flat_map(|f| &f.edges).filter(|e| {
        matches!(
            e.metadata["synthesizedBy"].as_str(),
            Some("erlang-behaviour" | "fn-pointer-dispatch")
        )
    }) {
        assert_eq!(e.metadata["registeredAt"], e.metadata["dispatchAt"]);
    }
}
