use anyhow::{ensure, Result};
use cg_indexer::{cpp_includes as cpp, import_catalog as c};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    io::{self, Read},
};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Ref {
    language: String,
    reference_kind: String,
    reference_name: String,
    // Preserve the existing example's legacy full-reference caller shape;
    // these exact source observation fields never affect catalog selection.
    #[serde(rename = "fromNodeId")]
    _from_node_id: Option<String>,
    #[serde(rename = "filePath")]
    _file_path: Option<String>,
    #[serde(rename = "line")]
    _line: Option<u32>,
    #[serde(rename = "column")]
    _column: Option<u32>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
enum Request {
    Path {
        spec: String,
        from: String,
        lang: String,
        files: Vec<String>,
    },
    Mappings {
        from: String,
        source: String,
        lang: String,
    },
    CppSelect {
        file: String,
        spelling: String,
        language: String,
        files: Vec<String>,
        dirs: Vec<String>,
    },
    CppMappings {
        file: String,
        language: String,
        source: String,
    },
    JvmKey {
        r#ref: Ref,
    },
    JvmMatch {
        r#ref: Ref,
        candidates: Vec<cg_core::Node>,
    },
}
const MAX_REQUEST: usize = 4 * 1024 * 1024;

fn cpp_path(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && s.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        })
}

fn cpp_language(s: &str) -> bool {
    matches!(s, "c" | "cpp")
}

