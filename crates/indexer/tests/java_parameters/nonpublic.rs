use super::*;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const CALLER_PATH: &str = "svc/UserService.java";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lane {
    model: String,
    public_class: bool,
    public_method: bool,
    files: BTreeMap<String, String>,
    #[serde(rename = "source_sha256")]
    source_sha256: BTreeMap<String, String>,
}
fn lanes() -> BTreeMap<String, Lane> {
    serde_json::from_str(include_str!(
        "../fixtures/java_parameters/nonpublic_callers.json"
    ))
    .unwrap()
}
fn write_lane(root: &Path, lane: &Lane) {
    for (path, body) in &lane.files {
        assert_eq!(
            format!("{:x}", Sha256::digest(body.as_bytes())),
            lane.source_sha256[path]
        );
        write(root, path, body);
    }
    assert_eq!(lane.files.len(), lane.source_sha256.len());
}
fn nonpublic(source: &str, class: bool, method: bool) -> String {
    let source = if class {
        source.replace("public class UserService", "class UserService")
    } else {
        source.to_owned()
    };
    if method {
        source.replace("public String describe", "String describe")
    } else {
        source
    }
}

#[test]
fn exact_all_four_caller_visibility_forms_bind_public_ordinary_and_modeled_members() {
    // The eight authored source fixtures match the old/compiler-only witness;
    // these SDK assertions do not claim classpath or runtime verification.
    let all = lanes();
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let mut store = Store::memory().unwrap();
    for (label, lane) in &all {
        write_lane(root, lane);
        let got = read(&mut store, root);
        let modeled = lane.model == "lombok";
        assert_eq!(links(&got), expected(modeled), "{label}");
        assert_eq!(
            got.files
                .iter()
                .flat_map(|f| &f.edges)
                .filter(|e| e.metadata["basis"] == "java-imported-parameter-member")
                .count(),
            2
        );
        assert!(field_links(&got).is_empty() && qualified_parameter_links(&got).is_empty());
        let raw = store.raw_cache("r").unwrap();
        let source = &raw.iter().find(|(_, f)| f.path == CALLER_PATH).unwrap().1;
        let class = source
            .nodes
            .iter()
            .find(|n| n.qualified_name == "svc::UserService")
            .unwrap();
        let owner = source
            .nodes
            .iter()
            .find(|n| n.qualified_name == "svc::UserService::describe")
            .unwrap();
        assert_eq!(
            class.metadata["visibility"],
            if lane.public_class {
                json!("public")
            } else {
                json!(null)
            }
        );
        assert!(class.metadata["isStatic"].is_null());
        assert_eq!(
            owner.metadata["visibility"],
            if lane.public_method {
                json!("public")
            } else {
                json!(null)
            }
        );
        assert_eq!(owner.metadata["isStatic"], false);
        assert!(source
            .edges
            .iter()
            .any(|e| e.kind == "contains" && e.source == class.id && e.target == owner.id));
        let parameter_line = lane.files[CALLER_PATH].lines().nth(3).unwrap();
        let parameter_column = parameter_line[..parameter_line.find("User user").unwrap()]
            .encode_utf16()
            .count() as u32;
        assert_eq!(
            source
                .references
                .iter()
                .filter(|r| r.from_node_id == owner.id
                    && r.reference_kind == "references"
                    && r.reference_name == "User"
                    && r.line == 4
                    && r.column == parameter_column
                    && r.scip_symbol.is_none()
                    && r.candidates.is_empty())
                .count(),
            1
        );
        let raw_calls: BTreeSet<_> = source
            .references
            .iter()
            .filter(|r| r.from_node_id == owner.id && r.reference_kind == "calls")
            .map(|r| (r.reference_name.as_str(), r.line, r.column))
            .collect();
        assert_eq!(
            raw_calls,
            BTreeSet::from([("user.setActive", 5, 8), ("user.getName", 6, 15)])
        );
        assert_eq!(
            got.files
                .iter()
                .find(|f| f.path == CALLER_PATH)
                .unwrap()
                .references,
            source.references
        );
        let public = store
            .query(Some("r"), "callees", &json!({"symbol":owner.id}))
            .unwrap();
        assert_eq!(public["root"]["id"], owner.id);
        let nodes: BTreeMap<_, _> = got
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, n))
            .collect();
        for edge in got
            .files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "java-imported-parameter-member")
        {
            let target = nodes[&edge.target];
            assert_eq!(target.file_path, "model/User.java");
            assert!(public["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["from"]["id"] == owner.id
                    && e["to"]["id"] == target.id
                    && e["kind"] == "calls"
                    && e["provenance"] == "heuristic"
                    && e["line"] == json!(edge.line)
                    && e["column"] == json!(edge.column)));
            let impact = store
                .query(Some("r"), "impact", &json!({"symbol":target.id}))
                .unwrap();
            assert!(impact["edges"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["from"]["id"] == owner.id
                    && e["to"]["id"] == target.id
                    && e["kind"] == "calls"));
        }
        let fresh = read(&mut Store::memory().unwrap(), root);
        assert_eq!(got, fresh);
        let noop = cg_indexer::index(&mut store, root, "r", &Default::default()).unwrap();
        assert!(!noop.published && noop.revision == got.revision);
    }
    let lane = &all["ordinary-package-package"];
    write_lane(root, lane);
    assert_eq!(links(&read(&mut store, root)), expected(false));
}

