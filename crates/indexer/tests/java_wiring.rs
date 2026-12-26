use cg_core::{Snapshot, Store};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};
fn put(root: &Path, path: &str, src: &str) {
    let p = root.join(path);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, src).unwrap()
}
fn run(s: &mut Store, root: &Path) -> Snapshot {
    cg_indexer::index(s, root, "fixture", &Default::default()).unwrap();
    s.snapshot("fixture").unwrap().unwrap()
}
type Pair = (String, String, String);
fn pairs(s: &Snapshot) -> BTreeSet<Pair> {
    let ids: BTreeMap<_, _> = s
        .files
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.clone(), format!("{}:{}", f.path, n.name)))
        })
        .collect();
    s.files
        .iter()
        .flat_map(|f| &f.edges)
        .map(|e| {
            (
                ids[&e.source].clone(),
                e.kind.clone(),
                ids[&e.target].clone(),
            )
        })
        .collect()
}
fn p(a: &str, r: &str, b: &str) -> Pair {
    (a.into(), r.into(), b.into())
}
fn inputs() -> BTreeMap<String, BTreeMap<String, String>> {
    serde_json::from_str(include_str!("fixtures/java_wiring/original.json")).unwrap()
}
#[test]
fn literal_module_scoped_resource_chain_and_interface_contract_have_different_relations() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let (_, files) = inputs()
        .into_iter()
        .find(|(k, _)| k.starts_with("connects controller"))
        .unwrap();
    for (f, s) in &files {
        put(d, f, s)
    }
    let mut store = Store::memory().unwrap();
    let s = run(&mut store, d);
    let got = pairs(&s);
    for t in [
        p(
            "action/UserAction.java:toLogin2",
            "calls",
            "bo/UserBO.java:toLogin2",
        ),
        p(
            "bo/UserBO.java:toLogin2",
            "calls",
            "service/UserService.java:toLogin",
        ),
        p(
            "service/impl/UserServiceImpl.java:UserServiceImpl",
            "implements",
            "service/UserService.java:UserService",
        ),
        p(
            "service/impl/UserServiceImpl.java:toLogin",
            "overrides",
            "service/UserService.java:toLogin",
        ),
        p(
            "action/UserAction.java:userbo",
            "references",
            "bo/UserBO.java:UserBO",
        ),
    ] {
        assert!(got.contains(&t), "{t:?} missing in {got:?}")
    }
    // The explicit annotated implements declaration is a possible navigation
    // candidate, not an ordinary invocation or selected runtime Spring bean.
    let candidate = p(
        "service/UserService.java:toLogin",
        "calls",
        "service/impl/UserServiceImpl.java:toLogin",
    );
    assert!(got.contains(&candidate));
    let iface = s
        .files
        .iter()
        .find(|f| f.path == "service/UserService.java")
        .unwrap();
    let edge = iface
        .edges
        .iter()
        .find(|e| e.metadata["evidence"] == "declared-direct-implements")
        .unwrap();
    assert_eq!(edge.dispatch_semantics(), Some("possible-virtual"));
    assert_eq!(edge.metadata["runtimeVerified"], false);
    assert!(edge.metadata.get("derivedFrom").is_none());
    // A second bean does not silently select a runtime implementation.
    put(d,"another/Other.java","package x;\nimport com.example.user.service.UserService;\npublic class Other implements UserService { public void toLogin(){} }\n");
    let got = pairs(&run(&mut store, d));
    assert!(!got.iter().any(|(a, k, b)| a == "bo/UserBO.java:toLogin2"
        && k == "calls"
        && b.contains("Other.java")));
    let base = files.get("action/UserAction.java").unwrap();
    put(
        d,
        "action/UserAction.java",
        &base.replace(
            "this.userbo.toLogin2();",
            "Other userbo = null; userbo.toLogin2();",
        ),
    );
    assert!(!pairs(&run(&mut store, d)).contains(&p(
        "action/UserAction.java:toLogin2",
        "calls",
        "bo/UserBO.java:toLogin2"
    )));
    put(d, "action/UserAction.java", base);
    put(d,"ignored/Clash.java","package com.example.user.bo;\nimport x.*;\npublic class UserBO { public void toLogin2(){} }\n");
    assert!(!pairs(&run(&mut store, d)).contains(&p(
        "action/UserAction.java:toLogin2",
        "calls",
        "bo/UserBO.java:toLogin2"
    )));
}
#[test]
fn mapper_statement_and_sql_include_follow_exact_namespace_scope_and_uniqueness() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let (_, files) = inputs()
        .into_iter()
        .find(|(k, _)| k.starts_with("bridges a Java mapper"))
        .unwrap();
    for (f, s) in &files {
        put(d, f, s)
    }
    let mut st = Store::memory().unwrap();
    let strong = p(
        "UserDAOMapper.java:getById",
        "calls",
        "UserDAOMapper.xml:getById",
    );
    let inc = p(
        "UserDAOMapper.xml:getById",
        "references",
        "UserDAOMapper.xml:userCols",
    );
    let got = pairs(&run(&mut st, d));
    assert!(got.contains(&strong) && got.contains(&inc), "{got:?}");
    let xml = &files["UserDAOMapper.xml"];
    put(d, "other/duplicate.xml", xml);
    let got = pairs(&run(&mut st, d));
    assert!(!got.contains(&strong));
    // Pure project-marker edit, no graph-source edit: identical mapper FQNs in an independent subproject stop conflicting.
    put(d, "other/build.gradle", "// boundary only\n");
    assert!(pairs(&run(&mut st, d)).contains(&strong));
    put(
        d,
        "UserDAOMapper.xml",
        &xml.replace("com.example.dao.UserDAOMapper", "another.UserDAOMapper"),
    );
    assert!(!pairs(&run(&mut st, d)).contains(&strong));
    put(
        d,
        "UserDAOMapper.xml",
        &format!("<not_a_mapper>{xml}</not_a_mapper>"),
    );
    assert!(!pairs(&run(&mut st, d)).contains(&strong));
    put(
        d,
        "UserDAOMapper.xml",
        &xml.replace("id=\"getById\"", "id=\"getById\" databaseId=\"vendor\""),
    );
    assert!(!pairs(&run(&mut st, d)).contains(&strong));
    put(d, "UserDAOMapper.xml", xml);
    put(
        d,
        "UserDAOMapper.java",
        &files["UserDAOMapper.java"].replace(
            "Object getById(int id);",
            "Object getById(int id);\n  Object getById();",
        ),
    );
    assert!(!pairs(&run(&mut st, d)).contains(&strong));
}
#[test]
fn annotation_properties_respect_placeholder_direction_and_literal_segments_not_runtime_sources() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let (_, files) = inputs()
        .into_iter()
        .find(|(k, _)| k.starts_with("binds @Value"))
        .unwrap();
    for (f, s) in &files {
        put(d, f, s)
    }
    let mut st = Store::memory().unwrap();
    let get = |st: &mut Store| pairs(&run(st, d));
    let got = get(&mut st);
    for t in [
        p(
            "CacheConfig.java:app.cache.enabled",
            "references",
            "application.yml:enabled",
        ),
        p(
            "CacheConfig.java:app.cache.name.user-token",
            "references",
            "application.yml:user-token",
        ),
        p(
            "CacheProperties.java:app.cache",
            "references",
            "application.yml:enabled",
        ),
    ] {
        assert!(got.contains(&t), "{t:?} missing in {got:?}")
    }
    let retry = p(
        "CacheConfig.java:app.retryCount",
        "references",
        "application.properties:retry-count",
    );
    assert!(!got.contains(&retry));
    put(d, "application.properties", "app.retryCount=3\n");
    put(
        d,
        "CacheConfig.java",
        &files["CacheConfig.java"].replace("app.retryCount", "app.retry-count"),
    );
    assert!(get(&mut st).contains(&p(
        "CacheConfig.java:app.retry-count",
        "references",
        "application.properties:retryCount"
    )));
    put(
        d,
        "application-production.properties",
        "app.retry-count=9\n",
    );
    assert!(!get(&mut st)
        .iter()
        .any(|(a, k, _)| a == "CacheConfig.java:app.retry-count" && k == "references"));
    put(
        d,
        "CacheConfig.java",
        &files["CacheConfig.java"].replace(
            "org.springframework.beans.factory.annotation.Value",
            "impostor.Value",
        ),
    );
    assert!(!get(&mut st)
        .iter()
        .any(|(a, k, b)| a.starts_with("CacheConfig.java:")
            && k == "references"
            && b.starts_with("application.yml:")));
}
#[test]
fn explicit_method_name_does_not_bind_a_configuration_key() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let (_, files) = inputs()
        .into_iter()
        .find(|(k, _)| k.starts_with("binds a config key"))
        .unwrap();
    for (f, s) in &files {
        put(d, f, s)
    }
    let mut st = Store::memory().unwrap();
    let got = pairs(&run(&mut st, d));
    assert!(got.contains(&p(
        "Worker.java:service.process",
        "references",
        "application.yml:process"
    )));
    assert!(!got
        .iter()
        .any(|(a, k, b)| a == "Worker.java:run" && k == "calls" && b == "application.yml:process"));
}

