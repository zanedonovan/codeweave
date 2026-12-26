//! Verification-only JSON bridge for unchanged upstream source-local test bodies.
//! The supplied path is a logical input label. No source path is opened.
use serde_json::{json, Value};
use std::io::{self, Read};

fn fields(v: &Value, required: &[&str], optional: &[&str]) -> Result<(), String> {
    let map = v.as_object().ok_or("utility request must be an object")?;
    if required.iter().any(|k| !map.contains_key(*k))
        || map.keys().any(|k| !required.contains(&k.as_str()) && !optional.contains(&k.as_str()))
    {
        return Err("unsupported utility request fields".into());
    }
    Ok(())
}
fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key].as_str().ok_or_else(|| format!("missing utility string: {key}"))
}
fn optional<'a>(v: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    if v[key].is_null() { Ok(None) } else { string(v,key).map(Some) }
}
fn labels(v: &Value) -> Result<Vec<Option<&str>>, String> {
    let a=v["labels"].as_array().ok_or("missing utility labels")?;
    if a.len()>256 { return Err("oversized utility labels".into()); }
    a.iter().map(|x| if x.is_null() { Ok(None) } else { x.as_str().map(Some).ok_or_else(|| "invalid utility label".into()) }).collect()
}
fn locals(v: &Value) -> Result<Vec<&str>, String> {
    let a=v["locals"].as_array().ok_or("missing utility local names")?;
    if a.len()>256 { return Err("oversized utility locals".into()); }
    a.iter().map(|x| x.as_str().ok_or_else(|| "invalid utility local name".into())).collect()
}
fn utility(input: &Value) -> Result<Option<Value>, String> {
    use cg_extract::swift_objc as api;
    let value=match input["op"].as_str() {
        Some("swift-method")=>{
            fields(input,&["op","base","labels"],&["explicit"])?;
            json!(api::method(string(input,"base")?,&labels(input)?,optional(input,"explicit")?))
        }
        Some("swift-init")=>{
            fields(input,&["op","labels","locals"],&["explicit"])?;
            json!(api::initializer(&labels(input)?,&locals(input)?,optional(input,"explicit")?))
        }
        Some("swift-property")=>{
            fields(input,&["op","name","writable"],&["explicit"])?;
            let writable=input["writable"].as_bool().ok_or("invalid utility writability")?;
            json!(api::accessors(string(input,"name")?,optional(input,"explicit")?,writable)
                .map(|p|json!({"getter":p.getter,"setter":p.setter})))
        }
        Some("swift-names")=>{
            fields(input,&["op","selector"],&[])?;
            json!(api::swift_names(string(input,"selector")?))
        }
        Some("swift-attribute")=>{
            fields(input,&["op","source"],&[])?;
            json!(api::exposure(string(input,"source")?).and_then(|a|a.explicit))
        }
        Some("swift-exposed")=>{
            fields(input,&["op","source"],&[])?;
            json!(api::exposure(string(input,"source")?).is_some())
        }
        Some("source-mask")=>{
            fields(input,&["op","source","language"],&[])?;
            let projection=cg_kernel::source_mask::project(string(input,"language")?,string(input,"source")?,cg_kernel::source_mask::Coordinates::Utf16);
            json!({"projection":projection.map(std::borrow::Cow::into_owned)})
        }
        Some("language-modes")=>{
            fields(input,&["op"],&[])?;
            json!(cg_extract::supported_languages().collect::<Vec<_>>())
        }
        Some("normalize-c-family")=>{
            use cg_extract::CFamilyRule::*;
            fields(input,&["op","rule","source"],&[])?;
            let source=string(input,"source")?;
            if source.len()>4*1024*1024 {return Err("normalizer source budget exceeded".into());}
            let rule=match string(input,"rule")? {
                "MetalAttributes"=>MetalAttributes,
                "CudaConstructs"=>CudaConstructs,
                "CppClassExport"=>CppClassExport,
                "CppInline"=>CppInline,
                "CppMemberExport"=>CppMemberExport,
                "CppReflection"=>CppReflection,
                "CppInlineAnnotation"=>CppInlineAnnotation,
                "LoneMacroLine"=>LoneMacroLine,
                "CLeadingAttribute"=>CLeadingAttribute,
                "CplusplusGuard"=>CplusplusGuard,
                "CStatementMacro"=>CStatementMacro,
                "CTrailingParameter"=>CTrailingParameter,
                "CKernelAnnotation"=>CKernelAnnotation,
                "CParameterizedAnnotation"=>CParameterizedAnnotation,
                "CTypeKeywordArguments"=>CTypeKeywordArguments,
                "CScopedDeclaration"=>CScopedDeclaration,
                "CInitializedDeclaration"=>CInitializedDeclaration,
                "CVaArgType"=>CVaArgType,
                "CNamedVariadic"=>CNamedVariadic,
                "CSandwichedAnnotation"=>CSandwichedAnnotation,
                "CAutoInference"=>CAutoInference,
                "strip-template"=>return Ok(Some(json!(cg_kernel::strip_cpp_template_args(source)))),
                "recover-name"=>return Ok(Some(json!(cg_kernel::recover_mangled_cpp_name(source.into())))),
                _=>return Err("unknown C-family utility rule".into()),
            };
            json!(rule.normalize(source))
        }
        _=>return Ok(None),
    };
    Ok(Some(value))
}

