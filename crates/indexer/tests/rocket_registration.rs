#![cfg(target_os = "linux")]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::{fs, path::Path};

const ROOT: &str = "src/lib.rs";
const PROVIDER: &str = "src/routes/users.rs";
const DECOY: &str = "src/decoy.rs";
const MANIFEST: &str = include_str!("fixtures/rocket_registration/Cargo.toml");
const LIB: &str = include_str!("fixtures/rocket_registration/src/lib.rs");
const MODULE: &str = include_str!("fixtures/rocket_registration/src/routes/mod.rs");
const HANDLERS: &str = include_str!("fixtures/rocket_registration/src/routes/users.rs");
const OTHER: &str = include_str!("fixtures/rocket_registration/src/decoy.rs");
const BASIS: &str = "rocket-explicit-registration";

fn put(root: &Path, path: &str, body: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}
fn prepare(root: &Path) {
    for (p, s) in [
        ("Cargo.toml", MANIFEST),
        (ROOT, LIB),
        (PROVIDER, HANDLERS),
        (DECOY, OTHER),
        ("src/routes/mod.rs", MODULE),
    ] {
        put(root, p, s);
    }
}
fn run(root: &Path, store: &mut Store) -> (Snapshot, bool, usize) {
    let report = index(store, root, "r", &IndexOptions::default()).unwrap();
    (
        store.snapshot("r").unwrap().unwrap(),
        report.published,
        report.extracted,
    )
}
fn raw(store: &Store) -> Vec<GraphFile> {
    let mut raw = store
        .raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .collect::<Vec<_>>();
    raw.sort_by(|a, b| a.path.cmp(&b.path));
    raw
}
fn file<'a>(s: &'a Snapshot, p: &str) -> &'a GraphFile {
    s.files.iter().find(|f| f.path == p).unwrap()
}
fn id<'a>(s: &'a Snapshot, p: &str, n: &str) -> &'a str {
    let mut nodes = file(s, p)
        .nodes
        .iter()
        .filter(|x| x.kind == "function" && x.name == n);
    let target = nodes.next().unwrap();
    assert!(nodes.next().is_none());
    &target.id
}
fn links(s: &Snapshot) -> Vec<(String, u32, u32)> {
    let mut got = Vec::new();
    for f in &s.files {
        for e in f.edges.iter().filter(|e| e.metadata["basis"] == BASIS) {
            assert_eq!(f.path, ROOT);
            assert_eq!(e.source, id(s, ROOT, "build_app"));
            assert_eq!(e.kind, "references");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.metadata["buildVerified"], false);
            assert_eq!(e.metadata["registrationKind"], "route");
            let n = file(s, PROVIDER)
                .nodes
                .iter()
                .find(|n| n.id == e.target)
                .unwrap();
            got.push((n.name.clone(), e.line.unwrap(), e.column.unwrap()));
        }
    }
    got.sort();
    got
}
fn expected() -> Vec<(String, u32, u32)> {
    vec![("get_user".into(), 9, 58), ("post_users".into(), 9, 31)]
}
fn catcher(s: &Snapshot) -> cg_core::Edge {
    let source = id(s, ROOT, "build_app");
    let target = id(s, ROOT, "not_found");
    let hits = file(s, ROOT)
        .edges
        .iter()
        .filter(|e| e.source == source && e.target == target && e.kind == "references")
        .collect::<Vec<_>>();
    let [e] = hits.as_slice() else {
        panic!("ordinary catcher must remain one reference: {hits:?}")
    };
    assert_eq!(e.metadata["basis"], "same-file");
    assert_eq!(e.provenance, "heuristic");
    (*e).clone()
}
fn exact_raw(store: &Store, body: &str) {
    let all = raw(store);
    let f = all.iter().find(|f| f.path == ROOT).unwrap();
    assert_eq!(
        cg_extract::extract(ROOT, body, "rust").unwrap().references,
        f.references
    );
}
fn check(root: &Path, store: &mut Store, want: &[(String, u32, u32)]) -> Snapshot {
    let s = run(root, store).0;
    assert_eq!(links(&s), want);
    assert_eq!(s, run(root, &mut Store::memory().unwrap()).0);
    s
}

