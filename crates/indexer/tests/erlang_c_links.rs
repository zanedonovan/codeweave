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

#[test]
fn arrays_need_a_real_callable_type_literal_binding_and_unshadowed_subscript() {
    let dir = tempdir().unwrap();
    put(
        dir.path(),
        "table.c",
        r#"typedef int fn_t(int);
typedef int (*ptr_t)(int);
typedef int value_t;
static int ok(int n){return n;} static int other(int n){return n;}
static fn_t *good[] = { ok };
static ptr_t casted[] = {[0]=(ptr_t)other};
static int *data[] = {0};
static value_t plain[] = {0};
static const char *noise="typedef int fake(int);";
static fake *fake_array[]={other};
int a(int n){return good[n](n);}
int b(int n){return casted[n](n);}
int bad(int n){return data[n](n)+plain[n](n)+fake_array[n](n);}
int shadow(ptr_t *good,int n){return good[n](n);}
"#,
    );
    let snap = publish(dir.path());
    assert_eq!(
        edges(&snap, "fn-pointer-dispatch"),
        BTreeSet::from([row("a", "table.c", "ok"), row("b", "table.c", "other")])
    );
}

#[test]
fn callback_assignment_uses_receiver_identity_and_source_order() {
    let dir = tempdir().unwrap();
    put(
        dir.path(),
        "slots.c",
        r#"typedef void (*cb)(void);
struct source { cb act; };
struct holder { cb slot; };
static void save(void){}
static void wrong(void){}
static struct source reg={.act=save};
void f(struct holder *a, struct holder *b, struct source *r){
   b->slot();
   a->slot=r->act;
   b->slot();
}
void yes(struct holder *a,struct source *r){a->slot=r->act; a->slot();}
void late(struct holder *a,struct source *r){a->slot(); a->slot=r->act;}
void blocked(struct holder *a,struct source *r,int cond){if(cond)a->slot=r->act; a->slot();}
"#,
    );
    let snap = publish(dir.path());
    assert_eq!(
        edges(&snap, "fn-pointer-dispatch"),
        BTreeSet::from([row("yes", "slots.c", "save")])
    );
}

#[test]
fn local_empty_macro_in_typedef_is_explicit_partial_with_original_coordinates() {
    let good = "#define CONVENTION\ntypedef void (CONVENTION *fn_t)(int);\nvoid use_it(void) {}\n";
    let g = cg_extract::extract("x.c", good, "c").unwrap();
    let d: serde_json::Value = serde_json::from_str(&g.diagnostics[0]).unwrap();
    assert_eq!(
        (
            d["reason"].as_str(),
            d["partial"].as_bool(),
            d["line"].as_u64(),
            d["column"].as_u64()
        ),
        (Some("c_empty_typedef_macro"), Some(true), Some(2), Some(14))
    );
    assert!(g
        .nodes
        .iter()
        .any(|n| n.name == "use_it" && n.start_line == 3));
    for rejected in [
        good.replace("#define CONVENTION", "#define OTHER"),
        good.replace("#define CONVENTION", "#define CONVENTION call"),
        good.replace(
            "#define CONVENTION",
            "#define CONVENTION\n#undef CONVENTION",
        ),
        format!("{good}int ("),
    ] {
        assert!(
            cg_extract::extract("x.c", &rejected, "c").is_err(),
            "{rejected}"
        );
    }
}

#[test]
fn literal_slots_do_not_union_and_mutation_or_escape_disables_an_array() {
    let dir = tempdir().unwrap();
    put(
        dir.path(),
        "slots.c",
        r#"typedef int (*fn_t)(void);
static int left(void){return 1;} static int right(void){return 2;}
static fn_t table[]={left,[1]=right};
static fn_t changed[]={left,right}; static fn_t escaped[]={left,right};
static fn_t *alias=escaped;
int first(void){return table[0]();}
int second(void){return table[1]();}
int unsafe_slot(void){changed[0]=right;return changed[0]();}
int via_other(void){return escaped[0]();}
"#,
    );
    let snap = publish(dir.path());
    assert_eq!(
        edges(&snap, "fn-pointer-dispatch"),
        BTreeSet::from([
            row("first", "slots.c", "left"),
            row("second", "slots.c", "right")
        ])
    );
}

