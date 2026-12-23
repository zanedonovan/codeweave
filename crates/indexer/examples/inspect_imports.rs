use anyhow::{ensure, Result};
use cg_indexer::import_catalog as c;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, Read};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ref {
    language: String,
    reference_kind: String,
    reference_name: String,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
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
    JvmKey {
        r#ref: Ref,
    },
    JvmMatch {
        r#ref: Ref,
        candidates: Vec<cg_core::Node>,
    },
}
fn main() -> Result<()> {
    let mut b = Vec::new();
    io::stdin()
        .lock()
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut b)?;
    ensure!(b.len() <= 4 * 1024 * 1024, "oversized request");
    let value:Value=match serde_json::from_slice(&b)?{
 Request::Path{spec,from,lang,files}=>json!(c::relative_import(&from,&spec,&lang,&files)),
 Request::Mappings{from,source,lang}=>json!(c::source_imports(&from,&source,&lang)?),
 Request::JvmKey{r#ref:r}=>json!(c::jvm_import_key(&r.language,&r.reference_kind,&r.reference_name)),
 Request::JvmMatch{r#ref:r,candidates}=>json!(c::jvm_candidate(&r.language,&r.reference_kind,&r.reference_name,&candidates).map(|n|json!({"targetNodeId":n.id,"resolvedBy":"import","basis":"explicit-catalog","classpathVerified":false})))
};
    println!("{}", serde_json::to_string(&value)?);
    Ok(())
}
