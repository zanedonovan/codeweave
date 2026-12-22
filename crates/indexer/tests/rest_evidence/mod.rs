use cg_core::Store;
use cg_indexer::{index, IndexOptions};
use std::fs;
const SOURCE: &str = r#"package sample;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RestController;
import org.springframework.web.bind.annotation.RequestMapping;
@RestController @RequestMapping("/v1")
public class Orders {
  @GetMapping("/orders")
  public int list(){return 2;}
}
"#;
#[test]
fn one_real_mapping_and_no_guessed_routes_on_competing_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    let mut db = Store::memory().unwrap();
    let put = |src: &str| fs::write(p.join("Orders.java"), src).unwrap();
    let mut routes = || {
        index(&mut db, p, "r", &Default::default()).unwrap();
        let ss = db.snapshot("r").unwrap().unwrap();
        ss.files
            .iter()
            .flat_map(|f| {
                f.nodes
                    .iter()
                    .filter(|n| n.metadata["framework"] == "spring-mvc")
                    .map(|n| {
                        let e = f
                            .edges
                            .iter()
                            .find(|e| e.source == n.id && e.kind == "references")
                            .unwrap();
                        (
                            n.name.clone(),
                            n.start_line,
                            n.start_column,
                            f.nodes
                                .iter()
                                .find(|x| x.id == e.target)
                                .unwrap()
                                .qualified_name
                                .clone(),
                        )
                    })
            })
            .collect::<Vec<_>>()
    };
    put(SOURCE);
    assert_eq!(
        routes(),
        [("GET /v1/orders".into(), 7, 2, "sample::Orders::list".into())]
    );
    for src in [
        SOURCE.replace(".GetMapping", ".FakeMapping"),
        SOURCE.replace("class Orders", "abstract class Orders"),
        SOURCE.replace("class Orders", "class Orders extends Parent"),
        SOURCE.replace("@GetMapping(", "@Other @GetMapping("),
        SOURCE.replace(
            "@RestController @RequestMapping",
            "@Other @RestController @RequestMapping",
        ),
        SOURCE.replace("\"/orders\"", "pathVariable"),
        SOURCE.replace("\"/v1\"", "base"),
        SOURCE.replace("\"/orders\"", "\"/${dynamic}\""),
        SOURCE.replace("\"/v1\"", "value=\"/v1\", method=RequestMethod.GET"),
        SOURCE.replace("@GetMapping(", "@GetMapping(\"/other\") @GetMapping("),
        SOURCE.replace("int list()", "static int list()"),
        SOURCE.replace("return 2;}", "return 2;} public int list(int n){return n;}"),
        SOURCE.replace(
            "import org.springframework.web.bind.annotation.GetMapping;",
            "import org.springframework.web.bind.annotation.*;",
        ),
    ] {
        put(&src);
        assert!(routes().is_empty(), "{src}")
    }
    put(SOURCE);
    fs::write(p.join("second.java"), SOURCE).unwrap();
    assert!(routes().is_empty());
    fs::remove_file(p.join("second.java")).unwrap();
    fs::write(
        p.join("Fake.java"),
        "package org . springframework /* ordinary trivia */ . web . bind.annotation; public @interface GetMapping {}",
    )
    .unwrap();
    assert!(routes().is_empty());
}
#[test]
fn bound_spring_leaves_compiler_owned_source_alone() {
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
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("repo");
    fs::create_dir(&p).unwrap();
    fs::write(p.join("Orders.java"), SOURCE).unwrap();
    let mut db = Store::memory().unwrap();
    let artifact = dir.path().join("i.scip");
    fs::write(
        &artifact,
        Artifact {
            docs: vec![Doc {
                path: "Orders.java".into(),
                text: SOURCE.into(),
                encoding: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    index(
        &mut db,
        &p,
        "r",
        &IndexOptions {
            scip: vec![artifact],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!db
        .snapshot("r")
        .unwrap()
        .unwrap()
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .any(|n| n.metadata["framework"] == "spring-mvc"));
}
#[test]
fn coords_refer_to_original_text_not_wrapper_and_dynamic_is_not_a_literal() {
    use cg_indexer::route_candidates::inspect;
    let src = "/* 🌿 */ [HttpGet(\"/x\")] public int Run(){return 0;}";
    let out = inspect("aspnet", "C.cs", src).unwrap();
    assert_eq!(out.nodes.len(), 1);
    let n = &out.nodes[0];
    assert_eq!(
        (n.start_line, n.start_column),
        (1, "/* 🌿 */ [".encode_utf16().count() as u32)
    );
    assert_eq!(
        out.references[0].column,
        src[..src.find("Run").unwrap()].encode_utf16().count() as u32
    );
    let src = "let router=Router::new().route(\"/x\", get(one).put(two));";
    let r = inspect("rust", "main.rs", &src).unwrap();
    assert_eq!(r.nodes.len(), 2);
    assert_eq!(r.nodes[1].start_column, src.find("put(").unwrap() as u32);
    for (fw, p, s) in [
        ("spring", "C.kt", "@GetMapping(choose())\nfun run() {}"),
        ("rust", "main.rs", "let r=Router::new().route(p, get(run));"),
        (
            "laravel",
            "a.php",
            "<?php Route::get('/x',[C::class,$action]);",
        ),
        ("rails", "routes.rb", "get '/x', to: pick"),
        (
            "aspnet",
            "C.cs",
            "[HttpGet(path)] public int Run(){return 0;}",
        ),
        ("rails", "a.py", "get '/x', to: 'c#action'"),
    ] {
        assert!(inspect(fw, p, s).unwrap().nodes.is_empty(), "{s}")
    }
}
