use cg_core::{Snapshot, Store};
use cg_indexer::index;
use std::collections::{BTreeMap, BTreeSet};
fn fixture(s: &str) -> BTreeMap<String, String> {
    serde_json::from_str(s).unwrap()
}
fn run(files: BTreeMap<String, String>) -> Snapshot {
    let dir = tempfile::tempdir().unwrap();
    for (p, s) in files {
        std::fs::write(dir.path().join(p), s).unwrap();
    }
    let mut store = Store::memory().unwrap();
    index(&mut store, dir.path(), "r", &Default::default()).unwrap();
    store.snapshot("r").unwrap().unwrap()
}
fn callers(s: &Snapshot, target: &str) -> BTreeSet<String> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n))
        .collect::<BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "calls" && nodes[e.target.as_str()].qualified_name == target)
        .map(|e| nodes[e.source.as_str()].name.clone())
        .collect()
}
fn want(s: &[&str]) -> BTreeSet<String> {
    s.iter().map(|s| s.to_string()).collect()
}
#[test]
fn two_original_cpp_operator_projects_choose_typed_receiver_and_out_of_line_definition() {
    let s = run(fixture(include_str!("fixtures/member_syntax/3526.json")));
    assert_eq!(
        callers(&s, "V::operator+"),
        want(&["explicitCaller", "pointerCaller"])
    );
    assert_eq!(callers(&s, "V::operator[]"), want(&["subscriptCaller"]));
    assert_eq!(callers(&s, "V::get"), want(&["plainCaller"]));
    assert!(callers(&s, "Aaa::operator+").is_empty());
    assert!(callers(&s, "Aaa::operator[]").is_empty());
    let t = run(fixture(include_str!("fixtures/member_syntax/3554.json")));
    assert_eq!(callers(&t, "V::operator+"), want(&["add"]));
}
#[test]
fn private_ambiguous_mismatched_unknown_and_wrong_pointer_form_are_not_typed_calls() {
    let d = "struct V { V operator+(const V& b) const {return b;} };\n";
    let f = "V f(const V& a,const V& b){return a.operator+(b);}";
    for s in [
        format!("#define a unrelated\n{d}{f}"),
        format!("{d}{}", f.replace("a.operator", "a->operator")),
        format!("{d}{}", f.replace("const V& b)", "int b)")),
        format!("{}{}", d.replace("struct", "class"), f),
        format!("{}{}", d.replace("};", " V operator+(int b) const; };"), f),
        format!("{d}{}", f.replace("return a", "int q=0; return a")),
    ] {
        let v = run(BTreeMap::from([("a.cpp".into(), s)]));
        assert!(callers(&v, "V::operator+").is_empty());
    }
}
#[test]
fn original_companion_projects_index_with_partial_only_where_justified() {
    for (s, n) in [
        (include_str!("fixtures/member_syntax/3682.json"), 1),
        (include_str!("fixtures/member_syntax/3704.json"), 0),
        (include_str!("fixtures/member_syntax/3723.json"), 1),
    ] {
        let snap = run(fixture(s));
        assert_eq!(snap.files.len(), 1);
        assert_eq!(snap.files[0].diagnostics.len(), n);
        if s.contains("class Aaa") {
            assert_eq!(callers(&snap, "Foo::bar"), want(&["run"]));
        }
        if s.contains("class Config") {
            assert_eq!(callers(&snap, "Foo::build"), want(&["run"]));
        }
        assert!(callers(&snap, "Other::onlyOther").is_empty());
        assert!(callers(&snap, "Aaa::bar").is_empty());
    }
}

#[test]
fn parameter_that_could_dispatch_to_an_override_is_not_a_proven_concrete_body() {
    let src = "struct V { virtual int get() const{return 0;} };
struct D:V { int get() const override{return 1;} };
int maybe(const V& arg){return arg.get();}";
    let s = run(BTreeMap::from([("v.cpp".into(), src.into())]));
    assert!(!callers(&s, "V::get").contains("maybe"));
    assert!(!callers(&s, "D::get").contains("maybe"));
}
#[test]
fn unresolved_or_shadowed_companion_result_never_links_the_decoy() {
    let src = fixture(include_str!("fixtures/member_syntax/3682.json"))["Main.kt"].clone();
    for no in [
        src.replace("getInstance(): Foo", "getInstance(): Aaa"),
        src.replace("fun run() {", "val Foo = Aaa()\n    fun run() {"),
        src.replace("fun getInstance():", "fun getInstance(x:Int):"),
        src.replace("fun bar() {}\n}", "private fun bar() {}\n}"),
        src.replace("fun bar() {}\n}", "fun bar(i:Int) {}\n    fun bar() {}\n}"),
    ] {
        let x = run(BTreeMap::from([("Main.kt".into(), no)]));
        assert!(callers(&x, "Foo::bar").is_empty());
        assert!(callers(&x, "Aaa::bar").is_empty());
    }
    let x = run(BTreeMap::from([
        ("Main.kt".into(), src),
        ("Duplicate.kt".into(), "class Foo\n".into()),
    ]));
    assert!(callers(&x, "Foo::bar").is_empty());
}
#[test]
fn raw_cache_and_unrelated_parse_failure_preserve_source_free_recovered_graph() {
    use cg_indexer::IndexOptions;
    let dir = tempfile::tempdir().unwrap();
    let fs = fixture(include_str!("fixtures/member_syntax/3554.json"));
    for (p, s) in &fs {
        std::fs::write(dir.path().join(p), s).unwrap()
    }
    let mut db = Store::memory().unwrap();
    let opts = IndexOptions {
        store_source: false,
        ..Default::default()
    };
    let cold = index(&mut db, dir.path(), "r", &opts).unwrap();
    let a = db.snapshot("r").unwrap().unwrap();
    assert_eq!(cold.parse_recovery_files, 1);
    assert!(a.files.iter().all(|f| f.source.is_none()));
    let warm = index(&mut db, dir.path(), "r", &opts).unwrap();
    assert_eq!(warm.parse_recovery_files, 1);
    assert_eq!(warm.reused, 3);
    std::fs::write(
        dir.path().join("app.cpp"),
        format!("{}\nint broken=(;", fs["app.cpp"]),
    )
    .unwrap();
    assert!(index(&mut db, dir.path(), "r", &opts).is_err());
    assert_eq!(db.snapshot("r").unwrap().unwrap(), a);
}
#[test]
fn exact_compiler_documents_suppress_both_scoped_resolvers() {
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
    let mut files = fixture(include_str!("fixtures/member_syntax/3682.json"));
    files.extend(fixture(include_str!("fixtures/member_syntax/3526.json")));
    let mut docs = vec![];
    for (p, s) in files {
        std::fs::write(repo.join(&p), &s).unwrap();
        docs.push(Doc {
            path: p,
            text: s,
            encoding: 1,
        })
    }
    let scip = d.path().join("types.scip");
    std::fs::write(&scip, Idx { docs }.encode_to_vec()).unwrap();
    let mut db = Store::memory().unwrap();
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
    let x = db.snapshot("r").unwrap().unwrap();
    assert!(x.files.iter().all(|f| f
        .nodes
        .iter()
        .any(|n| n.metadata.get("scipDocumentHash").is_some())));
    assert!(x.files.iter().flat_map(|f| &f.edges).all(|e| !matches!(
        e.metadata["evidence"].as_str(),
        Some("cpp-declared-parameter-member" | "kotlin-local-companion-result")
    )));
}