#[test]
fn newly_admitted_caller_scope_remains_imported_parameter_only_and_plain() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fixture(root, USER);
    let mut st = Store::memory().unwrap();
    let valid = nonpublic(CALLER, true, true);
    write(root, CALLER_PATH, &valid);
    let first = read(&mut st, root);
    assert_eq!(links(&first), expected(false));
    for rejected in [
        valid.replace("class UserService", "final class UserService"),
        valid.replace("class UserService", "@Deprecated class UserService"),
        valid.replace("class UserService {", "class UserService extends java.lang.Object {"),
        valid.replace("class UserService {", "class UserService { class Nested {}"),
        valid.replace("class UserService {", "class UserService { UserService() {}"),
        valid.replace("String describe", "private String describe"),
        valid.replace("String describe", "protected String describe"),
        valid.replace("String describe", "static String describe"),
        valid.replace("String describe", "final String describe"),
        valid.replace("String describe", "@Deprecated String describe"),
        valid.replace("String describe", "<T> String describe"),
        valid.replace("User user", "final User user"),
        valid.replace("User user", "User[] user"),
        valid.replace("User user", "User user, boolean flag"),
        valid.replace("describe(User user) {", "describe(User user) throws Exception {"),
        valid.replace("user.setActive(true);", "User local = user; local.setActive(true);"),
        valid.replace("import model.User;", ""),
        valid.replace("import model.User;", "import model.*;"),
        valid.replace("import model.User;", "import model.User; import other.User;"),
        valid.replace("import model.User;", "import model.User; import model.User;"),
        valid.replace("import model.User;", "import model.User; // unicode escape \\u0061"),
        valid.replace("class UserService {", "class UserService { String describe(User user, boolean flag) { return user.getName(); }"),
    ] {
        write(root, CALLER_PATH, &rejected);
        let got = read(&mut st, root);
        assert!(links(&got).is_empty(), "{rejected}");
    }
    write(root, CALLER_PATH, &valid);
    write(root, "svc/User.java", "package svc; public class User {}");
    assert!(links(&read(&mut st, root)).is_empty());
    fs::remove_file(root.join("svc/User.java")).unwrap();
    write(root, "clash/UserService.java", &valid);
    assert!(links(&read(&mut st, root)).is_empty());
    fs::remove_file(root.join("clash/UserService.java")).unwrap();
    fs::rename(root.join(CALLER_PATH), root.join("svc/Wrong.java")).unwrap();
    assert!(links(&read(&mut st, root)).is_empty()); // Legal package-private filename, deliberately unsupported.
    fs::rename(root.join("svc/Wrong.java"), root.join(CALLER_PATH)).unwrap();

    // Existing public/public qualified-parameter and field profiles are not broadened.
    let qualified = qualified_parameter();
    for (class, method) in [(true, false), (false, true), (true, true)] {
        write(root, CALLER_PATH, &nonpublic(&qualified, class, method));
        let got = read(&mut st, root);
        assert!(qualified_parameter_links(&got).is_empty() && links(&got).is_empty());
    }
    write(root, CALLER_PATH, &qualified);
    assert_eq!(
        qualified_parameter_links(&read(&mut st, root)),
        shifted(expected(false))
    );
    write(root, CALLER_PATH, &nonpublic(FIELD_CALLER, true, false));
    assert!(field_links(&read(&mut st, root)).is_empty());
    write(root, CALLER_PATH, &nonpublic(FIELD_CALLER, false, true));
    let expected_public = expected_fields(false)
        .into_iter()
        .filter(|r| r.0.ends_with("::activate"))
        .collect::<BTreeSet<_>>();
    assert_eq!(field_links(&read(&mut st, root)), expected_public);
    write(root, CALLER_PATH, FIELD_CALLER);
    assert_eq!(field_links(&read(&mut st, root)), expected_fields(false));
    write(root, CALLER_PATH, &valid);
    assert_eq!(read(&mut st, root), first);
}

