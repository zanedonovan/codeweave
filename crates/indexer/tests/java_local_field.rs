use cg_core::{Snapshot, Store};
use std::{fs, path::Path};
const APP: &str = "class Svc { public void run() { } }\nclass App {\n  private Svc svc;\n  public void go() { this.svc.run(); }\n}\n";
fn read(db: &mut Store, root: &Path) -> Snapshot {
    cg_indexer::index(db, root, "r", &Default::default()).unwrap();
    db.snapshot("r").unwrap().unwrap()
}
fn calls(s: &Snapshot) -> Vec<(String, String, u32, u32)> {
    let ids = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, &n.qualified_name))
        .collect::<std::collections::BTreeMap<_, _>>();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == "java-local-explicit-field-member")
        .map(|e| {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.metadata["dispatch"], "possible-virtual");
            assert_eq!(e.metadata["runtimeVerified"], false);
            (
                ids[&e.source].to_string(),
                ids[&e.target].to_string(),
                e.line.unwrap(),
                e.column.unwrap(),
            )
        })
        .collect()
}
#[test]
fn actual_same_unit_explicit_field_site_is_not_name_or_overload_guess() {
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path();
    let file = d.join("App.java");
    fs::write(&file, APP).unwrap();
    let mut db = Store::memory().unwrap();
    let positive = read(&mut db, d);
    let got = calls(&positive);
    assert_eq!(got, vec![("App::go".into(), "Svc::run".into(), 4, 21)]);
    for source in [
        APP.replace("this.svc.run()", "svc.run()"),
        APP.replace("public void run()", "private void run()"),
        APP.replace("public void run()", "static void run()"),
        APP.replace("public void run()", "public void run(int x)"),
        APP.replace("public void run()", "public void run(int... x)"),
        APP.replace(
            "public void run() { }",
            "public void run() { } public void run(int x) {}",
        ),
        APP.replace("private Svc svc", "private Svc[] svc"),
        APP.replace("private Svc svc", "private static Svc svc"),
        APP.replace("class Svc", "class Svc<T>"),
        APP.replace("class App", "class App extends Svc"),
        APP.replace("public void go()", "public static void go()"),
        format!("import java.util.List;\n{APP}"),
        APP.replace(
            "class App {",
            "class App { class Svc { public void run(){} }",
        ),
        APP.replace("class Svc { public void run() { } }", ""),
        format!("{APP}\nclass Svc {{public void run(){{}}}}"),
    ] {
        fs::write(&file, &source).unwrap();
        assert!(calls(&read(&mut db, d)).is_empty(), "{source}");
    }
    fs::write(&file, APP).unwrap();
    let warm = read(&mut db, d);
    assert_eq!(calls(&warm), got);
    assert_eq!(warm, read(&mut Store::memory().unwrap(), d));
}
#[test]
fn compiler_owned_same_unit_withholds_local_field_heuristic() {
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
    let temp = tempfile::tempdir().unwrap();
    let d = temp.path().join("repo");
    fs::create_dir(&d).unwrap();
    fs::write(d.join("App.java"), APP).unwrap();
    let artifact = temp.path().join("one.scip");
    fs::write(
        &artifact,
        Index {
            docs: vec![Doc {
                path: "App.java".into(),
                text: APP.into(),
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
    assert!(calls(&db.snapshot("r").unwrap().unwrap()).is_empty());
}
