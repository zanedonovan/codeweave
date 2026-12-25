use cg_core::{Snapshot, Store};
use std::{collections::BTreeSet, fs, path::Path};

const CALLER: &str = "package svc;\nimport model.User;\npublic class UserService {\n    public String describe(User user) {\n        user.setActive(true);\n        return user.getName();\n    }\n}\n";
const USER: &str = "package model;\npublic class User {\n    private String name;\n    private boolean active;\n    public String getName() { return name; }\n    public void setActive(boolean active) { this.active = active; }\n}\n";
const DATA: &str = "package model;\nimport lombok.Data;\n@Data\npublic class User {\n    private String name;\n    private boolean active;\n}\n";
fn write(root: &Path, path: &str, body: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}
fn fixture(root: &Path, model: &str) {
    write(root, "svc/UserService.java", CALLER);
    write(root, "model/User.java", model);
    write(
        root,
        "other/User.java",
        &USER.replace("package model;", "package other;"),
    );
}
fn read(db: &mut Store, root: &Path) -> Snapshot {
    cg_indexer::index(db, root, "r", &Default::default()).unwrap();
    db.snapshot("r").unwrap().unwrap()
}
type Row = (String, String, u32, u32, bool);
fn links(s: &Snapshot) -> BTreeSet<Row> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert!(s.files.iter().all(|f| f.source.is_none()));
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["basis"] == "java-imported-parameter-member")
        .map(|e| {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["dispatch"], "possible-virtual");
            assert_eq!(e.metadata["runtimeVerified"], false);
            let caller = nodes[&e.source];
            let target = nodes[&e.target];
            let modeled = target.metadata["model"] == "lombok-source-projection";
            if modeled {
                assert_eq!(target.metadata["processorVerified"], false);
                assert_eq!(e.metadata["processorVerified"], false);
            } else {
                assert!(e.metadata["processorVerified"].is_null());
            }
            assert_eq!(caller.file_path, "svc/UserService.java");
            assert_eq!(target.file_path, "model/User.java");
            (
                caller.qualified_name.clone(),
                target.qualified_name.clone(),
                e.line.unwrap(),
                e.column.unwrap(),
                modeled,
            )
        })
        .collect()
}
fn expected(modeled: bool) -> BTreeSet<Row> {
    BTreeSet::from([
        (
            "svc::UserService::describe".into(),
            "model::User::getName".into(),
            6,
            15,
            modeled,
        ),
        (
            "svc::UserService::describe".into(),
            "model::User::setActive".into(),
            5,
            8,
            modeled,
        ),
    ])
}
#[test]
fn explicit_parameter_calls_bind_only_the_imported_class() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fixture(root, USER);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(links(&first), expected(false));
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    assert_eq!(store.snapshot("r").unwrap().unwrap(), first);
    for source in [
        CALLER.replace("import model.User;", ""),
        CALLER.replace("import model.User;", "import model.*;"),
        CALLER.replace(
            "import model.User;",
            "import model.User; import other.User;",
        ),
        CALLER.replace(
            "import model.User;",
            "import model.User; import model.User;",
        ),
        CALLER.replace(
            "user.setActive(true);",
            "user = new User(); user.setActive(true);",
        ),
        CALLER.replace("user.setActive(true);", "user.setActive(1);"),
        CALLER.replace("User user", "User[] user"),
        CALLER.replace("User user", "User user, boolean flag"),
        CALLER.replace("class UserService {", "class UserService { class User {}"),
        CALLER.replace("public String describe", "public <User> String describe"),
    ] {
        write(root, "svc/UserService.java", &source);
        assert!(links(&read(&mut store, root)).is_empty(), "{source}");
    }
    write(root, "svc/UserService.java", CALLER);
    write(root, "svc/User.java", "package svc; public class User {}");
    assert!(links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("svc/User.java")).unwrap();
    write(root, "clash/User.java", USER);
    assert!(links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("clash/User.java")).unwrap();
    let restored = read(&mut store, root);
    assert_eq!(links(&restored), expected(false));
    assert_eq!(restored, read(&mut Store::memory().unwrap(), root));
}
#[test]
fn rejects_inaccessible_overloaded_and_wrong_signature_members() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fixture(root, USER);
    let mut store = Store::memory().unwrap();
    assert_eq!(links(&read(&mut store, root)), expected(false));
    for (model, remaining) in [
        (USER.replace("public String getName()", "private String getName()"), "setActive"),
        (USER.replace("public String getName()", "public static String getName()"), "setActive"),
        (USER.replace("public String getName()", "public String getName(boolean flag)"), "setActive"),
        (USER.replace("public String getName()", "public boolean getName()"), "setActive"),
        (USER.replace("public void setActive(boolean active)", "public void setActive(int active)"), "getName"),
        (USER.replace("public void setActive(boolean active)", "public void setActive(boolean... active)"), "getName"),
        (USER.replace("public String getName() { return name; }", "public String getName() { return name; } private String getName(int choice) { return name; }"), "setActive"),
    ] {
        write(root, "model/User.java", &model);
        let got = links(&read(&mut store, root));
        assert_eq!(got.len(), 1, "{model}");
        assert!(got.iter().all(|row| row.1.ends_with(remaining)), "{model}");
    }
    write(
        root,
        "model/User.java",
        &USER.replace("class User", "class User extends Base"),
    );
    assert!(links(&read(&mut store, root)).is_empty());
    write(root, "model/User.java", USER);
    assert_eq!(links(&read(&mut store, root)), expected(false));
}
#[test]
fn modeled_accessors_keep_processor_uncertainty_and_retract_with_scope() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fixture(root, DATA);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(links(&first), expected(true));
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    write(
        root,
        "model/lombok.config",
        "lombok.accessors.fluent = true\n",
    );
    assert!(links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("model/lombok.config")).unwrap();
    assert_eq!(links(&read(&mut store, root)), expected(true));
    write(
        root,
        "fake/Data.java",
        "package lombok; public @interface Data {}",
    );
    assert!(links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("fake/Data.java")).unwrap();
    write(
        root,
        "model/User.java",
        &DATA.replace("import lombok.Data;", "import audit.Data;"),
    );
    assert!(links(&read(&mut store, root)).is_empty());
    write(root, "model/User.java", DATA);
    let restored = read(&mut store, root);
    assert_eq!(links(&restored), expected(true));
    assert_eq!(restored, read(&mut Store::memory().unwrap(), root));
}
#[test]
fn compiler_owned_either_endpoint_withholds_source_candidate() {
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
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("repo");
    fixture(&root, USER);
    for (path, text) in [("svc/UserService.java", CALLER), ("model/User.java", USER)] {
        let artifact = d.path().join("one.scip");
        fs::write(
            &artifact,
            Index {
                docs: vec![Doc {
                    path: path.into(),
                    text: text.into(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut store = Store::memory().unwrap();
        cg_indexer::index(
            &mut store,
            &root,
            "r",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(links(&store.snapshot("r").unwrap().unwrap()).is_empty());
    }
}
