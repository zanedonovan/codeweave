use cg_core::{Snapshot, Store};
use std::{collections::BTreeSet, fs, path::Path};

#[path = "java_parameters/nonpublic.rs"]
mod nonpublic;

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
    links_for(s, "java-imported-parameter-member")
}
fn field_links(s: &Snapshot) -> BTreeSet<Row> {
    links_for(s, "java-imported-field-member")
}
fn qualified_parameter_links(s: &Snapshot) -> BTreeSet<Row> {
    links_for(s, "java-qualified-parameter-member")
}
fn qualified_field_links(s: &Snapshot) -> BTreeSet<Row> {
    links_for(s, "java-qualified-field-member")
}
fn links_for(s: &Snapshot, basis: &str) -> BTreeSet<Row> {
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
        .filter(|e| e.metadata["basis"] == basis)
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
    let qparam = qualified_parameter();
    let qfield = qualified_field();
    for caller in [CALLER, FIELD_CALLER, qparam.as_str(), qfield.as_str()] {
        write(&root, "svc/UserService.java", caller);
        for (path, text) in [("svc/UserService.java", caller), ("model/User.java", USER)] {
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
            let snapshot = store.snapshot("r").unwrap().unwrap();
            assert!(links(&snapshot).is_empty());
            assert!(field_links(&snapshot).is_empty());
            assert!(qualified_parameter_links(&snapshot).is_empty());
            assert!(qualified_field_links(&snapshot).is_empty());
        }
    }
}

