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
    } else if sample.contains("std::string") && qualified_cpp_declaration(source) {
        Some("cpp")
    } else {
        Some("c")
    }
}

/// Resolve a gap left by the legacy header hints. This certificate only looks
/// at actual direct free-function declarations, never conditional bodies.
fn qualified_cpp_declaration(source: &str) -> bool {
    use tree_sitter::Parser;
    if source.len() > 128 * 1024 {
        return false;
    }
    let parse = |mode| {
        let mut p = Parser::new();
        p.set_language(&cg_kernel::grammar_for(mode)?).ok()?;
        p.parse(source, None)
    };
    let Some(cpp) = parse("cpp") else {
        return false;
    };
    let root = cpp.root_node();
    if root.has_error() {
        return false;
    }
    let mut csr = root.walk();
    let mut direct = false;
    for n in root.named_children(&mut csr).filter(|n| !n.is_extra()) {
        match n.kind() {
            "preproc_include" => {}
            "preproc_call" if source[n.byte_range()].trim() == "#pragma once" => {}
            "declaration" => {
                let Some(f) = n
                    .child_by_field_name("declarator")
                    .filter(|v| v.kind() == "function_declarator")
                else {
                    continue;
                };
                if !f
                    .child_by_field_name("declarator")
                    .is_some_and(|v| v.kind() == "identifier")
                {
                    continue;
                }
                let exact = |v: tree_sitter::Node| {
                    v.kind() == "qualified_identifier" && &source[v.byte_range()] == "std::string"
                };
                let trailing = (0..f.named_child_count())
                    .filter_map(|i| f.named_child(i))
                    .find(|c| c.kind() == "trailing_return_type")
                    .and_then(|v| v.named_child(0))
                    .and_then(|v| v.child_by_field_name("type"));
                direct |=
                    n.child_by_field_name("type").is_some_and(exact) || trailing.is_some_and(exact);
            }
            _ => return false,
        }
    }
    direct && parse("c").is_some_and(|t| t.root_node().has_error())
}

#[cfg(test)]
mod qualified {
    use super::detect_language as detect;
    #[test]
    fn complete_header_requires_direct_cpp_spelling() {
        for d in ["std::string Name();", "auto Name()->std::string;"] {
            assert_eq!(
                detect(
                    "names.h",
                    &format!("/* 😀 */\r\n#include <string>\r\n{d}\r\n")
                ),
                Some("cpp")
            );
        }
        for d in [
            "/* std::string Name(); */\nint Name();",
            "const char *v=\"std::string Name();\";",
            "#if 0\nstd::string Name();\n#endif",
            "std::string Name();\nint broken(",
            "#define std other\nstd::string Name();",
            "int Name();",
        ] {
            assert_eq!(detect("names.h", d), Some("c"), "{d}");
        }
    }
}
