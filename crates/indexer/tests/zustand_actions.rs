#![cfg(unix)]
use cg_core::{Snapshot, Store};
use std::{collections::BTreeSet, fs, path::Path};

const MANIFEST: &str = "{\"name\":\"t\",\"dependencies\":{\"zustand\":\"^4\"}}\n";
const STORE: &str = "import { create } from 'zustand'\ninterface S { fetchUser(): Promise<void>; reset(): void }\nexport const useStore = create<S>((set, get) => ({\n  fetchUser: async () => { get().reset() },\n  reset: () => set({}),\n}))\n";
const CALLER: &str = "import { useStore } from './store'\nexport async function loginFlow() {\n  const { fetchUser } = useStore.getState()\n  await fetchUser()\n}\nexport function hardReset() {\n  useStore.getState().reset()\n}\n";
const BASIS: &str = "zustand-declared-action";
fn put(d: &Path, p: &str, s: &str) {
    fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
    fs::write(d.join(p), s).unwrap()
}
fn fixture(d: &Path) {
    put(d, "package.json", MANIFEST);
    put(d, "store.ts", STORE);
    put(d, "caller.ts", CALLER);
}
fn read(db: &mut Store, d: &Path) -> Snapshot {
    cg_indexer::index(db, d, "r", &Default::default()).unwrap();
    db.snapshot("r").unwrap().unwrap()
}
type Rel = (String, String, String, u32, u32);
fn relations(s: &Snapshot) -> BTreeSet<Rel> {
    let rows = s.files.iter().flat_map(|f| &f.nodes).collect::<Vec<_>>();
    let mut out = BTreeSet::new();
    for e in s.files.iter().flat_map(|f| &f.edges) {
        if e.metadata["basis"] != BASIS {
            continue;
        }
        let a = rows.iter().find(|r| r.id == e.source).unwrap();
        let b = rows.iter().find(|r| r.id == e.target).unwrap();
        assert_eq!(e.kind, "calls");
        assert_eq!(e.provenance, "heuristic");
        assert_eq!(e.metadata["dispatch"], "possible-virtual");
        assert_eq!(e.metadata["runtimeVerified"], false);
        assert!(out.insert((
            a.name.clone(),
            format!("{}:{}", b.file_path, b.name),
            a.file_path.clone(),
            e.line.unwrap(),
            e.column.unwrap()
        )));
        assert_eq!(
            s.files
                .iter()
                .flat_map(|f| &f.edges)
                .filter(|r| r.kind == "calls"
                    && r.source == e.source
                    && r.target == e.target
                    && r.line == e.line
                    && r.column == e.column)
                .count(),
            1
        );
    }
    out
}
fn triples(s: &Snapshot) -> BTreeSet<(String, String, String)> {
    relations(s)
        .into_iter()
        .map(|(a, b, c, _, _)| (a, b, c))
        .collect()
}
fn expected() -> BTreeSet<Rel> {
    [
        ("loginFlow", "store.ts:fetchUser", "caller.ts", 4, 8),
        ("hardReset", "store.ts:reset", "caller.ts", 7, 2),
        ("fetchUser", "store.ts:reset", "store.ts", 4, 27),
    ]
    .into_iter()
    .map(|(a, b, c, l, k)| (a.into(), b.into(), c.into(), l, k))
    .collect()
}
#[test]
fn literal_exact_action_owner_and_warm_manifest_path() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    fixture(d);
    let mut db = Store::memory().unwrap();
    let first = read(&mut db, d);
    assert_eq!(relations(&first), expected());
    put(d, "decoy.ts", &STORE.replace("useStore", "otherStore"));
    let decoy = read(&mut db, d);
    assert_eq!(
        relations(&decoy)
            .iter()
            .filter(|(_, _, p, _, _)| p == "caller.ts")
            .count(),
        2
    );
    assert!(relations(&decoy).contains(&(
        "fetchUser".into(),
        "decoy.ts:reset".into(),
        "decoy.ts".into(),
        4,
        27
    )));
    put(d, "package.json", "{\"name\":\"t\"}");
    let withdrawn = read(&mut db, d);
    assert_ne!(withdrawn.revision, decoy.revision);
    assert!(relations(&withdrawn).is_empty());
    assert_eq!(withdrawn, read(&mut Store::memory().unwrap(), d));
    for blocked in [
        r#"{"name":"zustand","dependencies":{"zustand":"^4"}}"#,
        r#"{"dependencies":{"zustand":"^4"},"overrides":{"zustand":"5.0.0"}}"#,
        r#"{"dependencies":{"zustand":"^4"},"resolutions":{"zustand":"5.0.0"}}"#,
        r#"{"dependencies":{"zustand":"^4"},"peerDependencies":{"zustand":"^5"}}"#,
        r#"{"dependencies":{"zustand":"^4"},"optionalDependencies":{"zustand":"npm:other@4"}}"#,
        r#"{"dependencies":{"zustand":"^4"},"dependencies":{"zustand":"^4"}}"#,
    ] {
        put(d, "package.json", blocked);
        assert!(relations(&read(&mut db, d)).is_empty(), "{blocked}");
    }
    put(d, "package.json", MANIFEST);
    assert_eq!(read(&mut db, d), decoy);
    fs::remove_file(d.join("decoy.ts")).unwrap();
    assert_eq!(read(&mut db, d), first);
    fs::create_dir(d.join("nested")).unwrap();
    fs::remove_file(d.join("caller.ts")).unwrap();
    put(
        d,
        "nested/caller.ts",
        &CALLER.replace("'./store'", "'../store'"),
    );
    let inherited = read(&mut db, d);
    assert_eq!(relations(&inherited).len(), 3);
    put(d, "nested/package.json", MANIFEST);
    let nested = read(&mut db, d);
    assert_eq!(relations(&nested).len(), 1);
    assert_eq!(nested, read(&mut Store::memory().unwrap(), d));
    put(d, "nested/package.json", "{ malformed");
    assert_eq!(relations(&read(&mut db, d)).len(), 1);
    fs::remove_file(d.join("nested/package.json")).unwrap();
    assert_eq!(read(&mut db, d), inherited);
}
#[test]
fn exact_alias_shadow_arity_escape_and_unrelated_ownership() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    fixture(d);
    let mut db = Store::memory().unwrap();
    let before = read(&mut db, d);
    let all = triples(&before);
    assert_eq!(all.len(), 3);
    put(
        d,
        "store.ts",
        &STORE
            .replace("{ create }", "{ create as build }")
            .replace("create<S>", "build<S>"),
    );
    put(
        d,
        "caller.ts",
        &CALLER
            .replace("{ useStore }", "{ useStore as chosen }")
            .replace("useStore.getState()", "chosen.getState()")
            .replace("{ fetchUser }", "{ fetchUser: load }")
            .replace("await fetchUser()", "await load()"),
    );
    assert_eq!(triples(&read(&mut db, d)), all);
    put(
        d,
        "store.ts",
        &STORE
            .replace("=> ({\n", "=> { return {\n")
            .replace("}))", "}})"),
    );
    put(d, "caller.ts", CALLER);
    assert_eq!(triples(&read(&mut db, d)), all);
    put(d, "store.ts", STORE);
    for (source, want) in [
      (CALLER.replace("const { fetchUser }","let { fetchUser }").replace("await fetchUser()","fetchUser=async()=>{};await fetchUser()"),2),
      (CALLER.replace("useStore.getState().reset()","useStore.getState().reset(1)"),2),
      (CALLER.replace("import { useStore }","import type { useStore }"),1),
      (CALLER.replace("useStore.getState().reset()","useStore.setState({reset:()=>{}});useStore.getState().reset()"),0),
      (CALLER.replace("useStore.getState().reset()","useStore.getState=()=>({fetchUser:async()=>{},reset:()=>{}});useStore.getState().reset()"),0),
    ] {
      put(d,"caller.ts",&source);
      assert_eq!(relations(&read(&mut db,d)).len(),want,"{source}");
    }
    put(d, "caller.ts", CALLER);
    put(
        d,
        "store.ts",
        &STORE.replace(
            "fetchUser: async () => { get().reset() }",
            "fetchUser: async () => { const get=()=>({reset:()=>{}});get().reset() }",
        ),
    );
    assert_eq!(relations(&read(&mut db, d)).len(), 2);
    for source in [
        STORE.replace("reset: () => set({}),", "['reset']:()=>set({}),"),
        STORE.replace("reset: () => set({}),", "...{reset:()=>set({})},"),
        STORE.replace(
            "reset: () => set({})",
            "reset: ()=>{const replace=set;replace({})}",
        ),
        STORE.replace(
            "reset: () => set({}),",
            "__proto__:null, reset:()=>set({}),",
        ),
    ] {
        put(d, "store.ts", &source);
        assert!(relations(&read(&mut db, d)).is_empty(), "{source}");
    }
    put(d, "store.ts", STORE);
    for remote in [
        "import * as other from './store';other.useStore.setState({reset:()=>{}});",
        "export {useStore as indirect} from './store';",
        "import {useStore as other} from './store'; other.setState({reset:()=>{}});",
    ] {
        put(d, "escape.ts", remote);
        assert!(relations(&read(&mut db, d)).is_empty(), "{remote}");
    }
    fs::remove_file(d.join("escape.ts")).unwrap();
    assert_eq!(read(&mut db, d), before);
    // Similar APIs in unrelated imported source are not managed Zustand sites.
    put(
        d,
        "plain.ts",
        "export const unrelated={getState(){return {reset(){}}}};",
    );
    put(d,"plain-use.ts","import {unrelated} from './plain';\nfunction reset(){}\nexport function run(){unrelated.getState().reset()}");
    let plain = read(&mut db, d);
    let nodes = plain
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .collect::<Vec<_>>();
    assert_eq!(relations(&plain), expected());
    assert!(plain.files.iter().flat_map(|f| &f.edges).any(|e| {
        let a = nodes.iter().find(|n| n.id == e.source);
        let b = nodes.iter().find(|n| n.id == e.target);
        e.kind == "calls"
            && e.metadata["basis"] != BASIS
            && a.is_some_and(|n| n.name == "run" && n.file_path == "plain-use.ts")
            && b.is_some_and(|n| n.name == "reset")
    }));
}
#[test]
fn compiler_ownership_and_scoped_rollback() {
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
    struct Index {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path().join("repo");
    fs::create_dir(&d).unwrap();
    fixture(&d);
    for (p, s, want) in [("store.ts", STORE, 0), ("caller.ts", CALLER, 1)] {
        let artifact = tmp.path().join("site.scip");
        fs::write(
            &artifact,
            Index {
                docs: vec![Doc {
                    path: p.into(),
                    text: s.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut db = Store::memory().unwrap();
        cg_indexer::index(
            &mut db,
            &d,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(relations(&db.snapshot("r").unwrap().unwrap()).len(), want);
    }
    let mut db = Store::memory().unwrap();
    let before = read(&mut db, &d);
    let key = cg_indexer::checkout_identity(&d, &fs::File::open(&d).unwrap()).unwrap();
    db.set_provenance(
        "r",
        &before.revision,
        &serde_json::json!({"origin":"worktree","_localCliRoot":key}),
    )
    .unwrap();
    put(
        &d,
        "caller.ts",
        &CALLER.replace("await fetchUser()", "await fetchUser();await fetchUser()"),
    );
    put(
        &d,
        "store.ts",
        &STORE.replace(
            "reset: () => set({})",
            "reset: ()=>{const replace=set;replace({})}",
        ),
    );
    let err = cg_indexer::sync_paths(
        &mut db,
        fs::File::open(&d).unwrap(),
        &d,
        "r",
        &before.revision,
        &["caller.ts".into()],
    )
    .unwrap_err();
    assert!(err.to_string().contains("full"), "{err}");
    assert_eq!(db.snapshot("r").unwrap().unwrap(), before);
    let fresh = read(&mut Store::memory().unwrap(), &d);
    assert_eq!(read(&mut db, &d), fresh);
    assert!(relations(&fresh).is_empty());
}

#[test]
fn literal_internal_setter_cannot_replace_declared_action() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    fixture(d);
    // Ordinary Partial<S> update with a real, declared non-action field. Keep
    // the three existing call coordinates unchanged in both variants.
    let safe = STORE
        .replace("interface S {", "interface S { count: number;")
        .replace(
            "  reset: () => set({}),",
            "  count: 0,\n  reset: () => set({count: 0}),",
        );
    let replaced = safe.replace("set({count: 0})", "set({reset: () => {}})");
    assert_ne!(safe, replaced);
    put(d, "store.ts", &safe);
    put(
        d,
        "decoy.ts",
        "export function reset() {}\nexport async function fetchUser() {}\n",
    );
    put(
        d,
        "caller.ts",
        &format!("{CALLER}\nexport function reset() {{}}\n"),
    );

    // Join the exact raw sites rather than counting only the framework basis:
    // an ordinary resolver must not invent a call to a same-name declaration
    // when the specialized store authority is revoked.
    fn raw_sites(db: &Store) -> Vec<cg_core::Reference> {
        let raw = db.raw_cache("r").unwrap();
        [
            ("caller.ts", "loginFlow", "fetchUser", 4, 8),
            ("caller.ts", "hardReset", "reset", 7, 2),
            ("store.ts", "fetchUser", "reset", 4, 27),
        ]
        .into_iter()
        .map(|(path, owner, name, line, col)| {
            let f = &raw.iter().find(|(_, f)| f.path == path).unwrap().1;
            let mut rows = f.references.iter().filter(|r| {
                r.reference_kind == "calls"
                    && r.reference_name == name
                    && (r.line, r.column) == (line, col)
                    && f.nodes
                        .iter()
                        .any(|n| n.id == r.from_node_id && n.name == owner)
            });
            let r = rows.next().expect("missing exact raw managed site");
            assert!(rows.next().is_none());
            r.clone()
        })
        .collect()
    }
    let mut db = Store::memory().unwrap();
    let before = read(&mut db, d);
    assert_eq!(relations(&before), expected());
    let sites = raw_sites(&db);
    let assert_site_edges = |s: &Snapshot, want: bool| {
        for r in &sites {
            let hits = s
                .files
                .iter()
                .flat_map(|f| &f.edges)
                .filter(|e| {
                    e.kind == "calls"
                        && e.source == r.from_node_id
                        && (e.line, e.column) == (Some(r.line), Some(r.column))
                })
                .collect::<Vec<_>>();
            if want {
                let [e] = hits.as_slice() else {
                    panic!("expected one exact call: {r:?}: {hits:?}")
                };
                let dst = s
                    .files
                    .iter()
                    .flat_map(|f| &f.nodes)
                    .find(|n| n.id == e.target)
                    .unwrap();
                assert_eq!(
                    (dst.file_path.as_str(), dst.name.as_str()),
                    ("store.ts", r.reference_name.as_str())
                );
                assert_eq!(e.metadata["basis"], BASIS);
                assert_eq!(e.metadata["runtimeVerified"], false);
            } else {
                assert!(
                    hits.is_empty(),
                    "replacement must veto all call bases: {r:?}: {hits:?}"
                );
                assert!(
                    s.files.iter().any(|f| f.references.contains(r)),
                    "unresolved raw observation disappeared: {r:?}"
                );
            }
        }
    };
    assert_site_edges(&before, true);
    put(d, "store.ts", &replaced);
    let after = read(&mut db, d);
    assert_ne!(after.revision, before.revision);
    assert_eq!(raw_sites(&db), sites);
    assert_site_edges(&after, false);
    assert!(relations(&after).is_empty());
    assert_eq!(read(&mut Store::memory().unwrap(), d), after);
    assert!(
        !cg_indexer::index(&mut db, d, "r", &Default::default())
            .unwrap()
            .published
    );
    put(d, "store.ts", &safe);
    assert_eq!(read(&mut db, d), before);
    assert_eq!(raw_sites(&db), sites);
    assert_eq!(read(&mut Store::memory().unwrap(), d), before);
    assert!(
        !cg_indexer::index(&mut db, d, "r", &Default::default())
            .unwrap()
            .published
    );
}