#[test]
fn nonpublic_caller_keeps_target_visibility_projection_and_compiler_authority() {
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
    let valid = nonpublic(CALLER, true, true);
    write(&root, CALLER_PATH, &valid);
    let mut st = Store::memory().unwrap();
    assert_eq!(links(&read(&mut st, &root)), expected(false));
    for model in [
        USER.replace("public class User", "class User"),
        USER.replace("public String getName()", "String getName()")
            .replace("public void setActive", "void setActive"),
        USER.replace("public String getName()", "private String getName()")
            .replace("public void setActive", "protected void setActive"),
        USER.replace("public String getName()", "public static String getName()")
            .replace("public void setActive", "public static void setActive"),
    ] {
        write(&root, "model/User.java", &model);
        assert!(links(&read(&mut st, &root)).is_empty());
    }
    write(&root, "model/User.java", USER);
    write(
        &root,
        "svc/User.java",
        &USER
            .replace("package model;", "package svc;")
            .replace("public class User", "class User"),
    );
    write(
        &root,
        CALLER_PATH,
        &valid.replace("import model.User;", "import svc.User;"),
    );
    assert!(links(&read(&mut st, &root)).is_empty()); // Same-package package-private target is deferred.
    fs::remove_file(root.join("svc/User.java")).unwrap();
    write(&root, CALLER_PATH, &valid);
    write(&root,"model/User.java",&USER.replace("public String getName() { return name; }",
        "public String getName() { return name; } public String getName(boolean other) { return name; }"));
    assert_eq!(
        links(&read(&mut st, &root)),
        expected(false)
            .into_iter()
            .filter(|r| r.1.ends_with("::setActive"))
            .collect::<BTreeSet<_>>()
    );
    write(&root, "model/User.java", DATA);
    assert_eq!(links(&read(&mut st, &root)), expected(true));
    write(
        &root,
        "model/lombok.config",
        "lombok.accessors.fluent = true\n",
    );
    assert!(links(&read(&mut st, &root)).is_empty());
    fs::remove_file(root.join("model/lombok.config")).unwrap();
    write(
        &root,
        "model/User.java",
        &DATA.replace("import lombok.Data;", "import audit.Data;"),
    );
    assert!(links(&read(&mut st, &root)).is_empty());
    write(&root, "model/User.java", DATA);
    assert_eq!(links(&read(&mut st, &root)), expected(true));
    write(
        &root,
        "fake/Data.java",
        "package lombok; public @interface Data {}",
    );
    assert!(links(&read(&mut st, &root)).is_empty());
    fs::remove_file(root.join("fake/Data.java")).unwrap();
    write(
        &root,
        "model/User.java",
        &DATA.replace(
            "    private String name;",
            "    private String name;\n    private String getName() { return name; }",
        ),
    );
    assert_eq!(
        links(&read(&mut st, &root)),
        expected(true)
            .into_iter()
            .filter(|r| r.1.ends_with("::setActive"))
            .collect::<BTreeSet<_>>()
    );
    write(&root, "model/User.java", DATA);
    assert_eq!(links(&read(&mut st, &root)), expected(true));
    for model in [USER, DATA] {
        write(&root, "model/User.java", model);
        for (path, text) in [(CALLER_PATH, valid.as_str()), ("model/User.java", model)] {
            let artifact = d.path().join("scope.scip");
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
            let mut compiler = Store::memory().unwrap();
            cg_indexer::index(
                &mut compiler,
                &root,
                "r",
                &cg_indexer::IndexOptions {
                    scip: vec![artifact],
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                links(&compiler.snapshot("r").unwrap().unwrap()).is_empty(),
                "{path}"
            );
        }
    }
}
