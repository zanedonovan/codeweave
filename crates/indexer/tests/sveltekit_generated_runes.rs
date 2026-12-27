//! Exact source declarations for SvelteKit's same-route server-load reference.
//! Actual Svelte/compiler qualification is separate from indexer execution.
#![cfg(unix)]
use cg_core::{GraphFile, Snapshot, Store};
use cg_indexer::index;
use prost::Message;
use std::{collections::BTreeMap, fs, path::Path};

const PAGE_RUNES: &str = include_str!("fixtures/sveltekit_generated_runes/page-runes.svelte");
const PAGE_ALIAS: &str = include_str!("fixtures/sveltekit_generated_runes/page-runes-alias.svelte");
const CLASSIC_ALIAS: &str =
    include_str!("fixtures/sveltekit_generated_runes/page-classic-alias.svelte");
const CLASSIC: &str = include_str!("fixtures/sveltekit_generated_runes/page-classic.svelte");
const LOADER: &str = include_str!("fixtures/sveltekit_generated_runes/loader.ts");
const LOADER_ALIAS: &str = include_str!("fixtures/sveltekit_generated_runes/loader-alias.ts");
const PLAIN_PAGE: &str = "<script>export let data;</script>\n<h1>{data.title}</h1>\n";
const PLAIN_LOADER: &str = "export function load(){return {title:'x'}}\n";
const PACKAGE: &str = r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"}}"#;
const UNTYPED_RUNES: &str = "<script>let { data } = $props();</script>\n<h1>{data.title}</h1>\n";

struct Route {
    name: &'static str,
    page: &'static str,
    loader: &'static str,
    leaf: &'static str,
    site: (u32, u32),
    target: (u32, u32),
}

const ROUTES: &[Route] = &[
    Route {
        name: "runes",
        page: PAGE_RUNES,
        loader: LOADER,
        leaf: "+page.server.ts",
        site: (3, 6),
        target: (2, 13),
    },
    Route {
        name: "runes-alias",
        page: PAGE_ALIAS,
        loader: LOADER_ALIAS,
        leaf: "+page.server.ts",
        site: (3, 6),
        target: (2, 13),
    },
    Route {
        name: "classic-alias",
        page: CLASSIC_ALIAS,
        loader: LOADER,
        leaf: "+page.server.ts",
        site: (3, 11),
        target: (2, 13),
    },
    Route {
        name: "loader-alias",
        page: CLASSIC,
        loader: LOADER_ALIAS,
        leaf: "+page.server.ts",
        site: (3, 11),
        target: (2, 13),
    },
    Route {
        name: "typed-control",
        page: CLASSIC,
        loader: LOADER,
        leaf: "+page.server.ts",
        site: (3, 11),
        target: (2, 13),
    },
    Route {
        name: "plain-control",
        page: PLAIN_PAGE,
        loader: PLAIN_LOADER,
        leaf: "+page.server.js",
        site: (1, 19),
        target: (1, 16),
    },
    Route {
        name: "runes-plain-control",
        page: UNTYPED_RUNES,
        loader: PLAIN_LOADER,
        leaf: "+page.server.js",
        site: (1, 14),
        target: (1, 16),
    },
];
const ALL: &[&str] = &[
    "classic-alias",
    "loader-alias",
    "plain-control",
    "runes",
    "runes-alias",
    "runes-plain-control",
    "typed-control",
];
const OTHER: &[&str] = &[
    "classic-alias",
    "loader-alias",
    "plain-control",
    "runes",
    "runes-plain-control",
    "typed-control",
];
const WITHOUT_GENERATED_RUNES: &[&str] = &[
    "classic-alias",
    "loader-alias",
    "plain-control",
    "runes-plain-control",
    "typed-control",
];
const PAGE_PATH: &str = "src/routes/runes-alias/+page.svelte";
const LOAD_PATH: &str = "src/routes/runes-alias/+page.server.ts";

