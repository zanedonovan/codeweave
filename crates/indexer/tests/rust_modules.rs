//! Exercise public snapshot publication rather than private parser shapes.
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use tempfile::tempdir;
fn put(root: &Path, p: &str, s: &str) {
    let p = root.join(p);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn publish(root: &Path, store: &mut Store) -> Snapshot {
    index(store, root, "r", &Default::default()).unwrap();
    store.snapshot("r").unwrap().unwrap()
}
fn links(g: &Snapshot, src: &str, kind: &str) -> BTreeSet<(String, String, String)> {
    let ids: BTreeMap<_, _> = g
        .files
        .iter()
        .flat_map(|f: &GraphFile| &f.nodes)
        .map(|n| (n.id.as_str(), n))
        .collect();
    g.files
        .iter()
        .filter(|f| f.path == src)
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == kind && e.metadata["basis"] == "rust-declared-binding")
        .map(|e| {
            let (a, b) = (ids[&*e.source], ids[&*e.target]);
            (a.name.clone(), b.file_path.clone(), b.name.clone())
        })
        .collect()
}
fn row(a: &str, p: &str, b: &str) -> (String, String, String) {
    (a.into(), p.into(), b.into())
}
const PKG: &str = "[package]\nname='workspace-api'\nversion='1.0.0'\nedition='2021'\n";
#[test]
fn nested_use_leaves_namespace_self_aliases_and_concrete_callers() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(p, "Cargo.toml", PKG);
    put(p, "src/lib.rs", "mod logic;\nmod caller;\n");
    put(
        p,
        "src/logic.rs",
        "mod nested;\npub(crate) use nested::work as renamed;\n",
    );
    put(p, "src/logic/nested.rs", "pub fn work() {}\n");
    put(p,"src/caller.rs","use crate::{logic::{self as ns, renamed as run}};\nfn direct(){run();}\nfn via_module(){ns::renamed();}\nfn relative(){super::logic::renamed();}\nfn shadow(run:fn()){run();}\nfn other(){let run = || ();run();}\nfn local_use(){use crate::decoy::run;run();}\nmod hidden { fn other(){ run(); } }\n");
    let g = publish(p, &mut Store::memory().unwrap());
    let edges = links(&g, "src/caller.rs", "calls");
    assert_eq!(
        edges,
        BTreeSet::from(["direct", "via_module", "relative"].map(|s| row(
            s,
            "src/logic/nested.rs",
            "work"
        )))
    );
    assert!(links(&g, "src/caller.rs", "imports")
        .iter()
        .any(|e| e.1 == "src/logic/nested.rs" && e.2 == "work"));
}
#[test]
fn explicit_workspace_path_dependency_alias_not_a_global_package_name() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(p,"Cargo.toml","[workspace]\nmembers=['crates/*']\n[workspace.dependencies]\nprovided={path='crates/lib',package='id-lib'}\n");
    put(p,"crates/lib/Cargo.toml","[package]\nname='id-lib'\nversion='1.0.0'\nedition='2021'\n[lib]\nname='different'\npath='code/api.rs'\n");
    put(
        p,
        "crates/lib/code/api.rs",
        "mod internal;\npub use internal::{go as run, hidden};\n",
    );
    put(
        p,
        "crates/lib/code/internal.rs",
        "pub fn go() {}\nfn hidden() {}\n",
    );
    put(
        p,
        "crates/c/Cargo.toml",
        &format!("{PKG}[dependencies]\nprovided.workspace=true\n"),
    );
    put(p,"crates/c/src/lib.rs","use provided::{run, hidden};\nfn correct(){run();}\nfn private(){hidden();}\nfn original_name(){id_lib::run();}\nfn unexposed(){different::run();}\n");
    put(p,"bad/Cargo.toml","[package]\nname='other-target'\nversion='1.0.0'\nedition='2021'\n[dependencies]\nprovided.workspace=true\n");
    put(
        p,
        "bad/src/lib.rs",
        "use provided::run;\nfn wrong(){run();}\n",
    );
    let mut db = Store::memory().unwrap();
    let g = publish(p, &mut db);
    assert_eq!(
        links(&g, "crates/c/src/lib.rs", "calls"),
        BTreeSet::from([row("correct", "crates/lib/code/internal.rs", "go")])
    );
    assert!(links(&g, "bad/src/lib.rs", "calls").is_empty());
    put(p,"Cargo.toml","[workspace]\nmembers=['crates/lib']\n[workspace.dependencies]\nprovided={path='crates/lib',package='id-lib'}\n");
    let rep = index(&mut db, p, "r", &Default::default()).unwrap();
    assert!(rep.published);
    assert!(rep.reused > 0);
    assert!(links(
        &db.snapshot("r").unwrap().unwrap(),
        "crates/c/src/lib.rs",
        "calls"
    )
    .is_empty());
}
#[test]
fn ambiguous_or_conditional_modules_and_private_reexports_do_not_link() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(p, "Cargo.toml", PKG);
    put(p,"src/lib.rs","# [cfg(feature=\"x\")]\nmod alt;\nmod ambiguous;\nmod outer;\npub use outer::private as exposed;\npub use outer::unique;\n");
    put(p, "src/alt.rs", "pub fn go(){}\n");
    put(p, "src/ambiguous.rs", "pub fn work(){}\n");
    put(p, "src/ambiguous/mod.rs", "pub fn work(){}\n");
    put(p, "src/outer.rs", "pub fn unique(){}\nfn private(){}\n");
    put(
        p,
        "tests/external.rs",
        "use workspace_api::{exposed,unique};\nfn a(){exposed(); unique();}\n",
    );
    put(
        p,
        "src/bin/test.rs",
        "use workspace_api::{alt::go,ambiguous::work};\nfn a(){go();work();}\n",
    );
    let g = publish(p, &mut Store::memory().unwrap());
    assert_eq!(
        links(&g, "tests/external.rs", "calls"),
        BTreeSet::from([row("a", "src/outer.rs", "unique")])
    );
    assert!(links(&g, "src/bin/test.rs", "calls").is_empty());
}
#[test]
fn own_live_query_module_tree_recovers_all_three_declared_walker_sites() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(p, "Cargo.toml", PKG);
    put(p, "src/lib.rs", include_str!("../../core/src/lib.rs"));
    put(p, "src/query.rs", include_str!("../../core/src/query.rs"));
    put(p, "src/graph.rs", include_str!("../../core/src/graph.rs"));
    let g = publish(p, &mut Store::memory().unwrap());
    let got: BTreeSet<_> = links(&g, "src/query.rs", "calls")
        .into_iter()
        .filter(|(_, path, name)| {
            path == "src/graph.rs" && matches!(name.as_str(), "walk" | "walk_scoped")
        })
        .collect();
    assert_eq!(
        got,
        BTreeSet::from([
            row("node", "src/graph.rs", "walk"),
            row("traversal_group", "src/graph.rs", "walk"),
            row("explore_mode", "src/graph.rs", "walk_scoped")
        ])
    );
}
#[test]
fn unknown_attributes_and_disabled_cargo_targets_are_not_unconditional_evidence() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(
        p,
        "Cargo.toml",
        &format!("{PKG}\n[[test]]\nname='controlled'\nrequired-features=['special']\n"),
    );
    put(p,"src/lib.rs","pub fn accepted(){}\n#[inline]\npub fn ordinary(){}\n#[inline_transform]\npub fn generated(){}\n#[inline::transform]\npub fn other(){}\n");
    let items="use workspace_api::{accepted,ordinary,generated,other};\nfn run(){accepted();ordinary();generated();other();}\n";
    put(p, "tests/control.rs", items);
    put(p, "tests/controlled.rs", items);
    let g = publish(p, &mut Store::memory().unwrap());
    assert_eq!(
        links(&g, "tests/control.rs", "calls"),
        BTreeSet::from(["accepted", "ordinary"].map(|s| row("run", "src/lib.rs", s)))
    );
    assert!(links(&g, "tests/controlled.rs", "calls").is_empty());
}
#[test]
fn synthetic_scip_owned_endpoint_and_intermediate_reexport_remain_authoritative() {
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
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let t = tempdir().unwrap();
    let p = t.path().join("repo");
    put(&p, "Cargo.toml", PKG);
    let files = [
        ("src/lib.rs", "mod declared;\npub use declared::call;"),
        ("src/declared.rs", "pub fn call(){}"),
        (
            "tests/calls.rs",
            "use workspace_api::call;\nfn entry(){call();}",
        ),
    ];
    for (path, src) in files {
        put(&p, path, src)
    }
    let base = publish(&p, &mut Store::memory().unwrap());
    assert_eq!(links(&base, "tests/calls.rs", "calls").len(), 1);
    for (path, src) in files {
        let artifact = t.path().join("checked.scip");
        fs::write(
            &artifact,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: src.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut db = Store::memory().unwrap();
        index(
            &mut db,
            &p,
            "r",
            &IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        let queried = db
            .query(
                Some("r"),
                "node",
                &serde_json::json!({"symbol":"crate::declared::call"}),
            )
            .unwrap();
        let paths = queried["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["filePath"].as_str().unwrap())
            .collect::<Vec<_>>();
        if path == "tests/calls.rs" {
            assert_eq!(paths, ["src/declared.rs"])
        } else {
            assert!(paths.is_empty(), "{path}: {paths:?}");
        }
        assert!(
            links(
                &db.snapshot("r").unwrap().unwrap(),
                "tests/calls.rs",
                "calls"
            )
            .is_empty(),
            "{path}"
        );
    }
}
#[test]
fn conditional_or_unproven_external_package_never_wins_on_a_matching_leaf() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(
        p,
        "lib/Cargo.toml",
        "[package]\nname='target'\nversion='1.0.0'\nedition='2021'\n",
    );
    put(p, "lib/src/lib.rs", "pub fn chosen() {}");
    let pathdep = "{path='../lib',package='target'}";
    for(name,manifest)in [
      ("ok",format!("{PKG}[dependencies]\nneedle={pathdep}\n")),
      ("optional",format!("{PKG}[dependencies.needle]\npath='../lib'\npackage='target'\noptional=true\n")),
      ("conditional",format!("{PKG}[dependencies]\nneedle={pathdep}\n[target.'cfg(windows)'.dependencies]\nneedle={pathdep}\n")),
      ("edition15",format!("{}[dependencies]\nneedle={pathdep}\n",PKG.replace("edition='2021'","edition='2015'"))),
      ("missing",format!("{PKG}[dependencies]\nneedle='1'\n")),
      ("dev",format!("{PKG}[dev-dependencies]\nneedle={pathdep}\n"))] {
        put(p,&format!("{name}/Cargo.toml"),&manifest);put(p,&format!("{name}/src/lib.rs"),"use needle::chosen;\nfn run(){chosen();}");
    }
    put(
        p,
        "dev/tests/ok.rs",
        "use needle::chosen;\nfn check(){chosen();}",
    );
    let g = publish(p, &mut Store::memory().unwrap());
    assert_eq!(
        links(&g, "ok/src/lib.rs", "calls"),
        BTreeSet::from([row("run", "lib/src/lib.rs", "chosen")])
    );
    assert_eq!(
        links(&g, "dev/tests/ok.rs", "calls"),
        BTreeSet::from([row("check", "lib/src/lib.rs", "chosen")])
    );
    for name in ["optional", "conditional", "edition15", "missing", "dev"] {
        assert!(
            links(&g, &format!("{name}/src/lib.rs"), "calls").is_empty(),
            "{name}"
        );
    }
}
#[test]
fn public_ambiguous_module_cannot_be_chosen_until_one_file_remains() {
    let t = tempdir().unwrap();
    let p = t.path();
    put(p, "Cargo.toml", PKG);
    put(p, "src/lib.rs", "pub mod api;\n");
    put(p, "src/api.rs", "pub fn work() {}\n");
    put(p, "src/api/mod.rs", "pub fn work() {}\n");
    put(
        p,
        "tests/client.rs",
        "use workspace_api::api::work;\nfn entry(){work();}\n",
    );
    let mut db = Store::memory().unwrap();
    // Public module, item and import: file ambiguity is the ONLY reason to abstain.
    let g = publish(p, &mut db);
    assert!(links(&g, "tests/client.rs", "calls").is_empty());
    assert!(links(&g, "tests/client.rs", "imports").is_empty());
    fs::remove_file(p.join("src/api.rs")).unwrap();
    let g = publish(p, &mut db);
    assert_eq!(
        links(&g, "tests/client.rs", "calls"),
        BTreeSet::from([row("entry", "src/api/mod.rs", "work")])
    );
    assert!(links(&g, "tests/client.rs", "imports")
        .iter()
        .any(|e| e.1 == "src/api/mod.rs" && e.2 == "work"));
}

#[test]
fn published_rust_symbol_aliases_require_real_unambiguous_module_declarations() {
    use serde_json::json;
    let t = tempdir().unwrap();
    let p = t.path();
    put(p, "Cargo.toml", PKG);
    put(
        p,
        "src/lib.rs",
        "mod nested;\nmod other;\n#[cfg(feature=\"off\")] mod conditional;\n",
    );
    put(p, "src/nested/mod.rs", "mod exact;\n");
    put(p, "src/nested/exact.rs", "pub fn run(){}\n");
    put(p, "src/other.rs", "pub fn run(){}\n");
    put(p, "src/conditional.rs", "pub fn run(){}\n");
    put(p, "unregistered/nested/exact.rs", "pub fn run(){}\n");
    let mut store = Store::memory().unwrap();
    publish(p, &mut store);
    let nodes = |s: &Store, key: &str| {
        s.query(Some("r"), "node", &json!({"symbol":key})).unwrap()["nodes"]
            .as_array()
            .unwrap()
            .clone()
    };
    for key in [
        "crate::nested::exact::run",
        "nested/exact/run",
        "exact::run",
    ] {
        let v = nodes(&store, key);
        assert_eq!(v.len(), 1, "{key} {v:?}");
        assert_eq!(v[0]["filePath"], "src/nested/exact.rs");
    }
    for key in [
        "unregistered::nested::exact::run",
        "crate::exact::run",
        "conditional::run",
        "self/nested/exact/run",
        "x/../nested/exact/run",
    ] {
        assert!(nodes(&store, key).is_empty(), "{key}");
    }
    let all = nodes(&store, "run");
    assert_eq!(
        all.len(),
        4,
        "Bare source declarations remain discoverable even if unregistered"
    );
    put(p, "src/nested/mod.rs", "// no longer declares exact\n");
    assert!(
        index(&mut store, p, "r", &Default::default())
            .unwrap()
            .published
    );
    assert!(nodes(&store, "nested::exact::run").is_empty());
    assert_eq!(nodes(&store, "other::run").len(), 1);
    put(p, "src/nested/mod.rs", "mod exact;\n");
    put(p, "src/nested/exact/mod.rs", "pub fn run(){}\n");
    assert!(
        index(&mut store, p, "r", &Default::default())
            .unwrap()
            .published
    );
    assert!(nodes(&store, "nested::exact::run").is_empty());
}

#[test]
fn same_rust_member_in_two_manifest_roots_remains_ambiguous_until_file_hint() {
    use serde_json::json;
    let t = tempdir().unwrap();
    put(t.path(), "Cargo.toml", "[workspace]\nmembers=['a','b']\n");
    for krate in ["a", "b"] {
        put(
            t.path(),
            &format!("{krate}/Cargo.toml"),
            &format!("[package]\nname='{krate}'\nversion='0.1.0'\nedition='2021'\n"),
        );
        put(t.path(), &format!("{krate}/src/lib.rs"), "mod svc;\n");
        put(t.path(), &format!("{krate}/src/svc.rs"), "pub fn run(){}\n");
    }
    let mut store = Store::memory().unwrap();
    publish(t.path(), &mut store);
    let bare = store
        .query(Some("r"), "node", &json!({"symbol":"crate::svc::run"}))
        .unwrap();
    assert_eq!(bare["ambiguous"], true);
    assert_eq!(bare["nodes"].as_array().unwrap().len(), 2);
    let one = store
        .query(
            Some("r"),
            "node",
            &json!({"symbol":"crate::svc::run","file":"a/src/svc.rs","line":1}),
        )
        .unwrap();
    assert_eq!(one["ambiguous"], false);
    assert_eq!(one["nodes"][0]["filePath"], "a/src/svc.rs");
}

mod examples {
    use super::*;
    const MANIFEST: &str = "[package]\nname='workspace-api'\nversion='1.0.0'\nedition='2021'\n";
    const API:&str="pub struct Store { pub n:u8 }\nimpl Store {\n pub fn open(n:u8) -> Self {Store{n}}\n pub fn other(n:u8)->Self{Self{n}}\n pub(crate) fn restricted(){}\n pub(super) fn family(){}\n pub fn instance(&self){}\n pub fn gated(#[cfg(feature=\"x\")] n:u8){}\n}\n";
    fn project(root: &Path) {
        put(root, "Cargo.toml", MANIFEST);
        put(
            root,
            "src/lib.rs",
            "mod internal;\npub use internal::{Store as Catalog};\n",
        );
        put(root, "src/internal.rs", API);
    }
    fn calls(g: &Snapshot, src: &str) -> Vec<(String, String, u32)> {
        let ids: BTreeMap<_, _> = g
            .files
            .iter()
            .flat_map(|f| {
                f.nodes
                    .iter()
                    .map(move |n| (&n.id, (f.path.clone(), n.qualified_name.clone())))
            })
            .collect();
        let mut v = g
            .files
            .iter()
            .filter(|f| f.path == src)
            .flat_map(|f| &f.edges)
            .filter(|e| e.kind == "calls")
            .filter_map(|e| {
                Some((
                    ids.get(&e.target)?.0.clone(),
                    ids.get(&e.target)?.1.clone(),
                    e.line?,
                ))
            })
            .collect::<Vec<_>>();
        v.sort();
        v
    }
    use std::collections::BTreeMap;
    #[test]
    fn file_and_directory_examples_bind_the_reexported_owner_not_a_namesake() {
        let t = tempdir().unwrap();
        let root = t.path();
        project(root);
        let src="use workspace_api::{Catalog as Api};\nfn main(){let x=Api::open(1); drop(x); Api::other(2);}\n";
        put(root, "examples/work.rs", src);
        put(root, "examples/folder/main.rs", src);
        put(
            root,
            "src/decoy.rs",
            "pub struct Other{n:u8}\nimpl Other{pub fn open(n:u8)->Self{Self{n}}}\n",
        );
        let g = publish(root, &mut Store::memory().unwrap());
        for p in ["examples/work.rs", "examples/folder/main.rs"] {
            assert_eq!(
                calls(&g, p),
                vec![
                    ("src/internal.rs".into(), "Store::open".into(), 2),
                    ("src/internal.rs".into(), "Store::other".into(), 2)
                ]
            );
        }
        let mut db = Store::memory().unwrap();
        let _ = publish(root, &mut db);
        put(root,"Cargo.toml",&format!("{MANIFEST}autoexamples=false\n[[example]]\nname='isolated'\npath='examples/folder/main.rs'\n"));
        let rep = index(&mut db, root, "r", &Default::default()).unwrap();
        assert!(rep.published);
        assert!(rep.reused > 0);
        let g = db.snapshot("r").unwrap().unwrap();
        assert!(calls(&g, "examples/work.rs").is_empty());
        assert_eq!(calls(&g, "examples/folder/main.rs").len(), 2);
        assert_eq!(g.files, publish(root, &mut Store::memory().unwrap()).files);
        put(root,"Cargo.toml",&format!("{MANIFEST}[[example]]\nname='work'\nrequired-features=['gated']\n[features]\ngated=[]\n"));
        assert!(calls(&publish(root, &mut db), "examples/work.rs").is_empty());
    }
    #[test]
    fn no_cross_crate_private_receiver_trait_shadow_arity_or_ambiguous_binding() {
        let t = tempdir().unwrap();
        let p = t.path();
        project(p);
        put(
            p,
            "src/lib.rs",
            "mod internal;\npub use internal::Store as Catalog;\nmod repeated;\n",
        );
        put(p,"src/repeated.rs","use crate::Catalog;\nimpl Catalog { #[cfg(feature=\"x\")] pub fn other(n:u8)->Self{Self{n}} }\n");
        put(p,"examples/names.rs","use workspace_api::Catalog as Api;\ntrait ViaTrait{fn some();}\nfn positive(){Api::open(1);}\nfn forbidden(){ Api::restricted(); Api::family(); Api::instance(); Api::some(); Api::open(); Api::open::<u16>(1); Api::gated(1); Api::other(1);}\nfn local(){ type Api=i32; Api::open(3); }\nfn generic<Api>(){ Api::open(4); }\nfn maybe(){ #[cfg(feature=\"x\")] type Api=i32; Api::open(1); }\n");
        assert_eq!(
            calls(
                &publish(p, &mut Store::memory().unwrap()),
                "examples/names.rs"
            ),
            vec![("src/internal.rs".into(), "Store::open".into(), 3)]
        );
    }
    #[test]
    fn dev_dependency_only_for_examples_and_tests_not_ordinary_binary() {
        let t = tempdir().unwrap();
        let p = t.path();
        project(p);
        put(
            p,
            "Cargo.toml",
            &format!(
                "{MANIFEST}[dev-dependencies]\nhelper={{path='helper',package='helper-lib'}}\n"
            ),
        );
        put(
            p,
            "helper/Cargo.toml",
            "[package]\nname='helper-lib'\nedition='2021'\nversion='0.1.0'\n",
        );
        put(p, "helper/src/lib.rs", API);
        for f in ["src/bin/no.rs", "examples/yes.rs", "tests/yes.rs"] {
            put(p, f, "use helper::Store;\nfn main(){Store::open(1);}\n");
        }
        let g = publish(p, &mut Store::memory().unwrap());
        for f in ["examples/yes.rs", "tests/yes.rs"] {
            assert_eq!(
                calls(&g, f),
                vec![("helper/src/lib.rs".into(), "Store::open".into(), 2)]
            );
        }
        assert!(calls(&g, "src/bin/no.rs").is_empty());
    }
    #[test]
    fn compiler_owned_example_reexport_type_or_implementation_blocks_native_member() {
        use prost::Message;
        #[derive(Clone, PartialEq, Message)]
        struct Document {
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
            docs: Vec<Document>,
        }
        let t = tempdir().unwrap();
        let p = t.path().join("repo");
        put(&p, "Cargo.toml", MANIFEST);
        let files = [
            (
                "src/lib.rs",
                "mod types; mod impls; pub use types::Catalog;",
            ),
            ("src/types.rs", "pub struct Catalog{ pub n:u8 }"),
            (
                "src/impls/body.rs",
                "use crate::Catalog;\nimpl Catalog { pub fn open(n:u8)->Self{Self{n}} }",
            ),
            (
                "examples/use.rs",
                "use workspace_api::Catalog;\nfn main(){Catalog::open(1);}",
            ),
            ("src/impls.rs", "mod body;"),
        ];
        for (f, s) in files {
            put(&p, f, s);
        }
        assert_eq!(
            calls(&publish(&p, &mut Store::memory().unwrap()), files[3].0).len(),
            1
        );
        for (f, s) in files {
            let path = t.path().join("authority.scip");
            fs::write(
                &path,
                Artifact {
                    docs: vec![Document {
                        path: f.into(),
                        text: s.into(),
                        encoding: 1,
                    }],
                }
                .encode_to_vec(),
            )
            .unwrap();
            let mut store = Store::memory().unwrap();
            index(
                &mut store,
                &p,
                "r",
                &IndexOptions {
                    scip: vec![path],
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                calls(&store.snapshot("r").unwrap().unwrap(), files[3].0).is_empty(),
                "native edge across {f}"
            );
        }
    }
}

#[test]
fn example_identity_withdrawn_on_competing_layout_and_manifest_selector_changes() {
    let d = tempdir().unwrap();
    let p = d.path();
    let mut db = Store::memory().unwrap();
    put(p, "Cargo.toml", PKG);
    put(p, "src/lib.rs", "pub fn chosen() {}\n");
    let f = "examples/name.rs";
    let entry = "use workspace_api::chosen;\nfn entry(){chosen();}\n";
    put(p, f, entry);
    for (extra,manifest,enabled)in [
 (false,PKG.to_string(),true),(true,PKG.into(),false),
 (true,format!("{PKG}[[example]]\nname='name'\npath='examples/name.rs'\n"),true),
 (false,format!("{PKG}[[example]]\nname='name'\ncrate-type=['lib']\npath='examples/name.rs'\n"),false),
 (false,format!("{PKG}[[example]]\nname='name'\npath='../outside.rs'\n"),false),
 (false,format!("{PKG}[[example]]\nname='name'\npath='examples/name.rs'\n[[example]]\nname='name'\npath='examples/name.rs'\n"),false),
 (false,format!("{PKG}[[example]]\nname='name'\n"),true),
 (false,PKG.into(),true),
 ]{put(p,"Cargo.toml",&manifest);if extra{put(p,"examples/name/main.rs",entry)}else if p.join("examples/name/main.rs").is_file(){fs::remove_file(p.join("examples/name/main.rs")).unwrap()}
  let w=links(&publish(p,&mut db),f,"calls");assert_eq!(w,if enabled{BTreeSet::from([row("entry","src/lib.rs","chosen")])}else{BTreeSet::new()},"{manifest}"); assert_eq!(w,links(&publish(p,&mut Store::memory().unwrap()),f,"calls"));
 }
}

#[test]
fn custom_dev_target_and_gated_package_bin_withdraw_external_declarations() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut db = Store::memory().unwrap();
    put(
        p,
        "tool/Cargo.toml",
        "[package]\nname='local-tool'\nversion='1.0.0'\nedition='2021'\n",
    );
    put(p, "tool/src/lib.rs", "pub fn check() {}\n");
    let base="[package]\nname='app'\nversion='1.0.0'\nedition='2021'\nautotests=false\n[features]\nmanual=[]\n";
    let allowed = "[[test]]\nname='smoke'\npath='checks/smoke.rs'\n";
    let src = "use helper::check;\npub fn observed(){check();}\n";
    for f in [
        "app/checks/smoke.rs",
        "app/src/main.rs",
        "app/src/bin/second/main.rs",
    ] {
        put(p, f, src);
    }
    for (dep, names, gate, counts) in [
        ("dependencies", "local-tool", "", [1, 1, 1]),
        ("dev-dependencies", "local-tool", "", [1, 0, 0]),
        (
            "dependencies",
            "local-tool",
            "[[bin]]\nname='app'\nrequired-features=['manual']\n",
            [1, 0, 1],
        ),
        ("dependencies", "wrong-package-name", "", [0, 0, 0]),
        ("dependencies", "local-tool", "", [1, 1, 1]),
    ] {
        let manifest =
            format!("{base}[{dep}]\nhelper={{path='../tool',package='{names}'}}\n{allowed}{gate}");
        put(p, "app/Cargo.toml", &manifest);
        let snap = publish(p, &mut db);
        let fresh = publish(p, &mut Store::memory().unwrap());
        for (path, n) in [
            "app/checks/smoke.rs",
            "app/src/main.rs",
            "app/src/bin/second/main.rs",
        ]
        .into_iter()
        .zip(counts)
        {
            let found = links(&snap, path, "calls");
            assert_eq!(found.len(), n, "{manifest}/{path}");
            assert_eq!(found, links(&fresh, path, "calls"));
            if n == 1 {
                assert!(found.contains(&row("observed", "tool/src/lib.rs", "check")));
            }
        }
    }
}

fn declared_standalone(g: &Snapshot) -> BTreeSet<(String, String, u32)> {
    let ids: BTreeMap<_, _> = g
        .files
        .iter()
        .flat_map(|f| f.nodes.iter())
        .map(|n| (&n.id, &n.file_path))
        .collect();
    g.files
        .iter()
        .flat_map(|f| {
            f.edges
                .iter()
                .filter(|e| e.metadata["basis"] == "rust-declared-module-tree")
                .map(|e| {
                    assert_eq!(e.metadata["conditionalRoot"], "src/lib.rs");
                    assert_eq!(e.metadata["buildVerified"], false);
                    (f.path.clone(), ids[&e.target].clone(), e.line.unwrap())
                })
        })
        .collect()
}
#[test]
fn explicit_src_lib_declared_tree_retracts_on_ignored_competitor_ambiguous_root_or_signature() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut db = Store::memory().unwrap();
    put(p, "src/lib.rs", "pub mod api;\npub mod inner;\n");
    put(p,"src/api.rs","use crate::inner;\npub fn real(){inner::model::go(1);}\npub fn wrong(){inner::model::go();}\n");
    put(p, "src/inner.rs", "pub mod model;\n");
    put(p, "src/inner/model.rs", "pub fn go(_: i32) {}\n");
    put(p, "noise/model.rs", "pub fn go(_: i32) {}\n");
    put(p, ".gitignore", "src/inner/model/mod.rs\n");
    let g = publish(p, &mut db);
    let initial = declared_standalone(&g);
    assert_eq!(
        initial,
        BTreeSet::from([("src/api.rs".to_owned(), "src/inner/model.rs".to_owned(), 2)])
    );
    for (extra, src) in [
        ("src/inner/model/mod.rs", "pub fn go(_: i32) {}"),
        ("src/main.rs", "fn main(){}"),
        ("Cargo.toml", "bad = ]"),
    ] {
        put(p, extra, src);
        let warm = publish(p, &mut db);
        let fresh = publish(p, &mut Store::memory().unwrap());
        assert_eq!(warm.revision, fresh.revision);
        assert!(declared_standalone(&warm).is_empty(), "{extra}");
        assert_eq!(declared_standalone(&warm), declared_standalone(&fresh));
        fs::remove_file(p.join(extra)).unwrap();
        assert_eq!(declared_standalone(&publish(p, &mut db)), initial);
    }
    put(
        p,
        "src/inner.rs",
        "#[cfg(feature=\"maybe\")]\npub mod model;\n",
    );
    assert!(declared_standalone(&publish(p, &mut db)).is_empty());
}
#[test]
fn absolute_sibling_import_requires_full_inert_regular_package_ancestry() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut db = Store::memory().unwrap();
    for path in [
        "pkg/__init__.py",
        "pkg/routes/__init__.py",
        "pkg/other/__init__.py",
    ] {
        put(p, path, "");
    }
    put(
        p,
        "pkg/routes/caller.py",
        "from pkg.routes import endpoints\nVALUE = endpoints\n",
    );
    put(p, "pkg/routes/endpoints.py", "def here(): pass\n");
    put(p, "pkg/other/endpoints.py", "def decoy(): pass\n");
    let edges = |g: &Snapshot| -> Vec<String> {
        let ids: BTreeMap<_, _> = g
            .files
            .iter()
            .flat_map(|f| f.nodes.iter())
            .map(|n| (&n.id, &n.file_path))
            .collect();
        g.files
            .iter()
            .filter(|f| f.path == "pkg/routes/caller.py")
            .flat_map(|f| f.edges.iter())
            .filter(|e| e.metadata["basis"] == "python-same-regular-package")
            .map(|e| ids[&e.target].clone())
            .collect()
    };
    let yes = edges(&publish(p, &mut db));
    assert_eq!(yes, ["pkg/routes/endpoints.py"]);
    for (extra, src, reset) in [
        ("pkg/__init__.py", "__path__=[]\n", Some("")),
        ("pkg/routes/__init__.py", "endpoints = object()\n", Some("")),
        ("pkg/routes/endpoints/__init__.py", "", None),
    ] {
        put(p, extra, src);
        let warm = publish(p, &mut db);
        let fresh = publish(p, &mut Store::memory().unwrap());
        assert_eq!(warm.revision, fresh.revision);
        assert!(edges(&warm).is_empty(), "{extra}");
        if let Some(reset) = reset {
            put(p, extra, reset)
        } else {
            fs::remove_file(p.join(extra)).unwrap()
        }
        assert_eq!(edges(&publish(p, &mut db)), yes);
    }
}
#[test]
fn authoritative_intermediate_python_initializer_or_standalone_module_withholds_heuristic() {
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
    let t = tempdir().unwrap();
    let p = t.path().join("repo");
    let root = "pub mod inner;\n";
    let pk = "pass\n";
    for (f, s) in [
        ("src/lib.rs", root),
        ("src/inner.rs", "pub mod target;\nmod caller;\n"),
        ("src/inner/target.rs", "pub fn read(){}\n"),
        (
            "src/inner/caller.rs",
            "pub fn run(){super::target::read();}\n",
        ),
        ("pkg/__init__.py", pk),
        ("pkg/api/__init__.py", ""),
        ("pkg/api/modx.py", "def f(): pass\n"),
        ("pkg/api/c.py", "from pkg.api import modx\n"),
    ] {
        put(&p, f, s)
    }
    let bases = |g: &Snapshot| {
        g.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter_map(|e| {
                e.metadata["basis"]
                    .as_str()
                    .filter(|v| {
                        matches!(
                            *v,
                            "rust-declared-module-tree" | "python-same-regular-package"
                        )
                    })
                    .map(str::to_owned)
            })
            .collect::<BTreeSet<_>>()
    };
    let g = publish(&p, &mut Store::memory().unwrap());
    assert_eq!(bases(&g).len(), 2);
    let scip = t.path().join("scoped.scip");
    let docs = [("src/lib.rs", root), ("pkg/__init__.py", pk)]
        .map(|(p, s)| Doc {
            path: p.into(),
            text: s.into(),
            encoding: 1,
        })
        .to_vec();
    fs::write(&scip, Index { docs }.encode_to_vec()).unwrap();
    let mut store = Store::memory().unwrap();
    index(
        &mut store,
        &p,
        "r",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(bases(&store.snapshot("r").unwrap().unwrap()).is_empty());
}

#[cfg(target_os = "linux")]
mod lifetime_crate_calls {
    use super::*;

    const CLIENT: &str = "pub struct Walker<'a>(&'a i32);\nimpl<'a> Walker<'a> {\n    pub fn run(&self)->i32 {\n        fn pick(n:i32)->i32{n+99}\n        let a = /* 💡 */ crate::api::pick(*self.0);\n        crate::root(a)\n    }\n}\n";
    const API: &str = "pub(crate) fn pick(n:i32)->i32{n*2}\n";

    fn crate_fixture(p: &Path) {
        put(p, "Cargo.toml", PKG);
        put(p, ".gitignore", "src/api/mod.rs\n");
        put(
            p,
            "src/lib.rs",
            "mod api;\nmod client;\npub(crate) fn root(n:i32)->i32{n+1}\n",
        );
        put(p, "src/api.rs", API);
        put(p, "src/client.rs", CLIENT);
    }

    fn exact_edges(g: &Snapshot) -> BTreeSet<(String, String, String, u32, u32)> {
        let ids: BTreeMap<_, _> = g
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        g.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "rust-lifetime-impl-explicit-crate")
            .map(|e| {
                assert_eq!(e.kind, "calls");
                assert_eq!(e.provenance, "heuristic");
                assert_eq!(e.metadata["runtimeVerified"], false);
                let a = ids[&e.source];
                let b = ids[&e.target];
                (
                    a.qualified_name.clone(),
                    b.file_path.clone(),
                    b.name.clone(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect()
    }

    fn all_crate_site_edges(g: &Snapshot) -> Vec<(String, String, String, u32, u32)> {
        let ids: BTreeMap<_, _> = g
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        let file = g.files.iter().find(|f| f.path == "src/client.rs").unwrap();
        let sites: BTreeSet<_> = file
            .references
            .iter()
            .filter(|r| r.reference_kind == "calls" && r.reference_name.starts_with("crate::"))
            .map(|r| (&r.from_node_id, Some(r.line), Some(r.column)))
            .collect();
        let mut edges = file
            .edges
            .iter()
            .filter(|e| e.kind == "calls" && sites.contains(&(&e.source, e.line, e.column)))
            .map(|e| {
                let a = ids[&e.source];
                let b = ids[&e.target];
                (
                    a.qualified_name.clone(),
                    b.file_path.clone(),
                    b.name.clone(),
                    e.line.unwrap(),
                    e.column.unwrap(),
                )
            })
            .collect::<Vec<_>>();
        edges.sort();
        edges
    }

    #[test]
    fn exact_crate_free_calls_in_lifetime_impl_do_not_use_receiver_or_local_name_guesses() {
        let t = tempdir().unwrap();
        let p = t.path();
        crate_fixture(p);
        let mut store = Store::memory().unwrap();
        let g = publish(p, &mut store);
        let prefix = CLIENT
            .lines()
            .nth(4)
            .unwrap()
            .split("crate::")
            .next()
            .unwrap();
        let expected = BTreeSet::from([
            (
                "Walker::run".into(),
                "src/api.rs".into(),
                "pick".into(),
                5,
                prefix.encode_utf16().count() as u32,
            ),
            (
                "Walker::run".into(),
                "src/lib.rs".into(),
                "root".into(),
                6,
                8,
            ),
        ]);
        assert_eq!(exact_edges(&g), expected);
        assert_eq!(
            all_crate_site_edges(&g),
            expected.iter().cloned().collect::<Vec<_>>()
        );
        let f = g.files.iter().find(|f| f.path == "src/client.rs").unwrap();
        for (line, name) in [(5, "crate::api::pick"), (6, "crate::root")] {
            assert_eq!(
                f.references
                    .iter()
                    .filter(|r| r.reference_kind == "calls"
                        && r.line == line
                        && r.reference_name == name)
                    .count(),
                1
            );
        }
        let fresh = publish(p, &mut Store::memory().unwrap());
        assert_eq!(g.revision, fresh.revision);
        assert_eq!(exact_edges(&fresh), expected);
        assert!(
            !index(&mut store, p, "r", &Default::default())
                .unwrap()
                .published
        );

        // Physical competing spelling must retract even if ordinary scope ignores it.
        put(p, "src/api/mod.rs", "pub(crate) fn pick(n:i32)->i32{n*3}\n");
        let collided = publish(p, &mut store);
        assert!(
            !collided.files.iter().any(|f| f.path == "src/api/mod.rs"),
            "competitor must be physically present but excluded"
        );
        assert_ne!(collided.revision, g.revision);
        assert_eq!(
            exact_edges(&collided),
            expected.iter().filter(|e| e.2 == "root").cloned().collect()
        );
        assert_eq!(
            all_crate_site_edges(&collided),
            expected
                .iter()
                .filter(|e| e.2 == "root")
                .cloned()
                .collect::<Vec<_>>()
        );
        let collided_fresh = publish(p, &mut Store::memory().unwrap());
        assert!(!collided_fresh
            .files
            .iter()
            .any(|f| f.path == "src/api/mod.rs"));
        assert_eq!(collided.revision, collided_fresh.revision);
        assert_eq!(exact_edges(&collided), exact_edges(&collided_fresh));
        fs::remove_file(p.join("src/api/mod.rs")).unwrap();
        assert_eq!(exact_edges(&publish(p, &mut store)), expected);
        for bad in [
            "fn pick(n:i32)->i32{n*2}\n",
            "pub(crate) fn pick(n:i32,m:i32)->i32{n*m}\n",
        ] {
            put(p, "src/api.rs", bad);
            let negative = publish(p, &mut store);
            assert_eq!(
                exact_edges(&negative),
                expected.iter().filter(|e| e.2 == "root").cloned().collect()
            );
            assert_eq!(
                all_crate_site_edges(&negative),
                expected
                    .iter()
                    .filter(|e| e.2 == "root")
                    .cloned()
                    .collect::<Vec<_>>()
            );
        }
        put(p, "src/api.rs", API);
        assert_eq!(exact_edges(&publish(p, &mut store)), expected);
    }

    #[test]
    fn strict_lifetime_profile_abstains_on_generic_trait_alias_turbofish_and_conditional_sites() {
        let t = tempdir().unwrap();
        let p = t.path();
        crate_fixture(p);
        put(
            p,
            "src/lib.rs",
            "mod api; mod client; pub(crate) use api::pick as alias;\n",
        );
        put(
            p,
            "src/api.rs",
            "pub(crate) fn pick(n:i32)->i32{n*2}\npub(crate) fn identity<T>(n:T)->T{n}\n",
        );
        put(p,"src/client.rs","pub struct Walker<'a>(&'a i32);\nimpl<'a> Walker<'a>{ fn valid(&self)->i32{crate::api::pick(*self.0)} fn via_alias(&self)->i32{crate::alias(1)} fn generic_call(&self)->i32{crate::api::identity::<i32>(1)} unsafe fn unsupported(&self)->i32{crate::api::pick(1)} #[cfg(any())] fn conditional(&self)->i32{crate::api::pick(1)} }\npub struct Generic<T>(T); impl<T> Generic<T>{fn run(&self)->i32{crate::api::pick(1)}}\ntrait Via{fn run(&self)->i32;} impl<'a> Via for Walker<'a>{fn run(&self)->i32{crate::api::pick(1)}}\n");
        let g = publish(p, &mut Store::memory().unwrap());
        let e = exact_edges(&g);
        assert_eq!(e.len(), 1, "{e:?}");
        assert_eq!(e.iter().next().unwrap().0, "Walker::valid");
        put(p, "src/client.rs", "pub struct Walker<'a>(&'a i32); unsafe impl<'a> Walker<'a>{fn invalid(&self)->i32{crate::api::pick(1)}}\n");
        assert!(exact_edges(&publish(p, &mut Store::memory().unwrap())).is_empty());
    }
}

#[test]
fn rust_declared_binding_vetoes_local_glob_and_pattern_shadow() {
    // All five calls are valid Rust: a u8 result distinguishes the imported
    // logic function, and () distinguishes each shadowing callable.
    let t = tempdir().unwrap();
    let p = t.path();
    put(
        p,
        "Cargo.toml",
        "[package]\nname='p126_fixture'\nversion='1.0.0'\nedition='2021'\n",
    );
    put(
        p,
        "src/lib.rs",
        "pub mod logic;\npub mod decoy;\npub mod caller;\n",
    );
    put(p, "src/logic.rs", "pub fn run() -> u8 { 1 }\n");
    put(p, "src/decoy.rs", "pub fn run() {}\n");
    let caller = "use crate::logic::run;\npub fn direct() { let _: u8 = run(); }\npub fn local_glob() { use crate::decoy::*; let _: () = run(); }\npub fn closure() { let invoke = |run: fn()| { let _: () = run(); }; invoke(crate::decoy::run); }\npub fn loop_binding() { for run in [crate::decoy::run as fn()] { let _: () = run(); } }\npub fn match_binding() { match Some(crate::decoy::run as fn()) { Some(run) => { let _: () = run(); }, None => {} } }\n";
    put(p, "src/caller.rs", caller);
    let mut store = Store::memory().unwrap();
    let first = publish(p, &mut store);
    assert_eq!(
        links(&first, "src/caller.rs", "calls"),
        BTreeSet::from([row("direct", "src/logic.rs", "run")])
    );
    let raw = store.raw_cache("r").unwrap();
    let source = &raw
        .iter()
        .find(|(_, f)| f.path == "src/caller.rs")
        .unwrap()
        .1;
    let ids: BTreeMap<_, _> = source
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n.name.as_str()))
        .collect();
    let refs: BTreeSet<_> = source
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls" && r.reference_name == "run")
        .map(|r| (ids[&*r.from_node_id], r.line, r.column))
        .collect();
    assert_eq!(
        refs,
        BTreeSet::from([
            ("direct", 2, 30),
            ("local_glob", 3, 55),
            ("closure", 4, 58),
            ("loop_binding", 5, 77),
            ("match_binding", 6, 92)
        ])
    );
    let published = first.files.iter().find(|f| f.path == source.path).unwrap();
    assert_eq!(published.references, source.references);
    assert_eq!(first, publish(p, &mut Store::memory().unwrap()));
    assert!(
        !index(&mut store, p, "r", &Default::default())
            .unwrap()
            .published
    );

    // Remove the local glob and adjust the result type. Only that call can
    // now refer to the unchanged imported function.
    let edited = caller.replace(
        "use crate::decoy::*; let _: () = run();",
        "let _: u8 = run();",
    );
    put(p, "src/caller.rs", &edited);
    let second = publish(p, &mut store);
    assert_eq!(
        links(&second, "src/caller.rs", "calls"),
        BTreeSet::from([
            row("direct", "src/logic.rs", "run"),
            row("local_glob", "src/logic.rs", "run")
        ])
    );
    assert_eq!(second, publish(p, &mut Store::memory().unwrap()));
    put(p, "src/caller.rs", caller);
    assert_eq!(publish(p, &mut store), first);
    assert!(
        !index(&mut store, p, "r", &Default::default())
            .unwrap()
            .published
    );
}