const FIELD_CALLER: &str = "package svc;\nimport model.User;\npublic class UserService {\n    private final User user;\n    public UserService(User user) { this.user = user; }\n    public String describe() { return this.user.getName(); }\n    public void activate() { user.setActive(true); }\n}\n";
fn field_fixture(root: &Path, model: &str) {
    fixture(root, model);
    write(root, "svc/UserService.java", FIELD_CALLER);
}
fn expected_fields(modeled: bool) -> BTreeSet<Row> {
    BTreeSet::from([
        (
            "svc::UserService::describe".into(),
            "model::User::getName".into(),
            6,
            38,
            modeled,
        ),
        (
            "svc::UserService::activate".into(),
            "model::User::setActive".into(),
            7,
            29,
            modeled,
        ),
    ])
}
#[test]
fn explicit_imported_instance_field_binds_this_and_bare_receiver() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    field_fixture(root, USER);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(field_links(&first), expected_fields(false));
    assert!(links(&first).is_empty());
    let raw = store.raw_cache("r").unwrap();
    let source = &raw
        .iter()
        .find(|(_, f)| f.path == "svc/UserService.java")
        .unwrap()
        .1;
    let refs: BTreeSet<_> = source
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls")
        .map(|r| (r.reference_name.as_str(), r.line, r.column))
        .collect();
    assert!(refs.contains(&("user.getName", 6, 38)) && refs.contains(&("user.setActive", 7, 29)));
    let published = first.files.iter().find(|f| f.path == source.path).unwrap();
    assert_eq!(published.references, source.references);
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    let qualified = FIELD_CALLER
        .replace("import model.User;\n", "")
        .replace("final User user", "final model.User user")
        .replace("UserService(User user)", "UserService(model.User user)");
    write(root, "svc/UserService.java", &qualified);
    let absent = read(&mut store, root);
    assert!(field_links(&absent).is_empty());
    assert_eq!(
        qualified_field_links(&absent),
        shifted(expected_fields(false))
    );
    assert_eq!(absent, read(&mut Store::memory().unwrap(), root));
    write(root, "svc/UserService.java", FIELD_CALLER);
    assert_eq!(read(&mut store, root), first);
    assert_eq!(first, read(&mut Store::memory().unwrap(), root));
}
#[test]
fn imported_field_constructor_and_binding_vetoes() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    field_fixture(root, USER);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(field_links(&first), expected_fields(false));
    for caller in [
        FIELD_CALLER.replace("private final User user;", "private User user;"),
        FIELD_CALLER.replace("private final User user;", "private static User user;"),
        FIELD_CALLER.replace(
            "private final User user;",
            "private final User user = new User();",
        ),
        FIELD_CALLER.replace(
            "private final User user;",
            "private final User user, other;",
        ),
        FIELD_CALLER.replace("private final User user;", "private final User[] user;"),
        FIELD_CALLER.replace("this.user = user;", "this.user = new User();"),
        FIELD_CALLER.replace(
            "this.user = user;",
            "this.user = user; user.setActive(true);",
        ),
        FIELD_CALLER.replace(
            "UserService(User user)",
            "UserService(User user, boolean flag)",
        ),
        FIELD_CALLER.replace(
            "import model.User;",
            "import model.User; import other.User;",
        ),
        FIELD_CALLER.replace("class UserService {", "class UserService extends Base {"),
    ] {
        write(root, "svc/UserService.java", &caller);
        assert!(field_links(&read(&mut store, root)).is_empty(), "{caller}");
    }
    write(
        root,
        "svc/UserService.java",
        &FIELD_CALLER.replace("void activate()", "void activate(User user)"),
    );
    let shadowed = field_links(&read(&mut store, root));
    assert_eq!(shadowed.len(), 1);
    assert!(shadowed.iter().all(|r| r.0.ends_with("describe")));
    write(
        root,
        "svc/UserService.java",
        &FIELD_CALLER.replace(
            "user.setActive(true);",
            "User user = new User(); user.setActive(true);",
        ),
    );
    let local = field_links(&read(&mut store, root));
    assert_eq!(local, shadowed);
    write(root, "svc/UserService.java", FIELD_CALLER);
    write(root, "svc/User.java", "package svc; public class User {}");
    assert!(field_links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("svc/User.java")).unwrap();
    assert_eq!(read(&mut store, root), first);
    fs::rename(
        root.join("model/User.java"),
        root.join("model/Renamed.java"),
    )
    .unwrap();
    assert!(field_links(&read(&mut store, root)).is_empty());
    fs::rename(
        root.join("model/Renamed.java"),
        root.join("model/User.java"),
    )
    .unwrap();
    assert_eq!(read(&mut store, root), first);
}
#[test]
fn imported_field_reuses_target_visibility_signature_and_projection() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    field_fixture(root, USER);
    let mut store = Store::memory().unwrap();
    assert_eq!(field_links(&read(&mut store, root)), expected_fields(false));
    write(
        root,
        "model/User.java",
        &USER.replace("public String getName()", "private String getName()"),
    );
    let one = field_links(&read(&mut store, root));
    assert_eq!(one.len(), 1);
    assert!(one.iter().all(|r| r.1.ends_with("setActive")));
    write(
        root,
        "model/User.java",
        &USER.replace(
            "public void setActive(boolean active)",
            "public void setActive(int active)",
        ),
    );
    let one = field_links(&read(&mut store, root));
    assert_eq!(one.len(), 1);
    assert!(one.iter().all(|r| r.1.ends_with("getName")));
    write(root, "model/User.java", DATA);
    let modeled = read(&mut store, root);
    assert_eq!(field_links(&modeled), expected_fields(true));
    assert_eq!(modeled, read(&mut Store::memory().unwrap(), root));
}

