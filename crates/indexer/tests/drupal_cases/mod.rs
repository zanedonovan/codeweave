use cg_core::Store;
use cg_indexer::index;
use std::{fs, path::Path};
const MAN: &str = r#"{"require":{"drupal/core-recommended":"~10.5"}}"#;
const CONFIG: &str = r#"news.item:
  path: '/story'
  defaults:
    _controller: '\Drupal\news\Controller\Article::show'
"#;
const HANDLER:&str="<?php\nnamespace Drupal\\news\\Controller;\nclass Article {\n public function show() {return 'ok';}\n}\n";
const MODULE: &str = "web/modules/custom/news";
const FILE: &str = "src/Controller/Article.php";
fn put(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap()
}
fn edges(store: &mut Store, p: &Path) -> Vec<(String, String)> {
    index(store, p, "news", &Default::default()).unwrap();
    let snap = store.snapshot("news").unwrap().unwrap();
    snap.files
        .iter()
        .flat_map(|f| f.edges.iter())
        .filter(|e| e.metadata["synthesizedBy"] == "drupal-declared-controller")
        .map(|e| {
            assert_eq!(e.kind, "references");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let n = snap
                .files
                .iter()
                .flat_map(|f| f.nodes.iter())
                .find(|n| n.id == e.target)
                .unwrap();
            (n.file_path.clone(), n.name.clone())
        })
        .collect()
}
#[test]
fn exact_controller_source_and_warm_abstention() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path();
    let m = p.join(MODULE);
    let controller = m.join(FILE);
    let route = m.join("news.routing.yml");
    let mut db = Store::memory().unwrap();
    put(&p.join("composer.json"), MAN);
    put(&controller, HANDLER);
    put(&route, CONFIG);
    put(
        &p.join("extra/Article.php"),
        &HANDLER.replace("Drupal\\news", "Other\\news"),
    );
    let want = vec![(format!("{MODULE}/{FILE}"), "show".to_string())];
    assert_eq!(edges(&mut db, p), want);
    for changed in [
        HANDLER.replace("public", "private"),
        HANDLER.replace("public", "public static"),
        HANDLER.replace("news", "sports"),
        HANDLER.replace("show", "elsewhere"),
    ] {
        put(&controller, &changed);
        assert!(edges(&mut db, p).is_empty());
    }
    put(&controller, HANDLER);
    for yaml in [
        CONFIG.replace("defaults:", "requirements:"),
        CONFIG.replace("::show", ":show"),
        CONFIG.replace("_controller:", "_form:"),
        CONFIG.replace("  defaults:", "  note: |\n    defaults:"),
        CONFIG.replace("  defaults:", "  defaults: {}\n  defaults:"),
    ] {
        put(&route, &yaml);
        assert!(edges(&mut db, p).is_empty());
    }
    put(&route, CONFIG);
    put(&m.join("src/composer.json"), "{}");
    assert!(edges(&mut db, p).is_empty());
    fs::remove_file(m.join("src/composer.json")).unwrap();
    put(&p.join("elsewhere/decoy.php"), HANDLER);
    assert!(edges(&mut db, p).is_empty());
    fs::remove_file(p.join("elsewhere/decoy.php")).unwrap();
    put(
        &p.join("composer.json"),
        r#"{"require":{"drupal/core":"^10"},"autoload":{"psr-4":{"Drupal\\news\\":"decoy/"}}}"#,
    );
    assert!(edges(&mut db, p).is_empty());
    put(&p.join("composer.json"), MAN);
    assert_eq!(edges(&mut db, p), want);
}
#[test]
fn yaml_opaque_scalar_and_nested_map_never_supply_handler() {
    use cg_indexer::route_candidates::inspect;
    let valid = inspect("drupal", "m/m.routing.yml", CONFIG).unwrap();
    assert_eq!(valid.nodes.len(), 1);
    assert_eq!(valid.references.len(), 1);
    let embedded = CONFIG
        .replace("  defaults:", "  info: |\n    defaults:")
        .replace("    _controller:", "    _controller:");
    let wrong = inspect("drupal", "m/m.routing.yml", &embedded).unwrap();
    assert!(wrong.references.is_empty());
    let fake = "doc:\n  info: |\n    path: '/not-a-route'\n    _controller: 'Decoy::run'\n";
    assert!(inspect("drupal", "m/m.routing.yml", fake)
        .unwrap()
        .nodes
        .is_empty());
}
#[test]
fn separate_projects_and_compiler_owned_files_do_not_cross_link() {
    use cg_indexer::IndexOptions;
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
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    let mut db = Store::memory().unwrap();
    for root in ["one", "two"] {
        let p = repo.join(root);
        put(&p.join("composer.json"), MAN);
        let m = p.join(MODULE);
        put(&m.join("news.routing.yml"), CONFIG);
        put(&m.join(FILE), HANDLER);
    }
    let mut actual = edges(&mut db, &repo);
    actual.sort();
    assert_eq!(
        actual,
        vec![
            (format!("one/{MODULE}/{FILE}"), "show".into()),
            (format!("two/{MODULE}/{FILE}"), "show".into())
        ]
    );
    for covered in [
        format!("one/{MODULE}/{FILE}"),
        format!("one/{MODULE}/news.routing.yml"),
    ] {
        let mut db = Store::memory().unwrap();
        let artifact = d.path().join("compiler.scip");
        let text = fs::read_to_string(repo.join(&covered)).unwrap();
        fs::write(
            &artifact,
            Artifact {
                docs: vec![Doc {
                    path: covered,
                    text,
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(
            &mut db,
            &repo,
            "news",
            &IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        let snap = db.snapshot("news").unwrap().unwrap();
        let owners: Vec<_> = snap
            .files
            .iter()
            .filter(|f| {
                f.edges
                    .iter()
                    .any(|e| e.metadata["synthesizedBy"] == "drupal-declared-controller")
            })
            .map(|f| &f.path)
            .collect();
        assert_eq!(owners, vec![&format!("two/{MODULE}/news.routing.yml")]);
    }
}
#[test]
fn nested_functions_and_dynamic_or_duplicate_mapping_keys_are_not_declarations() {
    use cg_indexer::route_candidates::{drupal::detects, inspect};
    for src in [
        CONFIG
            .replace("  defaults:", "  settings:\n    defaults:")
            .replace("    _controller:", "      _controller:"),
        CONFIG.replace("  defaults:", "  defaults: &x"),
        CONFIG.replace("    _controller:", "    _controller: X\n    _controller:"),
        CONFIG.replace("  defaults:", "  defaults:\n    <<: *common"),
    ] {
        assert!(
            inspect("drupal", "m/m.routing.yml", &src)
                .unwrap()
                .references
                .is_empty(),
            "{src}"
        );
    }
    assert!(detects(
        None,
        &["one/n.info.yml".into(), "one/n.module".into()]
    ));
    assert!(!detects(
        None,
        &["one/n.info.yml".into(), "two/n.module".into()]
    ));
    assert!(inspect(
        "drupal",
        "demo/demo.module",
        "<?php class X {function demo_form_alter() {}}"
    )
    .unwrap()
    .references
    .is_empty());
}
