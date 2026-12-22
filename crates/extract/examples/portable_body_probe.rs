//! Verification-only JSON bridge for unchanged upstream source-local test bodies.
//! The supplied path is a logical input label. No source path is opened.
use serde_json::{json, Value};
use std::io::{self, Read};

fn invoke(input: Value) -> Result<Value, String> {
    let path = input["path"].as_str().ok_or("missing path")?;
    let source = input["source"].as_str().ok_or("missing source")?;
    let detected = cg_extract::detect_language(path, source);
    match input["op"].as_str() {
        Some("detect") => Ok(json!({ "language": detected })),
        Some("extract") => {
            let language = input["language"].as_str().or(detected).unwrap_or("unknown");
            match cg_extract::extract_raw(path, source, language) {
                Ok(facts) => Ok(json!({"facts":facts})),
                Err(error) => Ok(json!({"nativeExtractionError":error.to_string()})),
            }
        }
        _ => Err("unexpected probe operation".into()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut data = Vec::new();
    const MAX_JSON: usize = 8 * 1024 * 1024;
    io::stdin()
        .take((MAX_JSON + 1) as u64)
        .read_to_end(&mut data)?;
    if data.len() > MAX_JSON {
        return Err("oversized input".into());
    }
    let result = invoke(serde_json::from_slice(&data)?)?;
    serde_json::to_writer(io::stdout().lock(), &result)?;
    Ok(())
}