fn qualified_parameter() -> String {
    CALLER
        .replace("import model.User;\n", "")
        .replace("describe(User user)", "describe(model.User user)")
}
fn qualified_field() -> String {
    FIELD_CALLER
        .replace("import model.User;\n", "")
        .replace("final User user", "final model.User user")
        .replace("UserService(User user)", "UserService(model.User user)")
}
fn shifted(rows: BTreeSet<Row>) -> BTreeSet<Row> {
    rows.into_iter()
        .map(|(a, b, l, c, m)| (a, b, l - 1, c, m))
        .collect()
}
#[test]
fn explicit_qualified_types_share_provider_without_fabricated_import() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fixture(root, USER);
    let mut store = Store::memory().unwrap();
    let qualified = qualified_parameter();
    write(root, "svc/UserService.java", &qualified);
    let first = read(&mut store, root);
    assert_eq!(qualified_parameter_links(&first), shifted(expected(false)));
    assert!(links(&first).is_empty());
    let raw = store.raw_cache("r").unwrap();
    let source = &raw
        .iter()
        .find(|(_, f)| f.path == "svc/UserService.java")
        .unwrap()
        .1;
    assert!(
        !source
            .references
            .iter()
            .any(|r| r.reference_kind == "imports")
    );
    let types: BTreeSet<_> = source
        .references
        .iter()
        .filter(|r| r.reference_kind == "references")
        .map(|r| (r.reference_name.as_str(), r.line, r.column))
        .collect();
    assert!(types.contains(&("model", 3, 27)) && types.contains(&("User", 3, 33)));
    assert_eq!(
        first
            .files
            .iter()
            .find(|f| f.path == source.path)
            .unwrap()
            .references,
        source.references
    );
    let explicit_other = qualified.replace("package svc;", "package svc;\nimport other.User;");
    write(root, "svc/UserService.java", &explicit_other);
    assert_eq!(
        qualified_parameter_links(&read(&mut store, root)),
        expected(false)
    );
    write(root, "svc/User.java", "package svc; public class User {}");
    assert_eq!(
        qualified_parameter_links(&read(&mut store, root)),
        expected(false)
    );
    fs::remove_file(root.join("svc/User.java")).unwrap();
    write(root, "svc/UserService.java", &qualified);
    assert_eq!(read(&mut store, root), first);
    assert_eq!(read(&mut Store::memory().unwrap(), root), first);
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );

    write(root, "svc/UserService.java", &qualified_field());
    let field = read(&mut store, root);
    assert_eq!(
        qualified_field_links(&field),
        shifted(expected_fields(false))
    );
    assert!(field_links(&field).is_empty());
    assert_eq!(read(&mut Store::memory().unwrap(), root), field);
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    write(root, "model/User.java", DATA);
    assert_eq!(
        qualified_field_links(&read(&mut store, root)),
        shifted(expected_fields(true))
    );
}
#[test]
fn explicit_qualified_prefix_competitors_and_invalid_type_syntax_abstain() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fixture(root, USER);
    let mut store = Store::memory().unwrap();
    let qualified = qualified_parameter();
    write(root, "svc/UserService.java", &qualified);
    let first = read(&mut store, root);
    assert_eq!(qualified_parameter_links(&first), shifted(expected(false)));
    write(root, "svc/model.java", "package svc; public class model {}");
    assert!(qualified_parameter_links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("svc/model.java")).unwrap();
    assert_eq!(read(&mut store, root), first);
    write(
        root,
        "other/model.java",
        "package other; public class model {}",
    );
    write(
        root,
        "svc/UserService.java",
        &qualified.replace("package svc;", "package svc;\nimport other.model;"),
    );
    assert!(qualified_parameter_links(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("other/model.java")).unwrap();
    for caller in [
        qualified.replace("model.User user", "unknown.User user"),
        qualified.replace("model.User user", "model /* comment */ . User user"),
        qualified.replace("model.User user", "model.User<String> user"),
        qualified.replace("model.User user", "model.User[] user"),
        qualified.replace("model.User user", "User user"),
    ] {
        write(root, "svc/UserService.java", &caller);
        assert!(
            qualified_parameter_links(&read(&mut store, root)).is_empty(),
            "{caller}"
        );
    }
    write(root, "svc/UserService.java", &qualified);
    assert_eq!(read(&mut store, root), first);
    write(
        root,
        "svc/UserService.java",
        &qualified_field().replace("UserService(model.User user)", "UserService(User user)"),
    );
    assert!(qualified_field_links(&read(&mut store, root)).is_empty());
    write(root, "svc/UserService.java", &qualified_field());
    assert_eq!(
        qualified_field_links(&read(&mut store, root)),
        shifted(expected_fields(false))
    );
    write(root, "svc/model.java", "package svc; public class model {}");
    assert!(qualified_field_links(&read(&mut store, root)).is_empty());
}
#[test]
fn multi_component_qualified_type_intermediate_prefix_veto() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    write(
        root,
        "outer/inner/User.java",
        &USER.replace("package model;", "package outer.inner;"),
    );
    let caller = qualified_parameter().replace("model.User user", "outer.inner.User user");
    write(root, "svc/UserService.java", &caller);
    let mut store = Store::memory().unwrap();
    let count = |s: &Snapshot| {
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "java-qualified-parameter-member")
            .count()
    };
    let before = read(&mut store, root);
    assert_eq!(count(&before), 2);
    write(
        root,
        "outer/inner.java",
        "package outer; public class inner {}",
    );
    assert_eq!(count(&read(&mut store, root)), 0);
    fs::remove_file(root.join("outer/inner.java")).unwrap();
    assert_eq!(read(&mut store, root), before);
}