fn invoke(input: Value) -> Result<Value, String> {
    if let Some(value) = utility(&input)? { return Ok(value); }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_utility_dispatch_uses_actual_sdk_and_keeps_old_extraction() {
        use cg_extract::swift_objc as api;
        assert_eq!(invoke(json!({"op":"swift-method","base":"play","labels":["song","by"]})).unwrap(),
                   json!(api::method("play",&[Some("song"),Some("by")],None)));
        assert_eq!(invoke(json!({"op":"swift-method","base":"","labels":[]})).unwrap(),Value::Null);
        assert_eq!(invoke(json!({"op":"swift-init","labels":["_"],"locals":["name"],"explicit":null})).unwrap(),
                   json!(api::initializer(&[Some("_")],&["name"],None)));
        assert_eq!(invoke(json!({"op":"swift-property","name":"name","explicit":"displayName","writable":true})).unwrap(),
                   json!({"getter":"displayName","setter":"setDisplayName:"}));
        assert_eq!(invoke(json!({"op":"swift-property","name":"name","writable":false})).unwrap(),
                   json!({"getter":"name","setter":null}));
        assert_eq!(invoke(json!({"op":"swift-names","selector":"playWithSong:"})).unwrap(),
                   json!(api::swift_names("playWithSong:")));
        assert_eq!(invoke(json!({"op":"swift-attribute","source":"@objc(custom:) func foo() {}"})).unwrap(),json!("custom:"));
        assert_eq!(invoke(json!({"op":"swift-attribute","source":"@objc func foo() {}"})).unwrap(),Value::Null);
        assert_eq!(invoke(json!({"op":"swift-exposed","source":"@nonobjc @objc func foo() {}"})).unwrap(),json!(false));
        let src="let x = 1; // 😀 é\nlet y = 2;";
        let actual=invoke(json!({"op":"source-mask","source":src,"language":"typescript"})).unwrap();
        let projection=cg_kernel::source_mask::project("typescript",src,cg_kernel::source_mask::Coordinates::Utf16).unwrap();
        assert_eq!(actual,json!({"projection":projection.as_ref()}));
        let text=actual["projection"].as_str().unwrap();
        assert_eq!(text.encode_utf16().count(),src.encode_utf16().count());
        assert!(!text.contains("😀"));assert!(text.ends_with("\nlet y = 2;"));
        assert_eq!(invoke(json!({"op":"source-mask","source":"","language":"unknown"})).unwrap(),json!({"projection":null}));
        let path="ready.ts";let source="export const ready=1;";
        assert_eq!(invoke(json!({"op":"detect","path":path,"source":source})).unwrap(),json!({"language":cg_extract::detect_language(path,source)}));
        assert_eq!(invoke(json!({"op":"extract","path":path,"source":source})).unwrap(),
                   json!({"facts":cg_extract::extract_raw(path,source,"typescript").unwrap()}));
    }
    #[test]
    fn preparse_utility_uses_actual_rules_and_modes() {
        let src="class MYGAME_API Foo {}";
        let a=invoke(json!({"op":"normalize-c-family","rule":"CppClassExport","source":src})).unwrap();
        assert_eq!(a,json!(cg_extract::CFamilyRule::CppClassExport.normalize(src)));
        assert_eq!(a.as_str().unwrap().len(),src.len());
        assert!(!a.as_str().unwrap().contains("MYGAME_API"));
        let cuda="__global__ void f() {}";
        assert_eq!(invoke(json!({"op":"normalize-c-family","rule":"CudaConstructs","source":cuda})).unwrap(),json!(cg_extract::CFamilyRule::CudaConstructs.normalize(cuda)));
        assert_eq!(invoke(json!({"op":"normalize-c-family","rule":"strip-template","source":"Foo<Bar<Baz>>"})).unwrap(),json!(cg_kernel::strip_cpp_template_args("Foo<Bar<Baz>>")));
        let modes=invoke(json!({"op":"language-modes"})).unwrap();
        assert_eq!(modes,json!(cg_extract::supported_languages().collect::<Vec<_>>()));
        for x in [
            json!({"op":"normalize-c-family","rule":"unknown","source":"x"}),
            json!({"op":"normalize-c-family","rule":"CppClassExport","source":"x","path":"/tmp/forbidden"}),
            json!({"op":"normalize-c-family","rule":"CppClassExport","source":1}),
            json!({"op":"language-modes","source":"x"}),
        ] {assert!(invoke(x).is_err());}
    }
    #[test]
    fn malformed_source_utility_requests_never_pass_as_empty_results() {
        for x in [
            json!({"op":"swift-method","base":"play","labels":[1]}),
            json!({"op":"swift-method","base":"play","labels":[],"explicit":false}),
            json!({"op":"swift-method","base":"play","labels":[],"path":"foreign"}),
            json!({"op":"swift-init","labels":[],"locals":[null]}),
            json!({"op":"swift-property","name":"x","writable":"true"}),
            json!({"op":"swift-exposed","source":null}),
            json!({"op":"source-mask","source":"x"}),
            json!({"op":"source-mask","source":"x","language":"python","coordinates":"bytes"}),
        ] {assert!(invoke(x).is_err());}
    }
}
