use cg_core::{Snapshot, Store};
use std::{collections::BTreeSet, fs, path::Path};
const PRODUCER: &str = "import { createApi } from '@reduxjs/toolkit/query/react';\nexport const api=createApi({endpoints:build=>({list:build.query({query(){return '/list'}})})});\nexport const {useListQuery}=api;\n";
const CONSUMER: &str = "import {useListQuery as selected} from './api';\nexport function view(){return selected()}\nexport function decoy(selected){return selected()}\nexport function nested(){function selected(){return 1} return selected()}\nexport function classShadow(){class selected{} return selected()}\n";
fn put(d: &Path, p: &str, s: &str) {
    fs::write(d.join(p), s).unwrap()
}
fn read(s: &mut Store, d: &Path) -> Snapshot {
    cg_indexer::index(s, d, "r", &Default::default()).unwrap();
    s.snapshot("r").unwrap().unwrap()
}
fn calls(s: &Snapshot) -> BTreeSet<(String, String, u32, u32)> {
    let mut out = BTreeSet::new();
    for f in &s.files {
        for e in &f.edges {
            if e.metadata["basis"] != "rtk-generated-hook-import" {
                continue;
            }
            let a = s
                .files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.source)
                .unwrap();
            let b = s
                .files
                .iter()
                .flat_map(|f| &f.nodes)
                .find(|n| n.id == e.target)
                .unwrap();
            assert_eq!(b.signature.as_deref(), Some("= RTK Query generated hook"));
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert!(e.metadata.get("synthesizedBy").is_none());
            assert_eq!(e.kind, "calls");
            out.insert((
                a.name.clone(),
                format!("{}:{}", b.file_path, b.name),
                e.line.unwrap(),
                e.column.unwrap(),
            ));
        }
    }
    out
}
#[test]
fn exact_export_and_relative_import_are_required_with_lexical_and_mutation_vetoes() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    put(d, "api.ts", PRODUCER);
    put(d, "views.ts", CONSUMER);
    let mut db = Store::memory().unwrap();
    let positive = read(&mut db, d);
    let got = calls(&positive);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got.iter().next().unwrap().0, "view");
    assert_eq!(got.iter().next().unwrap().1, "api.ts:useListQuery");
    assert_eq!(got.iter().next().unwrap().2, 2);
    for changed in [
        PRODUCER.replace("export const {", "const {"),
        PRODUCER.replace("export const {", "api.useListQuery=custom;\nexport const {"),
        PRODUCER.replace("export const {", "Object.assign(api,{});\nexport const {"),
        PRODUCER.replace("export const {", "eval(\"api.useListQuery=other\");\nexport const {"),
        PRODUCER.replace("export const {", "(eval)(\"api.useListQuery=other\");\nexport const {"),
        PRODUCER.replace("export const {", r"\u0061pi.useListQuery=other;export const {"),
        format!("{}\nfunction replace(){{api.useListQuery=custom}}",PRODUCER.replace("export const {","replace();\nexport const {")),
        PRODUCER.replace("export const {","const {injectEndpoints}=api; injectEndpoints({});\nexport const {"),
        "import { createApi } from '@reduxjs/toolkit/query/react';\nexport const api=createApi({endpoints:build=>{ build=other; return {list:build.query({query(){return '/list'}})}; }});\nexport const {useListQuery}=api;\n".into(),
        PRODUCER.replace("@reduxjs/toolkit/query/react", "@reduxjs/toolkit/query"),
        PRODUCER.replace("list:build.query", "list:fake.query"),
    ] {
        put(d, "api.ts", &changed);
        assert!(calls(&read(&mut db, d)).is_empty(), "{changed}");
    }
    put(
        d,
        "api.ts",
        &PRODUCER
            .replace("list:build.query", "__proto__:build.query")
            .replace("useListQuery", "use__proto__Query"),
    );
    put(
        d,
        "views.ts",
        "import {use__proto__Query} from './api'; export function view(){return use__proto__Query()}",
    );
    assert!(calls(&read(&mut db, d)).is_empty());
    put(d, "api.ts", PRODUCER);
    put(d, "views.ts", CONSUMER);
    assert_eq!(calls(&read(&mut db, d)), got);
    for changed in [
        CONSUMER.replace("import {", "import type {"),
        CONSUMER.replace(
            "return selected()",
            r"const \u0073elected=other;return selected()",
        ),
        CONSUMER.replace("./api", "./barrel"),
        CONSUMER.replace("return selected()", "return selected"),
        CONSUMER.replace("return selected()", "selected=other; return selected()"),
    ] {
        put(d, "views.ts", &changed);
        put(d, "barrel.ts", "export {useListQuery} from './api';");
        assert!(calls(&read(&mut db, d)).is_empty(), "{changed}");
    }
    put(d, "views.ts", CONSUMER);
    put(d, "api.js", "export function useListQuery(){}");
    assert!(calls(&read(&mut db, d)).is_empty());
    fs::remove_file(d.join("api.js")).unwrap();
    let warm = read(&mut db, d);
    assert_eq!(calls(&warm), got);
    assert_eq!(warm, read(&mut Store::memory().unwrap(), d));
}
#[test]
fn compiler_owned_either_end_withholds_hook_consumer_heuristic() {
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
    put(&d, "api.ts", PRODUCER);
    put(&d, "views.ts", CONSUMER);
    for (path, text) in [("api.ts", PRODUCER), ("views.ts", CONSUMER)] {
        let artifact = temp.path().join("one.scip");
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
}