const MULTI_CALLER: &str = "package svc;\nimport model.User;\npublic class UserService {\n    private final User user;\n    private final audit.Audit audit;\n    public UserService(User user, audit.Audit audit) {\n        this.user = user;\n        this.audit = audit;\n    }\n    public String describe() {\n        audit.setActive(true);\n        return this.user.getName();\n    }\n}\n";
fn multi_fixture(root: &Path) {
    fixture(root, USER);
    write(root, "svc/UserService.java", MULTI_CALLER);
    write(
        root,
        "audit/Audit.java",
        &USER
            .replace("package model;", "package audit;")
            .replace("class User", "class Audit"),
    );
    write(
        root,
        "other/Audit.java",
        &USER
            .replace("package model;", "package other;")
            .replace("class User", "class Audit"),
    );
}
type MultiRow = (String, String, String, u32, u32);
fn multi_links(s: &Snapshot) -> BTreeSet<MultiRow> {
    let ids: std::collections::BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| {
            matches!(
                e.metadata["basis"].as_str(),
                Some("java-imported-field-member" | "java-qualified-field-member")
            )
        })
        .map(|e| {
            assert_eq!(e.kind, "calls");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.metadata["dispatch"], "possible-virtual");
            assert_eq!(ids[&e.source].file_path, "svc/UserService.java");
            (
                ids[&e.target].file_path.clone(),
                ids[&e.target].name.clone(),
                e.metadata["basis"].as_str().unwrap().into(),
                e.line.unwrap(),
                e.column.unwrap(),
            )
        })
        .collect()
}
fn multi_expected() -> BTreeSet<MultiRow> {
    BTreeSet::from([
        (
            "audit/Audit.java".into(),
            "setActive".into(),
            "java-qualified-field-member".into(),
            11,
            8,
        ),
        (
            "model/User.java".into(),
            "getName".into(),
            "java-imported-field-member".into(),
            12,
            15,
        ),
    ])
}
#[test]
fn multiple_constructor_fields_choose_each_receiver_independently() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    multi_fixture(root);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(multi_links(&first), multi_expected());
    let raw = store.raw_cache("r").unwrap();
    let source = &raw
        .iter()
        .find(|(_, f)| f.path == "svc/UserService.java")
        .unwrap()
        .1;
    let refs: BTreeSet<_> = source
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls")
        .map(|r| (r.reference_name.as_str(), r.line, r.column))
        .collect();
    assert!(refs.contains(&("audit.setActive", 11, 8)) && refs.contains(&("user.getName", 12, 15)));
    assert_eq!(
        first
            .files
            .iter()
            .find(|f| f.path == source.path)
            .unwrap()
            .references,
        source.references
    );
    assert_eq!(first, read(&mut Store::memory().unwrap(), root));
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    // Reversing parameter and assignment order does not change binding.
    write(
        root,
        "svc/UserService.java",
        &MULTI_CALLER
            .replace(
                "User user, audit.Audit audit",
                "audit.Audit audit, User user",
            )
            .replace(
                "this.user = user;\n        this.audit = audit;",
                "this.audit = audit;\n        this.user = user;",
            ),
    );
    assert_eq!(multi_links(&read(&mut store, root)), multi_expected());
    // Each call independently selects its field in a single method.
    write(
        root,
        "svc/UserService.java",
        &MULTI_CALLER.replace("audit.setActive(true);", "this.user.setActive(true);"),
    );
    let changed = read(&mut store, root);
    assert_eq!(
        multi_links(&changed),
        BTreeSet::from([
            (
                "model/User.java".into(),
                "setActive".into(),
                "java-imported-field-member".into(),
                11,
                8
            ),
            (
                "model/User.java".into(),
                "getName".into(),
                "java-imported-field-member".into(),
                12,
                15
            )
        ])
    );
    assert_eq!(changed, read(&mut Store::memory().unwrap(), root));
    write(root, "svc/UserService.java", MULTI_CALLER);
    assert_eq!(read(&mut store, root), first);
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
}
#[test]
fn multiple_constructor_assignments_require_one_to_one_binding() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    multi_fixture(root);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(multi_links(&first), multi_expected());
    for src in [
        MULTI_CALLER.replace("this.audit = audit;", "this.user = user;"),
        MULTI_CALLER.replace("this.audit = audit;", "this.audit = user;"),
        MULTI_CALLER.replace("this.audit = audit;", "audit = audit;"),
        MULTI_CALLER.replace("this.audit = audit;", ""),
        MULTI_CALLER.replace(
            "this.audit = audit;",
            "this.audit = audit; audit.setActive(true);",
        ),
        MULTI_CALLER.replace(
            "User user, audit.Audit audit)",
            "User user, audit.Audit audit, boolean unused)",
        ),
        MULTI_CALLER.replace(
            "private final audit.Audit audit;",
            "private audit.Audit audit;",
        ),
        MULTI_CALLER.replace(
            "private final audit.Audit audit;",
            "private final audit.Audit audit, other;",
        ),
        MULTI_CALLER.replace("describe()", "describe(audit.Audit audit)"),
        MULTI_CALLER.replace(
            "audit.setActive(true);",
            "audit.Audit audit = new audit.Audit(); audit.setActive(true);",
        ),
    ] {
        write(root, "svc/UserService.java", &src);
        assert!(multi_links(&read(&mut store, root)).is_empty(), "{src}");
    }
    write(root, "svc/UserService.java", MULTI_CALLER);
    assert_eq!(read(&mut store, root), first);
    // Two fields with the same declared type are still separately consumed.
    let same = MULTI_CALLER
        .replace("audit.Audit audit", "User audit")
        .replace("this.audit = audit;", "this.audit = user;");
    write(root, "svc/UserService.java", &same);
    assert!(
        multi_links(&read(&mut store, root)).is_empty(),
        "reused parameter"
    );
    let valid = same.replace("this.audit = user;", "this.audit = audit;");
    write(root, "svc/UserService.java", &valid);
    assert_eq!(
        multi_links(&read(&mut store, root)),
        BTreeSet::from([
            (
                "model/User.java".into(),
                "setActive".into(),
                "java-imported-field-member".into(),
                11,
                8
            ),
            (
                "model/User.java".into(),
                "getName".into(),
                "java-imported-field-member".into(),
                12,
                15
            ),
        ])
    );
}
#[test]
fn multiple_field_target_uncertainty_retracts_only_affected_site() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    multi_fixture(root);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(multi_links(&first), multi_expected());
    let audit = USER
        .replace("package model;", "package audit;")
        .replace("class User", "class Audit");
    write(
        root,
        "audit/Audit.java",
        &audit.replace("public void setActive", "private void setActive"),
    );
    let partial = read(&mut store, root);
    assert_eq!(
        multi_links(&partial),
        BTreeSet::from([(
            "model/User.java".into(),
            "getName".into(),
            "java-imported-field-member".into(),
            12,
            15
        )])
    );
    assert_eq!(partial, read(&mut Store::memory().unwrap(), root));
    write(root, "audit/Audit.java", &audit);
    assert_eq!(read(&mut store, root), first);
}

