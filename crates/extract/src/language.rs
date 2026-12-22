use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;
/// Only report extensions that actually have a native implementation.
pub fn detect_language(path: &str, source: &str) -> Option<&'static str> {
    if path.to_ascii_lowercase().ends_with(".app.src") {
        return Some("erlang");
    }
    if crate::delphi_forms::matches(path) {
        return Some("pascal");
    }
    if let Some(lang) = crate::templates::detect(path, source) {
        return Some(lang);
    }
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "ts" | "mts" | "cts" => "typescript",
        "m" | "mm" => "objc",
        "pas" | "dpr" | "dpk" | "lpr" => "pascal",
        "cbl" | "cob" | "cobol" | "cpy" => "cobol",
        "vb" => "vbnet",
        "sol" => "solidity",
        "ets" => "arkts",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" | "xsjs" | "xsjslib" => "javascript",
        "jsx" => "jsx",
        "py" | "pyw" => "python",
        "go" => "go",
        "rs" => "rust",
        "java" => "java",
        "c" => "c",
        "h" => return header_language(source),
        "cpp" | "cc" | "cxx" | "hpp" | "hxx" | "cu" | "cuh" | "metal" => "cpp",
        "cs" => "csharp",
        "rb" | "rake" => "ruby",
        "php" | "module" | "install" | "theme" | "inc" => "php",
        "swift" => "swift",
        "kt" | "kts" => "kotlin",
        "dart" => "dart",
        "scala" | "sc" => "scala",
        "r" => "r",
        "lua" => "lua",
        "luau" => "luau",
        "erl" | "hrl" | "escript" | "app" => "erlang",
        "nix" => "nix",
        "tf" | "tfvars" | "tofu" => "terraform",
        _ => return None,
    })
}
fn header_language(source: &str) -> Option<&'static str> {
    static CPP: OnceLock<Regex> = OnceLock::new();
    static OBJ: OnceLock<Regex> = OnceLock::new();
    let mut budget = 0;
    let end = source
        .char_indices()
        .find_map(|(i, c)| {
            budget += c.len_utf16();
            (budget > 8192).then_some(i)
        })
        .unwrap_or(source.len());
    let sample = &source[..end];
    if CPP.get_or_init(||Regex::new(r"\bnamespace\b|\bclass\s+\w+\s*[:{]|\b(?:class|struct)\s+[A-Z][A-Z0-9_]+\s+\w+\s*(?:final\s*)?[:{]|\btemplate\s*<|\b(?:public|private|protected)\s*:|\bvirtual\b|\busing\s+(?:namespace\b|\w+\s*=)").unwrap()).is_match(sample){return Some("cpp")}
    if OBJ
        .get_or_init(|| Regex::new(r"@(?:interface|implementation|protocol|synthesize)\b").unwrap())
        .is_match(sample)
    {
        Some("objc")
    } else {
        Some("c")
    }
}
