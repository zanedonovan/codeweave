//! Verification-only JSON transport. Call the Rust SDK; don't implement a second
//! resolver in the test adapter or execute analyzed source.
// Only the extra C++ lane calls the actual internal preparse module. Production
// doesn't expose a normalizer-only API; no duplicate implementation lives here.
#[path = "../src/preparse.rs"]
mod preparse;
use cg_extract::swift_objc as api;
use serde_json::{json, Value};
use std::io::{self, Read};
fn need<'a>(v: &'a Value, k: &str) -> Result<&'a str, &'static str> {
    v[k].as_str().ok_or("missing string")
}
fn strings(v: &Value) -> Result<Vec<&str>, &'static str> {
    v.as_array()
        .ok_or("missing array")?
        .iter()
        .map(|x| x.as_str().ok_or("invalid token"))
        .collect()
}
fn invoke(v: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let op = need(&v, "op")?;
    Ok(match op {
        "prepare_cpp" => json!(preparse::prepare("fixture.cpp", need(&v, "source")?, "cpp")),
        "extract" => {
            let path = need(&v, "path")?;
            let source = need(&v, "source")?;
            let lang = v["language"]
                .as_str()
                .or_else(|| cg_extract::detect_language(path, source))
                .unwrap_or("unknown");
            match cg_extract::extract_raw(path, source, lang) {
                Ok(f) => json!({"facts":f}),
                Err(e) => json!({"nativeExtractionError":e.to_string()}),
            }
        }
        "method" | "init" => {
            let labels = v["labels"]
                .as_array()
                .ok_or("missing labels")?
                .iter()
                .map(|x| {
                    if x.is_null() {
                        Ok(None)
                    } else {
                        x.as_str().map(Some).ok_or("invalid label")
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;
            let explicit = v["explicit"].as_str();
            if op == "init" {
                json!(api::initializer(&labels, &strings(&v["locals"])?, explicit))
            } else {
                json!(api::method(need(&v, "base")?, &labels, explicit))
            }
        }
        "property" => json!(api::accessors(
            need(&v, "name")?,
            v["explicit"].as_str(),
            v["writable"].as_bool().ok_or("writability")?
        )
        .map(|p| json!({"getter":p.getter,"setter":p.setter}))),
        "names" => json!(api::swift_names(need(&v, "selector")?)),
        "attribute" => json!(api::exposure(need(&v, "source")?).and_then(|a| a.explicit)),
        "exposed" => json!(api::exposure(need(&v, "source")?).is_some()),
        "detect" => json!(api::mixed_project(strings(&v["paths"])?.into_iter())),
        "claims" => json!(api::selector_shaped(need(&v, "name")?)),
        "lookup" => {
            let mut files = vec![];
            for (path, src) in v["sources"].as_object().ok_or("missing sources")? {
                let mut file = if let Some(source) = src.as_str() {
                    let language = cg_extract::detect_language(path, source)
                        .ok_or("unknown context language")?;
                    let mut g =
                        cg_extract::extract(path, source, language).map_err(|e| e.to_string())?;
                    g.source = Some(source.to_owned());
                    g
                } else {
                    cg_core::GraphFile {
                        path: path.clone(),
                        language: cg_extract::detect_language(path, "")
                            .unwrap_or("unknown")
                            .into(),
                        ..Default::default()
                    }
                };
                // Preserve genuine mock symbol summaries alongside source evidence,
                // without manufacturing contains edges, caller IDs or raw sites.
                let observed: Vec<cg_core::Node> =
                    serde_json::from_value(v["observed"][path].clone())?;
                for n in observed {
                    if !file.nodes.iter().any(|e| e.id == n.id) {
                        file.nodes.push(n)
                    }
                }
                files.push(file);
            }
            let r = &v["reference"];
            let site: cg_core::Reference = serde_json::from_value(r.clone())?;
            let target = api::lookup_for_site(
                &files,
                need(r, "filePath")?,
                &site,
                v["ownerId"].as_str(),
                v["classMember"].as_bool().unwrap_or(false),
            );
            json!(target.map(|n| json!({"targetNodeId":n.id,"resolvedBy":"source-declaration"})))
        }
        _ => return Err("unknown op".into()),
    })
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut b = vec![];
    io::stdin().take(524289).read_to_end(&mut b)?;
    if b.len() > 524288 {
        return Err("oversized request".into());
    }
    println!("{}", invoke(serde_json::from_slice(&b)?)?);
    Ok(())
}
