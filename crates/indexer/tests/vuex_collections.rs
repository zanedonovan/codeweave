use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
const STORE: &str = include_str!("fixtures/vuex_collections/store.json");
const PLAIN: &str = include_str!("fixtures/vuex_collections/plain.json");
fn seed(root: &Path, json: &str) {
    for (p, s) in serde_json::from_str::<BTreeMap<String, String>>(json).unwrap() {
        fs::write(root.join(p), s).unwrap()
    }
}
fn snap(root: &Path, db: &mut Store) -> Snapshot {
    index(db, root, "app", &IndexOptions::default()).unwrap();
    db.snapshot("app").unwrap().unwrap()
}
fn graph(s: &Snapshot) -> BTreeSet<(String, String, String, String, String)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<BTreeMap<_, _>>();
    let mut result = BTreeSet::new();
    for e in s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "calls")
    {
        let (a, b) = (nodes[&e.source], nodes[&e.target]);
        let tag = e.metadata["synthesizedBy"].as_str().unwrap_or("");
        if tag == "vuex-dispatch" {
            assert_eq!(e.metadata["dispatch"], "possible-vuex-handler");
            assert_eq!(e.provenance, "heuristic");
            if e.metadata["binding"] == "action-context" {
                assert_eq!(a.file_path, b.file_path);
                assert!(e.metadata.get("registeredAt").is_none());
            }
        }
        result.insert((
            a.file_path.clone(),
            a.name.clone(),
            b.file_path.clone(),
            b.name.clone(),
            tag.into(),
        ));
    }
    result
}
fn pair(
    file: &str,
    a: &str,
    bfile: &str,
    b: &str,
    tag: &str,
) -> (String, String, String, String, String) {
    (file.into(), a.into(), bfile.into(), b.into(), tag.into())
}
fn tagged(s: &Snapshot) -> BTreeSet<(String, String, String, String, String)> {
    graph(s)
        .into_iter()
        .filter(|v| v.4 == "vuex-dispatch")
        .collect()
}
fn expected(p: &str, name: &str) -> BTreeSet<(String, String, String, String, String)> {
    BTreeSet::from([pair(p, "logout", p, name, "vuex-dispatch")])
}
#[test]
fn original_vuex_pinia_body_has_eight_functions_plus_the_real_import_and_local_mutation() {
    let t = tempdir().unwrap();
    let p = t.path();
    seed(p, STORE);
    let mut db = Store::memory().unwrap();
    let s = snap(p, &mut db);
    let fs = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.kind == "function")
        .map(|n| (n.file_path.as_str(), n.name.as_str()))
        .collect::<BTreeSet<_>>();
    for (f, n) in [
        ("userModule.js", "login"),
        ("userModule.js", "logout"),
        ("userModule.js", "SET_TOKEN"),
        ("authStore.ts", "fetchMenu"),
        ("authStore.ts", "setName"),
        ("authStore.ts", "upperName"),
        ("chatStore.ts", "getList"),
        ("chatStore.ts", "pushItem"),
    ] {
        assert!(fs.contains(&(f, n)), "{f}::{n} missing")
    }
    assert!(graph(&s).contains(&pair(
        "userModule.js",
        "login",
        "auth-utils.js",
        "persistToken",
        ""
    )));
    assert_eq!(tagged(&s), expected("userModule.js", "SET_TOKEN"));
    let e = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .find(|e| e.metadata["binding"] == "action-context")
        .unwrap();
    assert_eq!(e.metadata["operation"], "commit");
    assert_eq!(e.line, Some(11));
    assert_eq!(e.metadata["dispatchAt"], "userModule.js:11");
    let plain = tempdir().unwrap();
    seed(plain.path(), PLAIN);
    let n = snap(plain.path(), &mut Store::memory().unwrap());
    assert!(tagged(&n).is_empty());
    let f = &n.files.iter().find(|f| f.path == "commands.js").unwrap();
    assert!(f
        .nodes
        .iter()
        .any(|r| r.kind == "function" && r.name == "run"));
    assert!(!f
        .nodes
        .iter()
        .any(|r| matches!(r.name.as_str(), "doThing" | "doOther")));
}
#[test]
fn two_files_share_method_spellings_not_binding_and_reindex_retracts_deleted_handler() {
    let t = tempdir().unwrap();
    let p = t.path();
    seed(p, STORE);
    let f = p.join("userModule.js");
    let orig = fs::read_to_string(&f).unwrap();
    fs::write(p.join("unrelated.js"), &orig).unwrap();
    let mut db = Store::memory().unwrap();
    let s = snap(p, &mut db);
    let mut both = expected("userModule.js", "SET_TOKEN");
    both.extend(expected("unrelated.js", "SET_TOKEN"));
    assert_eq!(tagged(&s), both);
    fs::write(&f, orig.replace("SET_TOKEN:", "RENAMED:")).unwrap();
    let no = snap(p, &mut db);
    assert_ne!(s.revision, no.revision);
    assert_eq!(tagged(&no), expected("unrelated.js", "SET_TOKEN"));
    fs::write(&f, orig.replace("SET_TOKEN", "RENAMED")).unwrap();
    let changed = snap(p, &mut db);
    let mut exp = expected("unrelated.js", "SET_TOKEN");
    exp.extend(expected("userModule.js", "RENAMED"));
    assert_eq!(tagged(&changed), exp);
}
fn once(source: &str) -> BTreeSet<(String, String, String, String, String)> {
    let t = tempdir().unwrap();
    fs::write(t.path().join("mod.js"), source).unwrap();
    tagged(&snap(t.path(), &mut Store::memory().unwrap()))
}
fn module(collection: &str, capture: &str, body: &str, publish: &str) -> String {
    format!("const mutations={{\n{collection}\n}};\nconst actions={{\n async logout({capture}){{\n{body}\n}}\n}};\n{publish}\n")
}
const MUT: &str = " SET_TOKEN(s,v){ s.token=v; }";
const END: &str = "export default {namespaced:true,mutations,actions};";
#[test]
fn direct_and_renamed_context_destructuring_and_explicit_descriptor_fields_are_supported() {
    for (ctx, callee) in [
        ("{commit}", "commit"),
        ("{commit: save}", "save"),
        ("context", "context.commit"),
    ] {
        let text = module(
            MUT,
            ctx,
            &format!("{callee}('SET_TOKEN','');"),
            "export default {namespaced:true,mutations:mutations,actions:actions};",
        );
        assert_eq!(once(&text), expected("mod.js", "SET_TOKEN"), "{ctx}");
    }
}
#[test]
fn shadowed_context_root_requests_duplicates_escapes_and_accessor_do_not_become_local_calls() {
    let c = "commit('SET_TOKEN','');";
    for (label, text) in [
        ("foreign global", module(MUT, "{state}", c, END)),
        (
            "foreign receiver",
            module(MUT, "{commit}", "other.commit('SET_TOKEN','');", END),
        ),
        (
            "runtime spread root",
            module(
                MUT,
                "{commit}",
                "const rest=['payload',{root:true}];commit('SET_TOKEN',...rest);",
                END,
            ),
        ),
        (
            "runtime spread context",
            module(
                MUT,
                "ctx",
                "const rest=['payload',{root:true}];ctx.commit('SET_TOKEN',...rest);",
                END,
            ),
        ),
        (
            "root option",
            module(MUT, "{commit}", "commit('SET_TOKEN','',{root:true});", END),
        ),
        (
            "qualified key",
            module(MUT, "{commit}", "commit('other/SET_TOKEN','');", END),
        ),
        (
            "nested capture",
            module(
                MUT,
                "{commit}",
                "const thunk=()=>commit('SET_TOKEN','');",
                END,
            ),
        ),
        (
            "block binding",
            module(
                MUT,
                "{commit}",
                "{const commit=other;commit('SET_TOKEN','');}",
                END,
            ),
        ),
        (
            "catch binding",
            module(
                MUT,
                "{commit}",
                "try {} catch(commit){commit('SET_TOKEN','');}",
                END,
            ),
        ),
        (
            "block function",
            module(
                MUT,
                "{commit}",
                "{function commit(){}commit('SET_TOKEN','');}",
                END,
            ),
        ),
        (
            "destructure write",
            module(
                MUT,
                "{commit}",
                "({f:commit}=other);commit('SET_TOKEN','');",
                END,
            ),
        ),
        (
            "context escape",
            module(MUT, "ctx", "patch(ctx);ctx.commit('SET_TOKEN','');", END),
        ),
        (
            "member write",
            module(
                MUT,
                "ctx",
                "ctx.commit=other;ctx.commit('SET_TOKEN','');",
                END,
            ),
        ),
        (
            "duplicate mutation name",
            module(&format!("{MUT}, SET_TOKEN(s){{}}"), "{commit}", c, END),
        ),
        (
            "duplicate action",
            module(MUT, "{commit}", c, END).replace("\n}\n};", "\n}, logout(){}\n};"),
        ),
        (
            "getter not mutation",
            module("get SET_TOKEN(){ return ()=>0; }", "{commit}", c, END),
        ),
        (
            "dynamic override",
            module(&format!("{MUT}, ...injected"), "{commit}", c, END),
        ),
        (
            "reassigned collection member",
            module(
                MUT,
                "{commit}",
                c,
                &format!("mutations.SET_TOKEN=other;{END}"),
            ),
        ),
        (
            "collection escapes",
            module(MUT, "{commit}", c, &format!("inspect(actions);{END}")),
        ),
        (
            "two registrations",
            module(
                MUT,
                "{commit}",
                c,
                &format!("const second={{actions}}; {END}"),
            ),
        ),
        (
            "collection after descriptor",
            format!(
                "const actions={{logout({{commit}}){{{c}}}}};{END}\nconst mutations={{{MUT}}};"
            ),
        ),
        (
            "global nonnamespaced",
            module(MUT, "{commit}", c, &END.replace("true", "false")),
        ),
    ] {
        assert!(once(&text).is_empty(), "{label}: {text}");
    }
}
#[test]
fn compiler_owned_store_source_keeps_its_authoritative_fact_set() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        position_encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        documents: Vec<Doc>,
    }
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::create_dir(&root).unwrap();
    seed(&root, STORE);
    let mut db = Store::memory().unwrap();
    assert_eq!(
        tagged(&snap(&root, &mut db)),
        expected("userModule.js", "SET_TOKEN")
    );
    let name = "userModule.js";
    let path = tmp.path().join("test.scip");
    fs::write(
        &path,
        Idx {
            documents: vec![Doc {
                path: name.into(),
                text: fs::read_to_string(root.join(name)).unwrap(),
                position_encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    index(
        &mut db,
        &root,
        "app",
        &IndexOptions {
            scip: vec![path],
            ..Default::default()
        },
    )
    .unwrap();
    let s = db.snapshot("app").unwrap().unwrap();
    assert!(tagged(&s).is_empty());
    assert!(s
        .files
        .iter()
        .find(|f| f.path == name)
        .unwrap()
        .nodes
        .iter()
        .any(|n| n.metadata.get("scipDocumentHash").is_some()));
}

#[test]
fn registered_root_maps_are_wired_to_the_imported_store_not_to_an_unrelated_module() {
    // Exercise the actual root-store catalog as well as local action-context
    // resolution. A bare key belongs to the store root, not every module.
    let t = tempdir().unwrap();
    let p = t.path();
    let root = format!(
        "import {{createStore}} from 'vuex';\n{}",
        module(
            MUT,
            "ctx",
            "ctx.commit('SET_TOKEN','');",
            "export default createStore({mutations,actions});"
        )
    );
    fs::write(p.join("store.js"), &root).unwrap();
    fs::write(
        p.join("other.js"),
        module(MUT, "{commit}", "commit('SET_TOKEN','');", END),
    )
    .unwrap();
    fs::write(p.join("caller.js"),"import real from './store';\nexport function reset(){real.commit('SET_TOKEN',null);}\nexport function end(){real.dispatch('logout');}\nexport function unknown(){real.commit('missing/SET_TOKEN',null);}").unwrap();
    let mut db = Store::memory().unwrap();
    let book = snap(p, &mut db);
    let mut want = expected("store.js", "SET_TOKEN");
    want.extend(expected("other.js", "SET_TOKEN"));
    want.insert(pair(
        "caller.js",
        "reset",
        "store.js",
        "SET_TOKEN",
        "vuex-dispatch",
    ));
    want.insert(pair(
        "caller.js",
        "end",
        "store.js",
        "logout",
        "vuex-dispatch",
    ));
    assert_eq!(tagged(&book), want);
    let rows = book
        .files
        .iter()
        .find(|f| f.path == "caller.js")
        .unwrap()
        .edges
        .iter()
        .filter(|e| e.metadata["synthesizedBy"] == "vuex-dispatch")
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .all(|e| e.metadata["binding"] == "registered-store"
            && e.metadata["storeModule"] == "store.js"));
    fs::write(p.join("store.js"), root.replace("'vuex'", "'./imitation'")).unwrap();
    assert_eq!(tagged(&snap(p, &mut db)), expected("other.js", "SET_TOKEN"));
}