fn put(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn fixture(root: &Path) {
    for route in ROUTES {
        put(
            root,
            &format!("src/routes/{}/+page.svelte", route.name),
            route.page,
        );
        put(
            root,
            &format!("src/routes/{}/{}", route.name, route.leaf),
            route.loader,
        );
    }
}

fn publish(st: &mut Store, root: &Path) -> Snapshot {
    index(st, root, "r", &Default::default()).unwrap();
    st.snapshot("r").unwrap().unwrap()
}

fn facts(s: &Snapshot) -> BTreeMap<String, cg_core::Edge> {
    let mut found = BTreeMap::new();
    for file in &s.files {
        for edge in file
            .edges
            .iter()
            .filter(|e| e.metadata["synthesizedBy"] == "sveltekit-page-data")
        {
            let route = file
                .path
                .strip_prefix("src/routes/")
                .unwrap()
                .strip_suffix("/+page.svelte")
                .unwrap();
            let expected = ROUTES.iter().find(|r| r.name == route).unwrap();
            let target_file = format!("src/routes/{route}/{}", expected.leaf);
            let dst = s.files.iter().find(|f| f.path == target_file).unwrap();
            let target = dst.nodes.iter().find(|n| n.id == edge.target).unwrap();
            assert_eq!(target.name, "load");
            assert_eq!(edge.source, format!("file:{}", file.path));
            assert_eq!(edge.kind, "references");
            assert_eq!(edge.provenance, "heuristic");
            assert_eq!(edge.metadata["basis"], "declared-server-loader");
            assert_eq!(edge.metadata["runtimeVerified"], false);
            assert_eq!(
                (edge.line, edge.column),
                (Some(expected.site.0), Some(expected.site.1))
            );
            assert_eq!(edge.metadata["targetFile"], target_file);
            assert_eq!(edge.metadata["targetLine"], expected.target.0);
            assert_eq!(edge.metadata["targetColumn"], expected.target.1);
            assert!(found.insert(route.into(), edge.clone()).is_none());
        }
    }
    found
}

fn raw(st: &Store) -> Vec<GraphFile> {
    let mut files = st
        .raw_cache("r")
        .unwrap()
        .into_iter()
        .map(|(_, f)| f)
        .filter(|f| f.path.starts_with("src/routes/"))
        .collect::<Vec<_>>();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

fn check(st: &mut Store, root: &Path, expected: &[&str]) -> Snapshot {
    let warm = publish(st, root);
    let fresh = publish(&mut Store::memory().unwrap(), root);
    assert_eq!(warm, fresh);
    assert_eq!(
        facts(&warm).keys().map(String::as_str).collect::<Vec<_>>(),
        expected
    );
    warm
}

#[test]
fn exact_generated_runes_and_named_aliases_stay_route_local_and_converge() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixture(root);
    let mut st = Store::memory().unwrap();
    check(&mut st, root, &[]);
    let raw_before = raw(&st);
    put(root, "package.json", PACKAGE);
    let initial = check(&mut st, root, ALL);
    assert_eq!(raw(&st), raw_before);
    let report = index(&mut st, root, "r", &Default::default()).unwrap();
    assert!(!report.published && report.extracted == 0);
    assert_eq!(st.snapshot("r").unwrap().unwrap(), initial);

    let page_negatives = [
        PAGE_ALIAS.replace("import type", "import"),
        PAGE_ALIAS.replace(
            "import type { PageData as RouteData }",
            "import { type PageData as RouteData }",
        ),
        PAGE_ALIAS.replace("./$types", "./foreign"),
        PAGE_ALIAS.replace("PageData as RouteData", "Other as RouteData"),
        PAGE_ALIAS.replace("PageData as RouteData", "PageData as RouteData, Other"),
        PAGE_ALIAS.replace("data: RouteData", "data: PageData"),
        PAGE_ALIAS.replace("data: RouteData", "data: Promise<RouteData>"),
        PAGE_ALIAS.replace("data: RouteData", "data?: RouteData"),
        PAGE_ALIAS.replace("data: RouteData", "readonly data: RouteData"),
        PAGE_ALIAS.replace("data: RouteData", "'data': RouteData"),
        PAGE_ALIAS.replace("data: RouteData", "data: RouteData, other: string"),
        PAGE_ALIAS.replace("{ data }:", "{ data: local }:"),
        PAGE_ALIAS.replace("{ data }:", "{ data = {title:'x'} }:"),
        PAGE_ALIAS.replace("{ data }:", "{ data, other }:"),
        PAGE_ALIAS.replace("{ data: RouteData }", "Record<string,RouteData>"),
        PAGE_ALIAS.replace("$props()", "$props<RouteData>()"),
        PAGE_ALIAS.replace("$props()", "$props?.()"),
        PAGE_ALIAS.replace("$props()", "$props(1)"),
        PAGE_ALIAS.replace("$props()", "fake.$props()"),
        PAGE_ALIAS.replace("$props()", "$props() as any"),
        PAGE_ALIAS.replace("let { data }", "const { data }"),
        PAGE_ALIAS.replace("let { data }", "const $props = () => ({});\nlet { data }"),
        PAGE_ALIAS.replace(
            "</script>",
            "</script>\n<script module>export const marker=1;</script>",
        ),
    ];
    for bad in page_negatives {
        assert_ne!(bad, PAGE_ALIAS);
        put(root, PAGE_PATH, &bad);
        check(&mut st, root, OTHER);
        put(root, PAGE_PATH, PAGE_ALIAS);
        check(&mut st, root, ALL);
    }
    let loader_negatives = [
        LOADER_ALIAS.replace("import type", "import"),
        LOADER_ALIAS.replace("./$types", "./foreign"),
        LOADER_ALIAS.replace("PageServerLoad as ServerLoader", "Other as ServerLoader"),
        LOADER_ALIAS.replace(
            "PageServerLoad as ServerLoader",
            "PageServerLoad as ServerLoader, Other",
        ),
        LOADER_ALIAS.replace("load: ServerLoader", "load: PageServerLoad"),
        LOADER_ALIAS.replace("load: ServerLoader", "load: Promise<ServerLoader>"),
        LOADER_ALIAS.replace("load: ServerLoader", "load"),
        LOADER_ALIAS.replace("() => ({title:'x'})", "1 as unknown as ServerLoader"),
    ];
    for bad in loader_negatives {
        assert_ne!(bad, LOADER_ALIAS);
        put(root, LOAD_PATH, &bad);
        check(&mut st, root, OTHER);
        put(root, LOAD_PATH, LOADER_ALIAS);
        check(&mut st, root, ALL);
    }
    assert_eq!(check(&mut st, root, ALL), initial);
    assert_eq!(raw(&st), raw_before);

    // Independent alias names are matched as bindings, not a hardcoded PD/PSL.
    put(
        root,
        PAGE_PATH,
        &PAGE_ALIAS.replace("RouteData", "PagePayload"),
    );
    put(
        root,
        LOAD_PATH,
        &LOADER_ALIAS.replace("ServerLoader", "LoadSignature"),
    );
    check(&mut st, root, ALL);
    put(root, PAGE_PATH, PAGE_ALIAS);
    put(root, LOAD_PATH, LOADER_ALIAS);
    assert_eq!(check(&mut st, root, ALL), initial);
    assert_eq!(raw(&st), raw_before);
}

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

#[test]
fn generated_rune_and_alias_still_require_held_package_sibling_and_source_authority() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fixture(root);
    put(root, "package.json", PACKAGE);
    let mut st = Store::memory().unwrap();
    let initial = check(&mut st, root, ALL);
    let raw_before = raw(&st);
    // Kit alone supports both modern and legacy Svelte. Only the exact
    // witnessed Svelte 5 declaration authorizes the new typed rune profile;
    // all older and classic/loader-alias relationships remain independent.
    for unproved in [
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"4.2.19"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"^5.28.2"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2","svelte":"5.28.2"}}"#,
        r#"{"dependencies":{"svelte":"5.28.2"},"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"}}"#,
        r#"{"dependencies":{"svelte":"4.2.19"},"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"}}"#,
        r#"{"dependencies":{"svelte":null},"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8"},"peerDependencies":{"svelte":"5.28.2"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8"},"optionalDependencies":{"svelte":"5.28.2"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"},"peerDependencies":{"svelte":"4.2.19"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"},"optionalDependencies":{"svelte":"4.2.19"}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"},"peerDependenciesMeta":{"svelte":{"optional":true}}}"#,
        r#"{"devDependencies":{"@sveltejs/kit":"2.20.8","svelte":"5.28.2"},"bundledDependencies":["svelte"]}"#,
    ] {
        put(root, "package.json", unproved);
        check(&mut st, root, WITHOUT_GENERATED_RUNES);
        assert_eq!(raw(&st), raw_before);
        put(root, "package.json", PACKAGE);
        assert_eq!(check(&mut st, root, ALL), initial);
    }
    put(
        root,
        "package.json",
        r#"{"dependencies":{"svelte":"5.28.2"},"devDependencies":{"@sveltejs/kit":"2.20.8"}}"#,
    );
    check(&mut st, root, ALL);
    assert_eq!(raw(&st), raw_before);
    put(root, "package.json", PACKAGE);
    assert_eq!(check(&mut st, root, ALL), initial);
    let competitor = "src/routes/runes-alias/$types.ts";
    put(root, ".ignore", &format!("{competitor}\n"));
    put(root, competitor, "export type PageData=unknown;");
    let shadowed = check(&mut st, root, OTHER);
    assert!(!shadowed.files.iter().any(|f| f.path == competitor));
    assert_eq!(raw(&st), raw_before);
    fs::remove_file(root.join(competitor)).unwrap();
    fs::remove_file(root.join(".ignore")).unwrap();
    assert_eq!(check(&mut st, root, ALL), initial);
    for competitor in [
        "$Types.d.ts",
        "+page.server.js",
        "+page@.svelte",
        "package.json",
    ] {
        let path = format!("src/routes/runes-alias/{competitor}");
        put(root, &path, "{}");
        check(&mut st, root, OTHER);
        fs::remove_file(root.join(path)).unwrap();
        assert_eq!(check(&mut st, root, ALL), initial);
    }
    let overlay = tempfile::tempdir().unwrap();
    for path in [PAGE_PATH, LOAD_PATH] {
        let artifact = overlay.path().join("overlay.scip");
        fs::write(
            &artifact,
            Artifact {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(root.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut db = Store::memory().unwrap();
        index(
            &mut db,
            root,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            facts(&db.snapshot("r").unwrap().unwrap())
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            OTHER
        );
    }
    fs::remove_file(root.join("package.json")).unwrap();
    check(&mut st, root, &[]);
    assert_eq!(raw(&st), raw_before);
    put(root, "package.json", PACKAGE);
    assert_eq!(check(&mut st, root, ALL), initial);
    let report = index(&mut st, root, "r", &Default::default()).unwrap();
    assert!(!report.published && report.extracted == 0);
}