#[test]
fn exact_macro_and_module_namespaces_publish_only_two_route_references() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let s = check(root, &mut st, &expected());
    exact_raw(&st, LIB);
    let c = catcher(&s);
    assert_eq!((c.line, c.column), (Some(10), Some(33)));
    for n in ["post_users", "get_user"] {
        let target = id(&s, PROVIDER, n);
        let src = id(&s, ROOT, "build_app");
        let es = file(&s, ROOT)
            .edges
            .iter()
            .filter(|e| e.source == src && e.target == target)
            .collect::<Vec<_>>();
        assert_eq!(es.len(), 1);
        assert_eq!(es[0].kind, "references");
    }
    let decoy = id(&s, DECOY, "post_users");
    assert!(!file(&s, ROOT).edges.iter().any(|e| e.target == decoy));
    // UTF-16 raw anchor follows the actual first identifier, not the macro name.
    let edited = LIB.replace(
        "routes![routes::users::post_users",
        "routes![/* 🧪 */ routes::users::post_users",
    );
    put(root, ROOT, &edited);
    let line = edited.lines().nth(8).unwrap();
    let at = |n: &str| line[..line.find(n).unwrap()].encode_utf16().count() as u32;
    let want = vec![
        ("get_user".into(), 9, at("routes::users::get_user")),
        ("post_users".into(), 9, at("routes::users::post_users")),
    ];
    let edited_s = check(root, &mut st, &want);
    exact_raw(&st, &edited);
    assert_eq!(catcher(&edited_s), c);
    put(root, ROOT, LIB);
    assert_eq!(check(root, &mut st, &expected()), s);
    let (unchanged, published, extracted) = run(root, &mut st);
    assert!(!published);
    assert_eq!(extracted, 0);
    assert_eq!(unchanged, s);
}

#[test]
fn macro_authority_and_target_declarations_are_not_name_guesses() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    let initial = check(root, &mut st, &expected());
    let c = catcher(&initial);
    for edit in [
        LIB.replace("use rocket::routes;", "use another::routes;"),
        LIB.replace("use rocket::routes;", "use rocket::routes as paths;"),
        LIB.replace("use rocket::routes;", "use rocket::*;"),
        LIB.replace(
            "use rocket::routes;",
            "use rocket::routes;\nuse another::routes;",
        ),
        format!("{LIB}\nmacro_rules! routes {{ ($($x:tt)*) => {{ vec![] }} }}\n"),
        LIB.replace(
            "    rocket::build()",
            "    use another::routes;\n    rocket::build()",
        ),
        LIB.replace("\"/api\", routes!", "prefix(), routes!"),
        LIB.replace("routes::users::post_users,", "(routes::users::post_users),"),
        LIB.replace(
            "routes::users::post_users,",
            "routes::users::post_users + other,",
        ),
        LIB.replace("routes![", "rocket::routes!["),
        LIB.replace("mod decoy;", "#[macro_use]\nmod decoy;"),
        LIB.replace("mod decoy;", "mod decoy;\nmod rocket;"),
        LIB.replace(
            "routes::users::post_users, routes::users::get_user",
            "routes::users::post_users, routes::users::post_users",
        ),
    ] {
        put(root, ROOT, &edit);
        check(root, &mut st, &[]);
        exact_raw(&st, &edit);
    }
    put(root, ROOT, LIB);
    for edit in [
        OTHER.to_owned() + "\n#[macro_export]\nmacro_rules! routes { ($($x:tt)*) => { vec![] } }\n",
        OTHER.to_owned() + "\nuse another::routes;\n",
    ] {
        put(root, DECOY, &edit);
        assert_eq!(catcher(&check(root, &mut st, &[])), c);
    }
    put(root, DECOY, OTHER);
    let get = vec![expected()[0].clone()];
    for edit in [
        HANDLERS.replace("#[rocket::post(\"/users\")]", "#[rocket::catch(404)]"),
        HANDLERS.replace("pub fn post_users", "fn post_users"),
        HANDLERS.replace("#[rocket::post(\"/users\")]\n", ""),
    ] {
        put(root, PROVIDER, &edit);
        assert_eq!(catcher(&check(root, &mut st, &get)), c);
    }
    for edit in [
        HANDLERS.replace("post_users()", "post_users(name: String)"),
        HANDLERS.replace(
            "#[rocket::post(\"/users\")]",
            "#[cfg(feature = \"demo\")]\n#[rocket::post(\"/users\")]",
        ),
        HANDLERS.replace("#[rocket::post(\"/users\")]", "#[other::post(\"/users\")]"),
    ] {
        put(root, PROVIDER, &edit);
        assert_eq!(catcher(&check(root, &mut st, &[])), c);
    }
    put(root, PROVIDER, HANDLERS);
    assert_eq!(check(root, &mut st, &expected()), initial);
}