fn pinned(name: &str) -> String {
    let source: serde_json::Value =
        serde_json::from_str(include_str!("../../extract/tests/vitest-cfnptr-sweep.json")).unwrap();
    source["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["file"] == name && f["origin"] == "__tests__/c-fnptr-synthesizer.test.ts")
        .unwrap()["source"]
        .as_str()
        .unwrap()
        .to_string()
}
#[test]
fn scoped_row_projection_matches_literal_header_macros_but_not_unrelated_headers() {
    let dir = tempdir().unwrap();
    for name in ["reg.h", "reg.c", "fn.h", "fn.c"] {
        put(dir.path(), name, &pinned(name));
    }
    let actual = edges(&publish(dir.path()), "fn-pointer-dispatch");
    assert_eq!(
        actual,
        BTreeSet::from([
            row("run", "reg.c", "getCmd"),
            row("run", "reg.c", "setCmd"),
            row("invoke", "fn.c", "absImpl"),
            row("invoke", "fn.c", "lenImpl")
        ])
    );
    put(
        dir.path(),
        "reg.c",
        &pinned("reg.c").replace("#include \"reg.h\"", "/* #include \"reg.h\" */"),
    );
    put(
        dir.path(),
        "fn.c",
        &pinned("fn.c").replace("p->xFunc(x)", "p->zName(x)"),
    );
    assert!(edges(&publish(dir.path()), "fn-pointer-dispatch").is_empty());
}
#[test]
fn conditional_header_requires_both_complete_projections_and_an_includer_flag() {
    let dir = tempdir().unwrap();
    let hdr = pinned("cmds.h");
    put(dir.path(), "cmds.h", &hdr);
    put(dir.path(), "main.c", &pinned("main.c"));
    let snap = publish(dir.path());
    assert_eq!(
        edges(&snap, "fn-pointer-dispatch"),
        BTreeSet::from([row("run", "main.c", "do_a"), row("run", "main.c", "do_b")])
    );
    let g = snap.files.iter().find(|g| g.path == "cmds.h").unwrap();
    assert!(g
        .diagnostics
        .iter()
        .any(|d| d.contains("c_conditional_xmacro_header")));
    put(
        dir.path(),
        "main.c",
        &pinned("main.c").replace("#define DECLARE_TABLE", ""),
    );
    assert!(edges(&publish(dir.path()), "fn-pointer-dispatch").is_empty());
    for bad in [
        hdr.replace("enum cmd_id", "enum cmd_id ++"),
        hdr.replace("cmd_table[] =", "cmd_table[ ="),
        hdr.replace("CMD(C_a,", "CMP(C_a,"),
        format!("{hdr}\nint (;"),
    ] {
        assert!(cg_extract::extract("cmds.h", &bad, "c").is_err());
    }
}

#[cfg(unix)]
#[test]
fn aux_def_revision_is_independent_of_raw_cache_and_respects_census() {
    let dir = tempdir().unwrap();
    for n in ["inc.c", "inc.h", "ops.def"] {
        put(dir.path(), n, &pinned(n));
    }
    let mut store = Store::memory().unwrap();
    let run = |st: &mut Store| {
        let r = index(st, dir.path(), "s", &Default::default()).unwrap();
        (r, st.snapshot("s").unwrap().unwrap())
    };
    let (a, snap) = run(&mut store);
    assert_eq!(a.files, 2);
    assert!(snap
        .files
        .iter()
        .all(|g| g.path != "ops.def" && g.source.is_none()));
    assert_eq!(
        edges(&snap, "fn-pointer-dispatch"),
        BTreeSet::from([row("go", "inc.c", "a_impl"), row("go", "inc.c", "b_impl")])
    );
    put(
        dir.path(),
        "ops.def",
        &pinned("ops.def").replace("b_impl", "a_impl"),
    );
    let (b, snap) = run(&mut store);
    assert_eq!(b.reused, 2);
    assert_ne!(a.revision, b.revision);
    assert_eq!(
        edges(&snap, "fn-pointer-dispatch"),
        BTreeSet::from([row("go", "inc.c", "a_impl")])
    );
    put(dir.path(), ".gitignore", "ops.def\n");
    assert!(edges(&run(&mut store).1, "fn-pointer-dispatch").is_empty());
    fs::remove_file(dir.path().join(".gitignore")).unwrap();
    put(dir.path(), "ops.def", &" ".repeat(512 * 1024 + 1));
    assert!(edges(&run(&mut store).1, "fn-pointer-dispatch").is_empty());
    let outside = tempdir().unwrap();
    put(outside.path(), "outside.def", &pinned("ops.def"));
    fs::remove_file(dir.path().join("ops.def")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("outside.def"),
        dir.path().join("ops.def"),
    )
    .unwrap();
    assert!(edges(&run(&mut store).1, "fn-pointer-dispatch").is_empty());
}

#[test]
fn same_type_macro_tables_keep_object_identity_and_reject_escaped_or_written_tables() {
    let dir = tempdir().unwrap();
    put(dir.path(), "fn.h", &pinned("fn.h"));
    let file = r#"#include "fn.h"
static void left(int *p){} static void right(int *p){}
static struct FuncDef a[]={MKFUNC(l,left)};
static struct FuncDef b[]={MKFUNC(r,right)};
void only_a(int i,int *p){(a[i].xFunc)(p);}
void only_b(int i,int *p){(b[i].xFunc)(p);}
"#;
    put(dir.path(), "table.c", file);
    assert_eq!(
        edges(&publish(dir.path()), "fn-pointer-dispatch"),
        BTreeSet::from([
            row("only_a", "table.c", "left"),
            row("only_b", "table.c", "right")
        ])
    );
    for bad in [
        "void change(int i){a[i].xFunc=right;}",
        "struct FuncDef *copy=a;",
    ] {
        put(dir.path(), "table.c", &format!("{file}{bad}\n"));
        assert_eq!(
            edges(&publish(dir.path()), "fn-pointer-dispatch"),
            BTreeSet::from([row("only_b", "table.c", "right")])
        );
    }
}

#[test]
fn explicit_observer_recomputes_complete_edges_without_worktree_or_prior_synthesized_edges() {
    use cg_indexer::{observe_c_dispatch, CDispatchProgress, IndexOptions};
    let root = tempdir().unwrap();
    put(
        root.path(),
        "cmd.c",
        include_str!("erlang-c-fixtures/cmd.c"),
    );
    for i in 0..32 {
        put(
            root.path(),
            &format!("plain{i}.c"),
            &format!("void f{i}(void) {{}}"),
        );
    }
    put(root.path(), "not_scanned.py", "unrelated = 'hidden marker'");
    let mut store = Store::memory().unwrap();
    index(
        &mut store,
        root.path(),
        "one",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut snap = store.snapshot("one").unwrap().unwrap();
    let canonical = |edges: Vec<_>| {
        let mut rows: Vec<_> = edges
            .iter()
            .map(|e| serde_json::to_string(e).unwrap())
            .collect();
        rows.sort();
        rows
    };
    let published = canonical(
        snap.files
            .iter()
            .flat_map(|f| f.edges.iter())
            .filter(|e| e.metadata["synthesizedBy"] == "fn-pointer-dispatch")
            .cloned()
            .collect(),
    );
    assert_eq!(published.len(), 2);
    // Remove actual worktree and erase all published edges. The replay still
    // needs to *derive* exactly the two full rows, including IDs/site metadata.
    drop(root);
    for f in &mut snap.files {
        f.edges.clear();
    }
    store.replace(&snap).unwrap();
    let before = serde_json::to_value(store.snapshot("one").unwrap()).unwrap();
    let mut frames = vec![];
    let result = observe_c_dispatch(&store, "one", |p| {
        frames.push(p);
        Ok(())
    })
    .unwrap();
    assert_eq!(canonical(result.edges), published);
    assert_eq!(result.revision, snap.revision);
    assert_eq!(result.scanned, 33);
    assert_eq!(
        frames,
        [1, 16, 32, 33].map(|scanned| CDispatchProgress { scanned, total: 33 })
    );
    for p in frames {
        assert_eq!(
            serde_json::to_value(p).unwrap().as_object().unwrap().len(),
            2
        );
    }
    let mut visits = 0;
    let err = observe_c_dispatch(&store, "one", |_| {
        visits += 1;
        anyhow::bail!("stop observing")
    })
    .unwrap_err();
    assert!(err.to_string().contains("stop observing"));
    assert_eq!(visits, 1);
    assert_eq!(
        serde_json::to_value(store.snapshot("one").unwrap()).unwrap(),
        before
    );
}

#[test]
fn explicit_observer_refuses_missing_or_compiler_covered_input_and_external_auxiliary_sources() {
    use cg_indexer::{observe_c_dispatch, IndexOptions};
    let root = tempdir().unwrap();
    let mut store = Store::memory().unwrap();
    put(root.path(), "unrelated.py", "unrelated=True");
    index(&mut store, root.path(), "no-c", &Default::default()).unwrap();
    let r = observe_c_dispatch(&store, "no-c", |_| panic!("non-C progress")).unwrap();
    assert!(r.edges.is_empty());
    assert_eq!(r.scanned, 0);
    assert!(observe_c_dispatch(&store, "absent", |_| panic!("missing repo")).is_err());
    put(
        root.path(),
        "cmd.c",
        include_str!("erlang-c-fixtures/cmd.c"),
    );
    index(&mut store, root.path(), "redacted", &Default::default()).unwrap();
    let r = observe_c_dispatch(&store, "redacted", |_| panic!("redacted progress")).unwrap_err();
    assert!(r.to_string().contains("not retained"));
    index(
        &mut store,
        root.path(),
        "retained",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    let original = store.snapshot("retained").unwrap().unwrap();
    for (flag, message) in [
        (0, "revision disagree"),
        (1, "original overlay"),
        (2, "partial C/C++ input"),
    ] {
        let mut s = original.clone();
        let g = s.files.iter_mut().find(|f| f.path == "cmd.c").unwrap();
        match flag {
            0 => g.content_hash = "bad".into(),
            1 => {
                g.nodes
                    .iter_mut()
                    .find(|n| n.kind == "file")
                    .unwrap()
                    .metadata["scipDocumentHash"] = "document".into()
            }
            _ => g.diagnostics.push("partial".into()),
        }
        store.replace(&s).unwrap();
        let err = observe_c_dispatch(&store, "retained", |_| panic!("unverifiable progress"))
            .unwrap_err();
        assert!(err.to_string().contains(message), "{err}");
    }
    let aux = tempdir().unwrap();
    for name in ["inc.c", "inc.h", "ops.def"] {
        put(aux.path(), name, &pinned(name));
    }
    index(
        &mut store,
        aux.path(),
        "aux",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!store
        .snapshot("aux")
        .unwrap()
        .unwrap()
        .files
        .iter()
        .any(|f| f.path == "ops.def"));
    let mut last = None;
    let r = observe_c_dispatch(&store, "aux", |p| {
        last = Some(p);
        Ok(())
    })
    .unwrap_err();
    assert!(r.to_string().contains("auxiliary C fragment"));
    assert!(!last.is_some_and(|p| p.scanned == p.total));
}

#[test]
fn retained_snapshot_scopes_both_axes_and_preflights_byte_not_character_budgets() {
    use cg_indexer::IndexOptions;
    let root = tempdir().unwrap();
    let foreign = tempdir().unwrap();
    let code = "/*🙂*/ void f(void) {}";
    put(root.path(), "ok.c", code);
    put(root.path(), "large.py", &format!("#{}", "x".repeat(8192)));
    put(
        foreign.path(),
        "secret.c",
        "static int hidden(void){return 1;}",
    );
    let opts = IndexOptions {
        store_source: true,
        ..Default::default()
    };
    let mut store = Store::memory().unwrap();
    index(&mut store, root.path(), "one", &opts).unwrap();
    index(&mut store, foreign.path(), "other", &Default::default()).unwrap();
    let get = |langs: &[&str], per, total| {
        store.retained_snapshot_for_languages("one", langs, per, total)
    };
    assert!(get(&[], 999, 9999).is_err());
    assert!(get(&["c OR 1=1"], 999, 9999).is_err());
    assert!(get(&vec!["c"; 33], 999, 9999).is_err());
    assert!(get(&["c"], code.chars().count(), 9999).is_err());
    assert!(
        get(&["c"], code.len(), code.len()).is_err(),
        "graph bytes separately bounded"
    );
    let r = get(&["c", "cpp"], code.len(), 4096).unwrap().unwrap();
    assert_eq!(r.repo, "one");
    assert_eq!(r.files.len(), 1);
    assert_eq!(r.files[0].path, "ok.c");
    assert_eq!(r.files[0].source.as_deref(), Some(code));
    assert!(get(&["other"], 0, 0).unwrap().unwrap().files.is_empty());
    assert!(store
        .retained_snapshot_for_languages("other", &["c"], 999, 9999)
        .is_err());
}

#[test]
fn explicit_observer_does_not_report_completion_after_a_real_c_macro_scanner_budget_abort() {
    use cg_indexer::{observe_c_dispatch, IndexOptions};
    let root = tempdir().unwrap();
    put(root.path(), "a.c", "void first(void) {}");
    let source = format!("struct X {{int value;}}; /*{}*/", "z".repeat(512 * 1024));
    put(root.path(), "b.c", &source);
    let mut store = Store::memory().unwrap();
    index(
        &mut store,
        root.path(),
        "big",
        &IndexOptions {
            store_source: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut frames = vec![];
    let err = observe_c_dispatch(&store, "big", |p| {
        frames.push((p.scanned, p.total));
        Ok(())
    })
    .unwrap_err();
    assert!(err.to_string().contains("scanner cannot certify"));
    assert_eq!(frames, [(1, 2)]);
}
