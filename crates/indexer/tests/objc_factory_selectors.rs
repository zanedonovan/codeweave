use cg_core::{Edge, Snapshot, Store};
use cg_indexer::index;
use std::collections::BTreeMap;
const TYPED: &str = include_str!("fixtures/objc_factory/4397.m");
const BASE: &str = include_str!("fixtures/objc_factory/4426.m");
const ABSENT: &str = include_str!("fixtures/objc_factory/4459.m");
const SELF: &str = include_str!("fixtures/objc_factory/4486.m");
fn run(files: &[(&str, &str)]) -> Snapshot {
    let dir = tempfile::tempdir().unwrap();
    for (p, s) in files {
        std::fs::write(dir.path().join(p), s).unwrap();
    }
    let mut db = Store::memory().unwrap();
    index(&mut db, dir.path(), "r", &Default::default()).unwrap();
    db.snapshot("r").unwrap().unwrap()
}
fn edges(s: &Snapshot) -> Vec<(&str, &str, &Edge)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n.qualified_name.as_str()))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .map(|e| (nodes[e.source.as_str()], nodes[e.target.as_str()], e))
        .collect()
}
#[test]
fn three_original_nested_sends_navigate_signed_declared_selector_but_factory_source_returns_nil() {
    for (src, want, ty) in [
        (TYPED, "Bar::doIt", "Bar"),
        (BASE, "Base::render", "Widget"),
        (SELF, "Cache::clearAll", "Cache"),
    ] {
        let snap = run(&[("main.m", src)]);
        let edges = edges(&snap);
        let rows = edges
            .iter()
            .filter(|(from, to, e)| from.ends_with("::run") && *to == want && e.kind == "calls")
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1, "{want}: {edges:#?}");
        let e = &rows[0].2;
        assert_eq!(e.metadata["dispatch"], "static-selector-navigation");
        assert_eq!(e.metadata["indexedFactoryBodyReturnsNil"], true);
        assert_eq!(e.metadata["runtimeVerified"], false);
        assert_eq!(e.metadata["declaredResultClass"], ty);
        assert!(!edges.iter().any(|(from, to, e)| from.ends_with("::run")
            && to.starts_with("Decoy::")
            && e.kind == "calls"));
    }
    assert!(!edges(&run(&[("main.m", ABSENT)]))
        .iter()
        .any(|(from, to, e)| from.ends_with("::run")
            && *to == "Other::onlyOther"
            && e.kind == "calls"));
}
#[test]
fn wrong_type_selector_sign_ambiguity_shadow_unknown_environment_and_duplicates_abstain() {
    for src in [
        TYPED.replace("+ (Bar *)create;", "+ (Decoy *)create;"),
        TYPED.replace("+ (Bar *)create;", "+ (Bar *)create;\n+ (Bar *)create;"),
        TYPED.replace("+ (Bar *)create;", "- (Bar *)create;"),
        TYPED.replace("- (void)doIt;", "+ (void)doIt;"),
        TYPED.replace("[[Foo create] doIt]", "[[Foo create] doIt:1]"),
        TYPED.replace("[[Foo create] doIt]", "id Foo = nil; [[Foo create] doIt]"),
        format!("#define Foo Decoy\n{TYPED}"),
        BASE.replace("@interface Base : NSObject", "@interface Base : Widget")
            .replace("- (void)render;", "- (void)other;")
            .replace("- (void)render {}", "- (void)other {}"),
        format!("{TYPED}\n@interface Foo(Extra)\n@end\n"),
        TYPED
            .replace("+ (Bar *)create;", "+ (id)create;")
            .replace("+ (Bar *)create {", "+ (id)create {"),
    ] {
        let snap = run(&[("main.m", &src)]);
        assert!(
            !edges(&snap)
                .iter()
                .any(|(_, _, e)| e.metadata["evidence"] == "objc-declared-factory-selector"),
            "{src}"
        );
    }
    let s = run(&[("a.m", TYPED), ("b.m", TYPED)]);
    assert!(!edges(&s)
        .iter()
        .any(|(_, _, e)| e.metadata["evidence"] == "objc-declared-factory-selector"));
}
#[test]
fn non_nil_factory_body_is_not_reported_as_literal_nil() {
    let s = run(&[("a.m", &TYPED.replace("return nil;", "return [Bar new];"))]);
    let e = edges(&s);
    let rows = e
        .iter()
        .filter(|(_, _, q)| q.metadata["evidence"] == "objc-declared-factory-selector")
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    let q = &rows[0].2;
    assert_eq!(q.metadata["indexedFactoryBodyReturnsNil"], false);
    assert_eq!(q.metadata["runtimeVerified"], false);
}
#[test]
fn same_source_compiler_file_replaces_heuristic_nested_selector_on_reindex() {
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
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    std::fs::write(repo.join("main.m"), TYPED).unwrap();
    let mut db = Store::memory().unwrap();
    index(&mut db, &repo, "r", &Default::default()).unwrap();
    let old = db.snapshot("r").unwrap().unwrap();
    assert_eq!(
        edges(&old)
            .iter()
            .filter(|(_, _, e)| e.metadata["evidence"] == "objc-declared-factory-selector")
            .count(),
        1
    );
    let scip = d.path().join("types.scip");
    std::fs::write(
        &scip,
        Idx {
            docs: vec![Doc {
                path: "main.m".into(),
                text: TYPED.into(),
                encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    index(
        &mut db,
        &repo,
        "r",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    let now = db.snapshot("r").unwrap().unwrap();
    assert!(now.files[0]
        .nodes
        .iter()
        .any(|n| n.metadata.get("scipDocumentHash").is_some()));
    assert_eq!(
        edges(&now)
            .iter()
            .filter(|(_, _, e)| e.metadata["evidence"] == "objc-declared-factory-selector")
            .count(),
        0
    );
}