fn invoke(raw: &[u8]) -> Result<Value> {
    ensure!(raw.len() <= MAX_REQUEST, "oversized request");
    Ok(match serde_json::from_slice(raw)? {
        Request::Path {
            spec,
            from,
            lang,
            files,
        } => json!(c::relative_import(&from, &spec, &lang, &files)),
        Request::Mappings { from, source, lang } => {
            json!(c::source_imports(&from, &source, &lang)?)
        }
        Request::CppSelect {
            file,
            spelling,
            language,
            files,
            dirs,
        } => {
            ensure!(
                cpp_language(&language)
                    && cpp_path(&file)
                    && cpp_path(&spelling)
                    && files.len() <= 256
                    && dirs.len() <= 64
                    && files.iter().all(|x| cpp_path(x))
                    && dirs.iter().all(|x| cpp_path(x)),
                "unsupported explicit C/C++ include request"
            );
            let inventory: BTreeSet<_> = files.iter().cloned().collect();
            ensure!(
                inventory.len() == files.len(),
                "duplicate C/C++ include inventory"
            );
            let roots: BTreeSet<_> = dirs.iter().collect();
            ensure!(roots.len() == dirs.len(), "duplicate C/C++ include roots");
            json!(cpp::Search::from_normal(&dirs)
                .and_then(|search| search.in_inventory(&file, &spelling, true, &inventory)))
        }
        Request::CppMappings {
            file,
            language,
            source,
        } => {
            ensure!(
                cpp_language(&language) && cpp_path(&file) && source.len() <= 1024 * 1024,
                "unsupported explicit C/C++ source request"
            );
            json!(cpp::source_mappings(&language, &source))
        }
        Request::JvmKey { r#ref: r } => json!(c::jvm_import_key(
            &r.language,
            &r.reference_kind,
            &r.reference_name
        )),
        Request::JvmMatch {
            r#ref: r,
            candidates,
        } => json!(c::jvm_candidate(
            &r.language,
            &r.reference_kind,
            &r.reference_name,
            &candidates
        )
        .map(|n| json!({"targetNodeId": n.id, "resolvedBy": "import",
                    "basis": "explicit-catalog", "classpathVerified": false}))),
    })
}
fn main() -> Result<()> {
    let mut b = Vec::new();
    io::stdin()
        .lock()
        .take((MAX_REQUEST + 1) as u64)
        .read_to_end(&mut b)?;
    println!("{}", serde_json::to_string(&invoke(&b)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_cpp_catalog_dispatch_and_bounds() {
        let select = json!({"op":"cppSelect","file":"src/main.cpp","spelling":"x.hpp",
            "language":"cpp","files":["include/x.hpp"],"dirs":["include"]});
        let invoke_value = |request: &Value| invoke(&serde_json::to_vec(request).unwrap());
        assert_eq!(invoke_value(&select).unwrap(), json!("include/x.hpp"));
        let mut extensionless = select.clone();
        extensionless["spelling"] = json!("x");
        assert!(invoke_value(&extensionless).unwrap().is_null());
        let mut absent = select.clone();
        absent["files"] = json!([]);
        assert!(invoke_value(&absent).unwrap().is_null());
        let source = "#include <iostream>\n#include \"x.hpp\"";
        let mappings =
            json!({"op":"cppMappings","file":"main.cpp","language":"cpp","source":source});
        assert_eq!(
            invoke_value(&mappings).unwrap(),
            json!(cpp::source_mappings("cpp", source))
        );
        for (field, bad) in [
            ("file", json!("/tmp/main.cpp")),
            ("spelling", json!("../x.hpp")),
            ("language", json!("rust")),
            ("dirs", json!(["../include"])),
            ("dirs", json!(["include", "include"])),
            ("files", json!(["x.hpp", "x.hpp"])),
            ("files", json!(vec!["x.hpp"; 257])),
            ("dirs", json!(vec!["i"; 65])),
            ("spelling", json!("x".repeat(1025))),
        ] {
            let mut malformed = select.clone();
            malformed[field] = bad;
            assert!(invoke_value(&malformed).is_err(), "{field}");
        }
        let mut extra = select.clone();
        extra["root"] = json!("/tmp");
        assert!(invoke_value(&extra).is_err());
        let mut huge = mappings;
        huge["source"] = json!("x".repeat(1024 * 1024 + 1));
        assert!(invoke_value(&huge).is_err());
    }
    #[test]
    fn exact_public_catalog_dispatch_and_input_refusal() {
        let path = br#"{"op":"path","spec":"./utils","from":"src/Button.ts","lang":"typescript","files":["src/utils.ts","src/utils/index.ts"]}"#;
        assert_eq!(
            invoke(path).unwrap(),
            json!(c::relative_import(
                "src/Button.ts",
                "./utils",
                "typescript",
                &["src/utils.ts".into(), "src/utils/index.ts".into()]
            ))
        );
        let mapping = br#"{"op":"mappings","from":"src/index.ts","source":"import {x} from './x'","lang":"typescript"}"#;
        assert_eq!(
            invoke(mapping).unwrap(),
            json!(
                c::source_imports("src/index.ts", "import {x} from './x'", "typescript").unwrap()
            )
        );
        let r = json!({"language":"kotlin","referenceKind":"imports","referenceName":"com.example.Bar"});
        let key = json!({"op":"jvmKey","ref":r});
        assert_eq!(
            invoke(&serde_json::to_vec(&key).unwrap()).unwrap(),
            json!("com.example::Bar")
        );
        let legacy = json!({"op":"jvmKey","ref":{"language":"kotlin","referenceKind":"imports","referenceName":"com.example.Bar","fromNodeId":"caller","filePath":"Caller.kt","line":1,"column":0}});
        assert_eq!(
            invoke(&serde_json::to_vec(&legacy).unwrap()).unwrap(),
            json!("com.example::Bar")
        );
        let target = json!({"id":"n1","name":"Bar","kind":"class","qualifiedName":"com.example::Bar","filePath":"Models.kt","language":"kotlin"});
        let req = json!({"op":"jvmMatch","ref":r,"candidates":[target]});
        assert_eq!(
            invoke(&serde_json::to_vec(&req).unwrap()).unwrap(),
            json!({"targetNodeId":"n1","resolvedBy":"import","basis":"explicit-catalog","classpathVerified":false})
        );
        let mut duplicate = req;
        duplicate["candidates"].as_array_mut().unwrap().push(target);
        assert!(invoke(&serde_json::to_vec(&duplicate).unwrap())
            .unwrap()
            .is_null());
        for malformed in [
            br#"{"op":"path","spec":"x","from":"x","lang":"kotlin","files":[],"root":"/tmp"}"#.as_slice(),
            br#"{"op":"jvmKey","ref":{"language":"kotlin","referenceName":"A.B","referenceKind":"imports","extra":true}}"#.as_slice(),
            br#"{"op":"jvmKey","ref":{"language":"kotlin","language":"java","referenceName":"A.B","referenceKind":"imports"}}"#.as_slice(),
            br#"{"op":"unknown"}"#.as_slice(),
        ] { assert!(invoke(malformed).is_err()); }
        assert!(invoke(&vec![0; MAX_REQUEST + 1]).is_err());
    }
}