#[test]
fn held_manifest_and_omitted_module_competitors_retract_with_no_new_raw() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut st = Store::memory().unwrap();
    put(
        root,
        ".gitignore",
        "src/routes.rs\nsrc/routes/Cargo.toml\n.cargo/\nbuild.rs\n",
    );
    let initial = check(root, &mut st, &expected());
    let raw_before = raw(&st);
    let c = catcher(&initial);
    for (path, body) in [
        ("src/routes.rs", "pub mod users;\n"),
        ("src/routes/Cargo.toml", MANIFEST),
        (".cargo/config.toml", "[build]\n"),
        ("build.rs", "fn main() {}\n"),
    ] {
        put(root, path, body);
        let (changed, published, extracted) = run(root, &mut st);
        assert!(published);
        assert_eq!(extracted, 0);
        assert_ne!(changed.revision, initial.revision);
        assert_eq!(raw(&st), raw_before);
        assert_eq!(links(&changed), vec![]);
        assert_eq!(catcher(&changed), c);
        assert_eq!(changed, run(root, &mut Store::memory().unwrap()).0);
        fs::remove_file(root.join(path)).unwrap();
        if path.starts_with(".cargo/") {
            fs::remove_dir(root.join(".cargo")).unwrap();
        }
        assert_eq!(check(root, &mut st, &expected()), initial);
    }
    for body in [
        MANIFEST.replace("rocket = \"=0.5.4\"", "rocket = { path = \"rocket\" }"),
        MANIFEST.replace("rocket = \"=0.5.4\"", "rocket = \"0.5\""),
        format!("{MANIFEST}\n[workspace]\n"),
        format!("{MANIFEST}\n[patch.crates-io]\nrocket={{path=\"local\"}}\n"),
    ] {
        put(root, "Cargo.toml", &body);
        assert_eq!(catcher(&check(root, &mut st, &[])), c);
        assert_eq!(raw(&st), raw_before);
    }
    put(root, "Cargo.toml", MANIFEST);
    assert_eq!(check(root, &mut st, &expected()), initial);
    put(root, "src/routes/mod.rs", "pub mod users;\nmod missing;\n");
    check(root, &mut st, &[]);
    put(root, "src/routes/mod.rs", MODULE);
    assert_eq!(check(root, &mut st, &expected()), initial);
}

#[test]
fn reached_compiler_owned_source_or_ancestor_is_not_a_rocket_target() {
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
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("project");
    prepare(&root);
    for path in [ROOT, PROVIDER, "src/routes/mod.rs", DECOY] {
        let scip = d.path().join("fixture.scip");
        fs::write(
            &scip,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(root.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut st = Store::memory().unwrap();
        index(
            &mut st,
            &root,
            "r",
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(links(&st.snapshot("r").unwrap().unwrap()), vec![]);
    }
}

#[test]
fn mixed_route_and_catcher_sites_share_one_bounded_registration_budget() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    prepare(root);
    let mut store = Store::memory().unwrap();
    let initial = check(root, &mut store, &expected());
    let prior_catcher = catcher(&initial);
    // These are actual distinct source declarations and literal registrations,
    // not unresolved spellings used to pad a counter. 31 routes + one catcher
    // is the allowed boundary; 32 routes + one catcher exceeds it.
    let mut handlers = HANDLERS.to_owned();
    let mut paths = String::new();
    for i in 0..30 {
        handlers.push_str(&format!(
            "#[rocket::get(\"/extra-{i}\")]\npub fn extra_{i}() -> &'static str {{ \"extra\" }}\n"
        ));
        paths.push_str(&format!(", routes::users::extra_{i}"));
        if i >= 28 {
            let body = LIB.replace(
                "routes::users::get_user]",
                &format!("routes::users::get_user{paths}]"),
            );
            put(root, PROVIDER, &handlers);
            put(root, ROOT, &body);
            let s = run(root, &mut store).0;
            assert_eq!(s, run(root, &mut Store::memory().unwrap()).0);
            exact_raw(&store, &body);
            let got = links(&s);
            if i == 28 {
                assert_eq!(got.len(), 31);
                assert!(expected().iter().all(|edge| got.contains(edge)));
            } else {
                assert!(got.is_empty());
            }
            // Refusing a new source profile must not alter the already
            // resolved local catcher through the ordinary resolver.
            assert_eq!(catcher(&s), prior_catcher);
        }
    }
    put(root, PROVIDER, HANDLERS);
    put(root, ROOT, LIB);
    assert_eq!(check(root, &mut store, &expected()), initial);
}
