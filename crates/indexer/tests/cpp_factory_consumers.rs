use cg_core::{Snapshot, Store};
use cg_indexer::{index, IndexOptions};
use std::{fs, path::Path};
use tempfile::tempdir;
const H: &str = r#"#pragma once
#include <memory>
#include <string>
struct Product { void work(); void label(const std::string&); };
struct Decoy { void work(); void label(const std::string&); };
class Factory { public: static Product& get(); Product view(); };
Product* retrieve();
"#;
const D: &str = r#"#include "api.hpp"
void Product::work(){}
void Product::label(const std::string&){}
void Decoy::work(){}
void Decoy::label(const std::string&){}
Product& Factory::get(){ static Product v;return v;}
Product Factory::view(){ return Product(); }
Product* retrieve(){return nullptr;}
"#;
const C: &str = r#"#include "api.hpp"
void direct(){ Factory::get().work(); }
void inferred(){ auto& v=Factory::get(); v.label("a"); }
void annotated(){ Product& v=Factory::get(); v.work(); }
void freefn(){ retrieve()->work(); }
void instance(){ Factory f; f.view().work(); }
void standard(){ auto p=std::make_unique<Product>(); p->work(); }
"#;
fn make(root: &Path, h: &str, impl_: &str, app: &str) {
    for (p, s) in [("api.hpp", h), ("definitions.cpp", impl_), ("app.cpp", app)] {
        fs::write(root.join(p), s).unwrap()
    }
}
fn edges(s: &Snapshot) -> Vec<(String, String)> {
    let nodes = s
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (n.id.as_str(), n.qualified_name.as_str()))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut out = s
        .files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.kind == "calls" && e.metadata["basis"] == "cpp-declared-factory-consumer")
        .map(|e| (nodes[&*e.source].to_owned(), nodes[&*e.target].to_owned()))
        .collect::<Vec<_>>();
    out.sort();
    out
}
#[test]
fn cpp_factory_graph_requires_declaration_shape_and_common_header() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let mut store = Store::memory().unwrap();
    make(root, H, D, C);
    index(&mut store, root, "x", &Default::default()).unwrap();
    let all = edges(&store.snapshot("x").unwrap().unwrap());
    assert_eq!(
        all,
        vec![
            ("annotated".into(), "Product::work".into()),
            ("direct".into(), "Product::work".into()),
            ("freefn".into(), "Product::work".into()),
            ("inferred".into(), "Product::label".into()),
            ("instance".into(), "Product::work".into()),
            ("standard".into(), "Product::work".into())
        ]
    );
    for (label, header, defs, app, excluded) in [
        (
            "private factory",
            H.replace(
                "public: static Product& get();",
                "private: static Product& get(); public:",
            ),
            D.into(),
            C.into(),
            vec!["annotated", "direct", "inferred"],
        ),
        (
            "nonstatic factory",
            H.replace("static Product&", "Product&"),
            D.into(),
            C.into(),
            vec!["annotated", "direct", "inferred"],
        ),
        (
            "missing memory header",
            H.replace("#include <memory>", ""),
            D.into(),
            C.into(),
            vec!["standard"],
        ),
        (
            "method access punctuation",
            H.into(),
            D.into(),
            C.replace("retrieve()->work()", "retrieve().work()"),
            vec!["freefn"],
        ),
        (
            "reference result changed",
            H.replace("Product& get()", "Product get()"),
            D.replace("Product& Factory::get", "Product Factory::get"),
            C.into(),
            vec!["annotated", "inferred"],
        ),
        (
            "wrong reference annotation",
            H.into(),
            D.into(),
            C.replace("Product& v", "Decoy& v"),
            vec!["annotated"],
        ),
        (
            "unique_ptr not Product",
            H.into(),
            D.into(),
            C.replace("auto p=", "Product p="),
            vec!["standard"],
        ),
        (
            "wide literal not ordinary std::string",
            H.into(),
            D.into(),
            C.replace("v.label(\"a\")", "v.label(L\"a\")"),
            vec!["inferred"],
        ),
        (
            "factory overloaded",
            H.replace(
                "static Product& get();",
                "static Product& get(); static Product& get(const std::string&);",
            ),
            D.into(),
            C.into(),
            vec!["annotated", "direct", "inferred"],
        ),
        (
            "body under different header identity",
            H.into(),
            D.replace("api.hpp", "decoy.hpp"),
            C.into(),
            vec![
                "annotated",
                "direct",
                "freefn",
                "inferred",
                "instance",
                "standard",
            ],
        ),
        (
            "body signature mismatch",
            H.into(),
            D.replace("void Product::work()", "Product Product::work()"),
            C.into(),
            vec!["annotated", "direct", "freefn", "instance", "standard"],
        ),
        (
            "opaque intervening writes",
            H.into(),
            D.into(),
            C.replace(
                "auto& v=Factory::get();",
                "auto& v=Factory::get(); v = Product{};",
            ),
            vec!["inferred"],
        ),
    ] {
        fs::write(root.join("decoy.hpp"), &header).unwrap();
        make(root, &header, &defs, &app);
        // Each table row may change every input; warm reuse is asserted separately.
        index(&mut store, root, "x", &Default::default()).unwrap();
        let reported = edges(&store.snapshot("x").unwrap().unwrap());
        let allowed: Vec<_> = all
            .iter()
            .filter(|(k, _)| !excluded.contains(&k.as_str()))
            .cloned()
            .collect();
        assert_eq!(reported, allowed, "{label}");
    }
    make(root, H, D, C);
    fs::write(root.join("other.cpp"), D).unwrap();
    index(&mut store, root, "x", &Default::default()).unwrap();
    assert!(edges(&store.snapshot("x").unwrap().unwrap()).is_empty());
}
#[test]
fn cpp_covered_header_or_definition_is_not_fallback_evidence() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        enc: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let tmp = tempdir().unwrap();
    let root = tmp.path().join("repo");
    fs::create_dir(&root).unwrap();
    make(&root, H, D, C);
    for (path, s) in [("api.hpp", H), ("definitions.cpp", D), ("app.cpp", C)] {
        let mut store = Store::memory().unwrap();
        let scip = tmp.path().join("g.scip");
        fs::write(
            &scip,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: s.into(),
                    enc: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        index(&mut store, &root, "r", &Default::default()).unwrap();
        assert_eq!(edges(&store.snapshot("r").unwrap().unwrap()).len(), 6);
        let rep = index(
            &mut store,
            &root,
            "r",
            &IndexOptions {
                scip: vec![scip],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(rep.reused, 3);
        assert!(
            edges(&store.snapshot("r").unwrap().unwrap()).is_empty(),
            "{path}"
        );
    }
    let collision = "#include \"api.hpp\"\n#include \"extra.hpp\"\nvoid Product::work(){}\n";
    fs::write(root.join("opaque.cpp"), collision).unwrap();
    fs::write(root.join("extra.hpp"), "#pragma once\nstruct Other {};\n").unwrap();
    let scip = tmp.path().join("competing.scip");
    fs::write(
        &scip,
        Idx {
            docs: vec![Doc {
                path: "opaque.cpp".into(),
                text: collision.into(),
                enc: 1,
            }],
        }
        .encode_to_vec(),
    )
    .unwrap();
    let mut store = Store::memory().unwrap();
    index(
        &mut store,
        &root,
        "r",
        &IndexOptions {
            scip: vec![scip],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        edges(&store.snapshot("r").unwrap().unwrap()).is_empty(),
        "covered conflicting TU must still block another definition"
    );
}
#[test]
fn opaque_multiquote_duplicate_cannot_make_an_arbitrary_body_unique() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    make(root, H, D, C);
    fs::write(root.join("extra.hpp"), "#pragma once\nstruct Extra {};\n").unwrap();
    let mut store = Store::memory().unwrap();
    let read = |st: &Store| edges(&st.snapshot("r").unwrap().unwrap()).len();
    index(&mut store, root, "r", &Default::default()).unwrap();
    assert_eq!(read(&store), 6);
    let extra = root.join("opaque.cpp");
    fs::write(
        &extra,
        "#include \"api.hpp\"\n#include \"extra.hpp\"\nvoid Product::work(){}\n",
    )
    .unwrap();
    let changed = index(&mut store, root, "r", &Default::default()).unwrap();
    assert!(changed.reused >= 3);
    assert_eq!(read(&store), 0);
    fs::write(
        &extra,
        "#include \"unused.hpp\"\n#include \"extra.hpp\"\nvoid Extra::ignored(){}\n",
    )
    .unwrap();
    index(&mut store, root, "r", &Default::default()).unwrap();
    assert_eq!(read(&store), 6);
}