#[test]
fn multiple_field_compiler_authority_is_endpoint_specific() {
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
    multi_fixture(&root);
    for path in ["audit/Audit.java", "svc/UserService.java"] {
        let artifact = d.path().join("one.scip");
        fs::write(
            &artifact,
            Index {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(root.join(path)).unwrap(),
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
        let got = multi_links(&store.snapshot("r").unwrap().unwrap());
        if path == "audit/Audit.java" {
            assert_eq!(
                got,
                BTreeSet::from([(
                    "model/User.java".into(),
                    "getName".into(),
                    "java-imported-field-member".into(),
                    12,
                    15
                )])
            );
        } else {
            assert!(got.is_empty());
        }
    }
}

const INTERFACE_PARAMETER: &str = "package svc;\nimport model.User;\npublic class ParamService {\n    public String describe(User user) {\n        user.setActive(true);\n        return user.getName();\n    }\n}\n";
const INTERFACE_FIELD: &str = "package svc;\nimport model.User;\npublic class FieldService {\n    private final User user;\n    public FieldService(User user) { this.user = user; }\n    public String describe() {\n        this.user.setActive(false);\n        return user.getName();\n    }\n}\n";
const INTERFACE_USER: &str = "package model;\npublic interface User {\n    String getName();\n    public abstract void setActive(boolean active);\n}\n";
const INTERFACE_IMPL: &str = "package impl;\npublic final class UserImpl implements model.User {\n    public String getName() { return \"impl\"; }\n    public void setActive(boolean active) {}\n}\n";
fn interface_fixture(root: &Path) {
    write(root, "svc/ParamService.java", INTERFACE_PARAMETER);
    write(root, "svc/FieldService.java", INTERFACE_FIELD);
    write(root, "model/User.java", INTERFACE_USER);
    write(root, "impl/UserImpl.java", INTERFACE_IMPL);
    write(
        root,
        "other/User.java",
        &USER.replace("package model;", "package other;"),
    );
}
fn interface_edges(s: &Snapshot) -> BTreeSet<(String, String, u32, u32)> {
    let nodes: std::collections::BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n))
        .collect();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| {
            e.kind == "calls"
                && matches!(
                    nodes[&e.source].file_path.as_str(),
                    "svc/ParamService.java" | "svc/FieldService.java"
                )
                && nodes[&e.source].name == "describe"
        })
        .map(|e| {
            let owner = nodes[&e.source];
            let target = nodes[&e.target];
            assert_eq!(target.file_path, "model/User.java");
            assert_eq!(target.kind, "method");
            assert_eq!(e.metadata["declaredReceiverKind"], "interface");
            assert_eq!(
                e.metadata["basis"],
                if owner.file_path == "svc/ParamService.java" {
                    "java-imported-parameter-member"
                } else {
                    "java-imported-field-member"
                }
            );
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.metadata["dispatch"], "possible-virtual");
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert!(e.metadata["processorVerified"].is_null());
            (
                owner.qualified_name.clone(),
                target.qualified_name.clone(),
                e.line.unwrap(),
                e.column.unwrap(),
            )
        })
        .collect()
}
fn expected_interface() -> BTreeSet<(String, String, u32, u32)> {
    BTreeSet::from([
        (
            "svc::ParamService::describe".into(),
            "model::User::setActive".into(),
            5,
            8,
        ),
        (
            "svc::ParamService::describe".into(),
            "model::User::getName".into(),
            6,
            15,
        ),
        (
            "svc::FieldService::describe".into(),
            "model::User::setActive".into(),
            7,
            8,
        ),
        (
            "svc::FieldService::describe".into(),
            "model::User::getName".into(),
            8,
            15,
        ),
    ])
}
fn raw_interface_callers(db: &Store) -> BTreeSet<(String, String, u32, u32)> {
    db.raw_cache("r")
        .unwrap()
        .into_iter()
        .filter(|(_, f)| {
            matches!(
                f.path.as_str(),
                "svc/ParamService.java" | "svc/FieldService.java"
            )
        })
        .flat_map(|(_, f)| {
            let owner = f.nodes.iter().find(|n| n.name == "describe").unwrap();
            f.references
                .iter()
                .filter(|r| r.from_node_id == owner.id && r.reference_kind == "calls")
                .map(|r| (f.path.clone(), r.reference_name.clone(), r.line, r.column))
                .collect::<Vec<_>>()
        })
        .collect()
}
#[test]
fn exact_interface_parameter_and_field_target_is_not_its_implementation() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    interface_fixture(root);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    let raw = raw_interface_callers(&store);
    assert_eq!(
        raw,
        BTreeSet::from([
            (
                "svc/ParamService.java".into(),
                "user.setActive".into(),
                5,
                8
            ),
            ("svc/ParamService.java".into(), "user.getName".into(), 6, 15),
            (
                "svc/FieldService.java".into(),
                "user.setActive".into(),
                7,
                8
            ),
            ("svc/FieldService.java".into(), "user.getName".into(), 8, 15),
        ])
    );
    assert_eq!(interface_edges(&first), expected_interface());
    assert!(
        !cg_indexer::index(&mut store, root, "r", &Default::default())
            .unwrap()
            .published
    );
    assert_eq!(store.snapshot("r").unwrap().unwrap(), first);
    // Valid interface default method is deliberately outside this abstract-only
    // profile; no navigation edge to the implementation instead.
    let default = INTERFACE_USER.replace(
        "String getName();",
        "default String getName() { return \"default\"; }",
    );
    write(root, "model/User.java", &default);
    let partial = read(&mut store, root);
    assert_eq!(
        interface_edges(&partial),
        expected_interface()
            .into_iter()
            .filter(|r| r.1.ends_with("::setActive"))
            .collect()
    );
    assert_eq!(raw_interface_callers(&store), raw);
    assert_eq!(partial, read(&mut Store::memory().unwrap(), root));
    write(root, "model/User.java", INTERFACE_USER);
    assert_eq!(read(&mut store, root), first);
    assert_eq!(read(&mut Store::memory().unwrap(), root), first);
}
#[test]
fn interface_provider_refuses_ambiguous_or_unqualified_declarations() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    interface_fixture(root);
    let mut store = Store::memory().unwrap();
    let first = read(&mut store, root);
    assert_eq!(interface_edges(&first), expected_interface());
    for (provider, getter_only) in [
        (
            INTERFACE_USER.replace("public interface User", "interface User"),
            false,
        ),
        (
            INTERFACE_USER.replace("public interface User", "public interface User<T>"),
            false,
        ),
        (
            INTERFACE_USER.replace(
                "public interface User",
                "public interface User extends Base",
            ),
            false,
        ),
        (
            INTERFACE_USER.replace(
                "public abstract void setActive(boolean active);",
                "public abstract void setActive(boolean active); void setActive(String active);",
            ),
            true,
        ),
        (
            INTERFACE_USER.replace(
                "public abstract void setActive(boolean active);",
                "static void setActive(boolean active) {}",
            ),
            true,
        ),
        (
            INTERFACE_USER.replace(
                "public abstract void setActive(boolean active);",
                "private void setActive(boolean active) {}",
            ),
            true,
        ),
    ] {
        write(root, "model/User.java", &provider);
        let actual = interface_edges(&read(&mut store, root));
        assert_eq!(
            actual,
            expected_interface()
                .into_iter()
                .filter(|r| getter_only && r.1.ends_with("::getName"))
                .collect(),
            "{provider}"
        );
    }
    write(root, "model/User.java", INTERFACE_USER);
    write(root, "duplicate/User.java", INTERFACE_USER);
    assert!(interface_edges(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("duplicate/User.java")).unwrap();
    write(
        root,
        "svc/User.java",
        "package svc; public interface User {}",
    );
    assert!(interface_edges(&read(&mut store, root)).is_empty());
    fs::remove_file(root.join("svc/User.java")).unwrap();
    write(
        root,
        "svc/ParamService.java",
        &INTERFACE_PARAMETER
            .replace("import model.User;", "")
            .replace("User user", "model.User user"),
    );
    write(
        root,
        "svc/FieldService.java",
        &INTERFACE_FIELD
            .replace("import model.User;", "")
            .replace("User user", "model.User user"),
    );
    assert!(interface_edges(&read(&mut store, root)).is_empty());
    write(root, "svc/ParamService.java", INTERFACE_PARAMETER);
    write(root, "svc/FieldService.java", INTERFACE_FIELD);
    fs::rename(root.join("model/User.java"), root.join("model/Wrong.java")).unwrap();
    assert!(interface_edges(&read(&mut store, root)).is_empty());
    fs::rename(root.join("model/Wrong.java"), root.join("model/User.java")).unwrap();
    assert_eq!(read(&mut store, root), first);
}

#[test]
fn interface_bridge_respects_compiler_owned_source_and_target() {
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
    interface_fixture(&root);
    for path in [
        "model/User.java",
        "svc/ParamService.java",
        "svc/FieldService.java",
    ] {
        let artifact = d.path().join("one.scip");
        fs::write(
            &artifact,
            Index {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(root.join(path)).unwrap(),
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
        let got = interface_edges(&store.snapshot("r").unwrap().unwrap());
        let want = expected_interface()
            .into_iter()
            .filter(|row| match path {
                "svc/ParamService.java" => row.0.contains("FieldService"),
                "svc/FieldService.java" => row.0.contains("ParamService"),
                _ => false,
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(got, want, "{path}");
    }
}
