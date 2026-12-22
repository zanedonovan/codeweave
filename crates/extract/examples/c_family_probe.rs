//! Verification-only transport, not a second implementation. No filesystem
//! lookups, preprocessor execution, flag inference or fixture-specific answers.
use cg_extract::CFamilyRule::*;
use serde_json::{json, Value};
use std::io::{self, Read};
fn invoke(v: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let s = v["source"].as_str().ok_or("source")?;
    match v["op"].as_str() {
        Some("language-modes") => Ok(json!(cg_extract::supported_languages().collect::<Vec<_>>())),
        Some("detect") => {
            Ok(json!({"language":cg_extract::detect_language(v["path"].as_str().ok_or("path")?,s)}))
        }
        Some("extract") => {
            let path = v["path"].as_str().ok_or("path")?;
            let lang = v["language"]
                .as_str()
                .or_else(|| cg_extract::detect_language(path, s))
                .ok_or("language")?;
            Ok(match cg_extract::extract_raw(path, s, lang) {
                Ok(f) => json!({"facts":f}),
                Err(e) => json!({"nativeExtractionError":e.to_string()}),
            })
        }
        Some("normalize") => {
            let r = match v["key"].as_str().ok_or("rule")? {
                "MetalAttributes" => MetalAttributes,
                "CudaConstructs" => CudaConstructs,
                "CppClassExport" => CppClassExport,
                "CppInline" => CppInline,
                "CppMemberExport" => CppMemberExport,
                "CppReflection" => CppReflection,
                "CppInlineAnnotation" => CppInlineAnnotation,
                "LoneMacroLine" => LoneMacroLine,
                "CLeadingAttribute" => CLeadingAttribute,
                "CplusplusGuard" => CplusplusGuard,
                "CStatementMacro" => CStatementMacro,
                "CTrailingParameter" => CTrailingParameter,
                "CKernelAnnotation" => CKernelAnnotation,
                "CParameterizedAnnotation" => CParameterizedAnnotation,
                "CTypeKeywordArguments" => CTypeKeywordArguments,
                "CScopedDeclaration" => CScopedDeclaration,
                "CInitializedDeclaration" => CInitializedDeclaration,
                "CVaArgType" => CVaArgType,
                "CNamedVariadic" => CNamedVariadic,
                "CSandwichedAnnotation" => CSandwichedAnnotation,
                "CAutoInference" => CAutoInference,
                "strip-template" => return Ok(json!(cg_kernel::strip_cpp_template_args(s))),
                "recover-name" => return Ok(json!(cg_kernel::recover_mangled_cpp_name(s.into()))),
                _ => return Err("unknown rule".into()),
            };
            Ok(json!(r.normalize(s)))
        }
        _ => Err("unsupported transport".into()),
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut b = Vec::new();
    io::stdin().take(2_000_001).read_to_end(&mut b)?;
    if b.len() > 2_000_000 {
        return Err("oversized transport".into());
    }
    serde_json::to_writer(io::stdout(), &invoke(serde_json::from_slice(&b)?)?)?;
    Ok(())
}