#[test]
fn source_set_and_shadowed_annotation_or_alternative_mapper_cannot_crosswire() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    let mut st = Store::memory().unwrap();
    put(d, "pom.xml", "<project/>");
    let src="package p;\nimport org.springframework.beans.factory.annotation.Value;\nclass C {\n @Value(\"${service.a}\") String setting;\n}\n";
    put(d, "src/main/java/C.java", src);
    put(
        d,
        "src/test/resources/application.properties",
        "service.a=test-only\n",
    );
    assert!(!pairs(&run(&mut st, d))
        .iter()
        .any(|(s, k, t)| s.ends_with(":service.a") && k == "references" && t.ends_with(":a")));
    put(
        d,
        "src/main/resources/application.properties",
        "service.a=prod\n",
    );
    assert!(pairs(&run(&mut st, d)).contains(&p(
        "src/main/java/C.java:service.a",
        "references",
        "src/main/resources/application.properties:a"
    )));
    put(
        d,
        "src/main/java/C.java",
        &src.replace("class C {", "class C { @interface Value {String value();}"),
    );
    assert!(!pairs(&run(&mut st, d))
        .iter()
        .any(|(s, k, t)| s.ends_with(":service.a") && k == "references" && t.ends_with(":a")));
    put(d,"Dao.java","package p;\nimport org.apache.ibatis.annotations.Select;\npublic interface Dao {\n @Select(\"select 1\") int find();\n}\n");
    put(
        d,
        "Mapper.xml",
        "<mapper namespace=\"p.Dao\"><select id=\"find\">SELECT z</select></mapper>\n",
    );
    assert!(!pairs(&run(&mut st, d)).contains(&p("Dao.java:find", "calls", "Mapper.xml:find")));
}
#[test]
fn mapper_structure_rejects_non_root_entities_duplicate_attributes_and_garbage() {
    for s in [
        "nope <mapper namespace='p.X'></mapper>",
        "<mapper namespace=p.X></mapper>",
        "<mapper namespace='p.X' namespace='p.Y'></mapper>",
        "<wrapper><mapper namespace='p.X'></mapper></wrapper>",
        "<mapper namespace='p.X'><outer><select id='get'>x</select></outer></mapper>",
        "<!DOCTYPE mapper [<!ENTITY x 'ignored'>]><mapper namespace='p.X'></mapper>",
        "<mapper namespace='p.X'></bad>",
        "<mapper namespace='p.X'></mapper>other",
        "<!-- <mapper namespace='p.X'> -->",
    ] {
        assert_eq!(cg_extract::mybatis_mapper_namespace(s), None, "{s}")
    }
    assert_eq!(cg_extract::mybatis_mapper_namespace("<?xml version='1.0'?>\n<!-- before -->\n<mapper namespace='p.X'><select id='get'>x</select></mapper><!-- tail -->"),Some("p.X"));
}
#[test]
fn compiler_covered_java_or_mapper_is_authoritative() {
    // Synthetic SCIP document with checked source and zero occurrences.
    // These controls are not claims about any particular compiler producer.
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
    struct Scip {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let (_, files) = inputs()
        .into_iter()
        .find(|(k, _)| k.starts_with("bridges a Java mapper"))
        .unwrap();
    let expected = p(
        "UserDAOMapper.java:getById",
        "calls",
        "UserDAOMapper.xml:getById",
    );
    for path in ["UserDAOMapper.java", "UserDAOMapper.xml"] {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("repo");
        fs::create_dir(&root).unwrap();
        for (f, s) in &files {
            put(&root, f, s)
        }
        let mut st = Store::memory().unwrap();
        assert!(pairs(&run(&mut st, &root)).contains(&expected));
        let scip = d.path().join("synthetic.scip");
        fs::write(
            &scip,
            Scip {
                docs: vec![Doc {
                    path: path.into(),
                    text: files[path].clone(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        cg_indexer::index(
            &mut st,
            &root,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            !pairs(&st.snapshot("fixture").unwrap().unwrap()).contains(&expected),
            "{path}"
        );
    }
}

#[path = "java_wiring/config_identity.rs"]
mod config_identity;

#[path = "java_wiring/declared_dispatch.rs"]
mod declared_dispatch;

#[path = "java_wiring/annotated_dispatch.rs"]
mod annotated_dispatch;

mod imported_field {
    use super::*;
    const S: &str = "service/src/main/java/svc/Service.java";
    const D: &str = "dao/src/main/java/dao/Service.java";
    const C: &str = "web/src/main/java/web/Caller.java";
    const SERVICE: &str =
        "package svc; public class Service { public String convert(String value){return value;} }";
    const CALL:&str="package web; import svc.Service; public class Caller { private Service service; public String run(){return service.convert(\"x\");} }";
    fn facts(s: &Snapshot) -> Vec<(String, String)> {
        let ids: BTreeMap<_, _> = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (&n.id, &n.file_path))
            .collect();
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "java-explicit-field-member")
            .map(|e| {
                assert_eq!(e.metadata["dispatch"], "possible-virtual");
                (ids[&e.source].to_owned(), ids[&e.target].to_owned())
            })
            .collect()
    }
    #[test]
    fn declared_type_scope_arity_visibility_and_shadow_controls() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let mut db = Store::memory().unwrap();
        put(root, D, &SERVICE.replace("package svc", "package dao"));
        for (label, api, caller, dest) in [
            ("valid", SERVICE.into(), CALL.into(), Some(S)),
            (
                "changed import",
                SERVICE.into(),
                CALL.replace("import svc.Service", "import dao.Service"),
                Some(D),
            ),
            (
                "explicit this",
                SERVICE.into(),
                CALL.replace("return service", "return this.service"),
                Some(S),
            ),
            (
                "field instead static",
                SERVICE.into(),
                CALL.replace("private Service", "private static Service"),
                None,
            ),
            (
                "shadowed parameter",
                SERVICE.into(),
                CALL.replace("String run()", "String run(Service service)"),
                None,
            ),
            (
                "overloaded",
                SERVICE.replace(
                    "public String convert",
                    "public String convert(int x){return \"i\";} public String convert",
                ),
                CALL.into(),
                None,
            ),
            (
                "wrong argument",
                SERVICE.into(),
                CALL.replace("\"x\"", "42"),
                None,
            ),
            (
                "marked private",
                SERVICE.replace("public String convert", "private String convert"),
                CALL.into(),
                None,
            ),
            (
                "different String",
                SERVICE.replace("package svc;", "package svc; import custom.String;"),
                CALL.into(),
                None,
            ),
            (
                "array declarator",
                SERVICE.replace("String value", "String value[]"),
                CALL.into(),
                None,
            ),
            (
                "wildcard",
                SERVICE.into(),
                CALL.replace("import svc.Service", "import svc.*"),
                None,
            ),
            (
                "unproven inheritance",
                SERVICE.replace("class Service", "class Service extends Other"),
                CALL.into(),
                None,
            ),
        ] {
            put(root, S, &api);
            put(root, C, &caller);
            let snapshot = run(&mut db, root);
            assert_eq!(
                facts(&snapshot),
                dest.into_iter()
                    .map(|p| (C.to_owned(), p.to_owned()))
                    .collect::<Vec<_>>(),
                "{label}"
            );
        }
        put(root, S, SERVICE);
        put(root, C, CALL);
        put(root, "second/src/main/java/svc/Service.java", SERVICE);
        assert!(facts(&run(&mut db, root)).is_empty());
        fs::remove_file(root.join("second/src/main/java/svc/Service.java")).unwrap();
        assert_eq!(facts(&run(&mut db, root)).len(), 1);
        // Explicit build markers fence scopes even when all packages look compatible.
        put(root, "service/pom.xml", "<project/>");
        assert!(facts(&run(&mut db, root)).is_empty());
        fs::remove_file(root.join("service/pom.xml")).unwrap();
        put(root, "pom.xml", "<project/>");
        let warm = run(&mut db, root);
        assert_eq!(facts(&warm).len(), 1);
        assert_eq!(warm, run(&mut Store::memory().unwrap(), root));
        put(
            root,
            "service/src/main/java/svc/String.java",
            "package svc; public class String {}",
        );
        assert!(facts(&run(&mut db, root)).is_empty());
    }
    #[test]
    fn synthetic_scip_documents_override_inferred_field_dispatch_on_either_end() {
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
        let root = d.path().join("repo");
        put(&root, C, CALL);
        put(&root, S, SERVICE);
        for (path, text) in [(C, CALL), (S, SERVICE)] {
            let dst = d.path().join("a.scip");
            fs::write(
                &dst,
                Idx {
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
                    scip: vec![dst],
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(facts(&store.snapshot("r").unwrap().unwrap()).is_empty());
        }
    }
}

#[test]
fn mybatis_includes_select_only_a_compatible_source_variant() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    put(d, "pom.xml", "<project/>");
    let defs = r#"<mapper namespace='demo.Ops'>
<sql id='cols'>generic</sql>
<sql id='cols' databaseId='pg'>pg_column</sql>
<sql id='onlyPg' databaseId='pg'>pg_only</sql>
</mapper>"#;
    let calls = r#"<mapper namespace='demo.Read'>
<select id='pg' databaseId='pg'><include refid='demo.Ops.cols'/></select>
<select id='mysql' databaseId='mysql'><include refid='demo.Ops.cols'/></select>
<select id='unknown'><include refid='demo.Ops.cols'/></select>
<select id='unknownOnly'><include refid='demo.Ops.onlyPg'/></select>
<select id='wrong' databaseId='mysql'><include refid='demo.Ops.onlyPg'/></select>
<select id='dynamic' databaseId='${key}'><include refid='demo.Ops.cols'/></select>
<sql id='inner'><include refid='demo.Ops.cols'/></sql>
<sql id='innerPg' databaseId='pg'><include refid='demo.Ops.cols'/></sql>
</mapper>"#;
    put(d, "a/defs.xml", defs);
    put(d, "read.xml", calls);
    let mut store = Store::memory().unwrap();
    let edges = |s: &Snapshot| -> BTreeSet<(String, u32)> {
        let nodes = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (n.id.as_str(), n))
            .collect::<BTreeMap<_, _>>();
        s.files
            .iter()
            .filter(|f| f.path == "read.xml")
            .flat_map(|f| &f.edges)
            .filter(|e| e.kind == "references")
            .map(|e| {
                let t = nodes[e.target.as_str()];
                assert_eq!(t.file_path, "a/defs.xml");
                assert_eq!(e.metadata["basis"], "mybatis:include");
                assert_eq!(e.metadata["runtimeVerified"], false);
                (nodes[e.source.as_str()].name.clone(), t.start_line)
            })
            .collect()
    };
    let expected = BTreeSet::from([("pg".into(), 3), ("mysql".into(), 2), ("innerPg".into(), 3)]);
    let local = run(&mut store, d);
    assert_eq!(edges(&local), expected);
    put(
        d,
        "a/defs.xml",
        &defs.replace(
            " databaseId='pg'>pg_column",
            " databaseId='${vendor}'>pg_column",
        ),
    );
    assert!(edges(&run(&mut store, d)).is_empty());
    put(d, "a/defs.xml", defs);
    put(
        d,
        "duplicate.xml",
        "<mapper namespace='demo.Ops'><sql id='cols' databaseId='pg'/></mapper>",
    );
    assert!(edges(&run(&mut store, d)).is_empty());
    fs::remove_file(d.join("duplicate.xml")).unwrap();
    put(d, "second/pom.xml", "<project/>");
    put(d, "second/defs.xml", defs);
    assert_eq!(edges(&run(&mut store, d)), expected);
    put(
        d,
        "a/defs.xml",
        &defs.replace("<sql id='cols' databaseId='pg'>pg_column</sql>", ""),
    );
    let fallback = BTreeSet::from([
        ("pg".into(), 2),
        ("mysql".into(), 2),
        ("unknown".into(), 2),
        ("inner".into(), 2),
        ("innerPg".into(), 2),
    ]);
    assert_eq!(edges(&run(&mut store, d)), fallback);
    put(d, "a/defs.xml", defs);
    assert_eq!(edges(&run(&mut store, d)), expected);
}

#[test]
fn dynamic_fragment_id_or_invalid_marker_does_not_certify_an_unconditional_include() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    put(d, "pom.xml", "<project/>");
    let definition = "<mapper namespace='demo.Ops'><sql id='cols'>default</sql></mapper>";
    put(d, "defs.xml", definition);
    put(
        d,
        "calls.xml",
        "<mapper namespace='demo.Ops'><select id='fetch'><include refid='cols'/></select></mapper>",
    );
    let mut st = Store::memory().unwrap();
    let has =
        |s: Snapshot| pairs(&s).contains(&p("calls.xml:fetch", "references", "defs.xml:cols"));
    assert!(has(run(&mut st, d)));
    for conflict in [
        "<sql id='${some.id}'/>",
        "<sql id='&#99;ols'/>",
        "<sql id='demo.Ops.cols'/>",
        "<sql id='cols' databaseId=''/>",
        "<sql id='cols' databaseId='${vendor}'/>",
    ] {
        put(
            d,
            "comp.xml",
            &format!("<mapper namespace='demo.Ops'>{conflict}</mapper>"),
        );
        assert!(!has(run(&mut st, d)), "{conflict}");
    }
    fs::remove_file(d.join("comp.xml")).unwrap();
    fs::remove_file(d.join("pom.xml")).unwrap();
    assert!(!has(run(&mut st, d)));
}

#[test]
fn short_xml_namespace_and_dynamic_refid_are_not_interchangeable() {
    let root = tempfile::tempdir().unwrap();
    let d = root.path();
    put(d, "pom.xml", "<project/>");
    put(
        d,
        "defs.xml",
        "<mapper namespace='lib'><sql id='cols'>field</sql></mapper>",
    );
    let src =
        "<mapper namespace='app'><select id='fetch'><include refid='lib.cols'/></select></mapper>";
    put(d, "read.xml", src);
    let mut store = Store::memory().unwrap();
    let has = |s: Snapshot| pairs(&s).contains(&p("read.xml:fetch", "references", "defs.xml:cols"));
    assert!(has(run(&mut store, d)));
    for bad in ["lib::cols", "lib..cols", "${ns}.cols", "lib.&#99;ols"] {
        put(d, "read.xml", &src.replace("lib.cols", bad));
        assert!(!has(run(&mut store, d)), "{bad}");
    }
    put(d, "read.xml", src);
    put(
        d,
        "other.xml",
        "<mapper namespace='${other}'><sql id='cols'/></mapper>",
    );
    assert!(!has(run(&mut store, d)));
    fs::remove_file(d.join("other.xml")).unwrap();
    put(
        d,
        "duplicate.xml",
        "<mapper namespace='app'><select id='fetch'/></mapper>",
    );
    assert!(!has(run(&mut store, d)));
}

#[test]
fn actual_static_field_reference_is_not_a_call_or_capitalization_guess() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let class = "class JsonScope { static final int EMPTY_DOCUMENT = 1; }\n";
    let reader="class Reader { private int helper; int peek() { return JsonScope.EMPTY_DOCUMENT; } int noop() { return this.helper; } }\n";
    let mut store = Store::memory().unwrap();
    put(root, "JsonScope.java", class);
    put(root, "Reader.java", reader);
    let known = |s: &Snapshot| {
        let ids = s
            .files
            .iter()
            .flat_map(|f| &f.nodes)
            .map(|n| (n.id.as_str(), (n.name.clone(), n.file_path.clone())))
            .collect::<BTreeMap<_, _>>();
        s.files
            .iter()
            .flat_map(|f| &f.edges)
            .filter(|e| e.metadata["basis"] == "java-static-value-declaration")
            .map(|e| {
                assert_eq!(e.kind, "references");
                (
                    ids[&*e.source].clone(),
                    ids[&*e.target].clone(),
                    e.kind.clone(),
                )
            })
            .collect::<BTreeSet<_>>()
    };
    let got = known(&run(&mut store, root));
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.contains(&(
        (String::from("peek"), String::from("Reader.java")),
        (String::from("JsonScope"), String::from("JsonScope.java")),
        "references".into()
    )));
    for (provider, consumer) in [
        (class.replace("static final", "final"), reader.to_owned()),
        (
            class.replace("static final", "private static final"),
            reader.to_owned(),
        ),
        (
            class.to_owned(),
            reader.replace("int peek()", "int peek(Other JsonScope)"),
        ),
        (
            class.to_owned(),
            reader.replace("JsonScope.EMPTY_DOCUMENT", "JsonScope.UNKNOWN"),
        ),
        (
            class.to_owned(),
            reader.replace("class Reader", "class Reader extends Other"),
        ),
    ] {
        put(root, "JsonScope.java", &provider);
        put(root, "Reader.java", &consumer);
        assert!(known(&run(&mut store, root)).is_empty());
    }
    put(root, "JsonScope.java", class);
    put(root, "Reader.java", reader);
    put(root, "Other/JsonScope.java", class);
    assert_eq!(known(&run(&mut store, root)), got);
    put(root, "Duplicate.java", class);
    assert!(known(&run(&mut store, root)).is_empty());
    fs::remove_file(root.join("Duplicate.java")).unwrap();
    let warm = run(&mut store, root);
    let mut fresh = Store::memory().unwrap();
    assert_eq!(known(&warm), known(&run(&mut fresh, root)));
    put(
        root,
        "Reader.java",
        &format!(
            "// \\u0020
{reader}"
        ),
    );
    assert!(known(&run(&mut store, root)).is_empty());
    put(root, "Reader.java", reader);
    let proof = root.join("authority.scip");
    for selected in ["JsonScope.java", "Reader.java"] {
        let mut bytes = vec![0x12, 2 + selected.len() as u8, 0x0a, selected.len() as u8];
        bytes.extend(selected.as_bytes());
        fs::write(&proof, bytes).unwrap();
        let mut covered = Store::memory().unwrap();
        cg_indexer::index(
            &mut covered,
            root,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![proof.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert!(known(&covered.snapshot("fixture").unwrap().unwrap()).is_empty());
    }
    let one = tempfile::tempdir().unwrap();
    put(one.path(), "Both.java", &format!("{class}{reader}"));
    let mut same = Store::memory().unwrap();
    assert_eq!(known(&run(&mut same, one.path())).len(), 2);
    // Different same-line callers must never share/merge a source ID.
    put(one.path(),"Both.java","class JsonScope { static final int EMPTY_DOCUMENT=1; } class A {int peek(){return JsonScope.EMPTY_DOCUMENT;}} class B {int peek(){return JsonScope.EMPTY_DOCUMENT;}}");
    let s = run(&mut same, one.path());
    let f = &s.files[0];
    let callers = f
        .nodes
        .iter()
        .filter(|n| n.kind == "method" && n.name == "peek")
        .collect::<Vec<_>>();
    assert_eq!(callers.len(), 2);
    assert_ne!(callers[0].id, callers[1].id);
    for c in callers {
        assert_eq!(
            f.edges
                .iter()
                .filter(
                    |e| e.source == c.id && e.metadata["basis"] == "java-static-value-declaration"
                )
                .count(),
            2
        );
    }
}

mod ibatis_controls;
