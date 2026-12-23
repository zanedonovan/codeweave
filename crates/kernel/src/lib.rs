// Copyright 2026 Google LLC
//
// Use of this source code is governed by an MIT-style
// license that can be found in the LICENSE file or at
// https://opensource.org/licenses/MIT.

//! Native syntax walkers from the pinned SpannerCG revision.
#![deny(clippy::all)]

mod buffers;
mod ccpp;
pub mod cfnptr;
pub mod c_typedef_control;
pub mod c_conditional_table;
mod csharp;
mod dart;
mod docstring;
mod ids;
mod iac;
mod syntax;
mod erlang;
mod solidity;
mod vbnet;
mod objc;
mod pascal;
mod cobol;
mod go;
mod java;
mod kotlin;
mod langs;
mod limits;
mod lua;
mod php;
mod rlang;
mod script_imports;
pub mod source_mask;
mod ruby;
mod rustlang;
mod scala;
mod swift;
mod textutil;
mod python;
mod tsjs;


pub use buffers::{EmitOut, KERNEL_ABI_VERSION, META_SIZE, NODE_ROW_SIZE, EDGE_ROW_SIZE, REF_ROW_SIZE, EDGE_KINDS, NODE_KINDS, NONE, FUNCTION_REF_CODE};
pub use langs::{grammar_for, LANGUAGES};
pub use ids::node_id;
pub use tree_sitter as ts;
pub use ccpp::{certified_include_eof,certified_cpp_member_tree,recover_mangled_cpp_name,strip_cpp_template_args};
pub use kotlin::{certified_kotlin_member_tree, KOTLIN_MEMBER_RECOVERY};


/// Extract a single UTF-8 repository-relative source file, without reading disk.
pub fn extract(path: &str, content: &str, language: &str) -> Result<EmitOut, String> {
    if content.len() > 4 * 1024 * 1024 { return Err("file exceeds 4 MiB parser budget".into()); }
    match language {
        "terraform" | "nix" => iac::extract(path, content, language),
        "cobol" => cobol::extract(path,content),
        "pascal" => pascal::extract(path,content),
        "objc" => objc::extract(path,content),
        "vbnet" => vbnet::extract(path,content),
        "solidity" => solidity::extract(path,content),
        "erlang" => erlang::extract(path,content),
        "java" => java::extract(path, content),
        "python" => python::extract(path, content),
        "go" => go::extract(path, content),
        "rust" => rustlang::extract(path, content),
        "csharp" => csharp::extract(path, content),
        "ruby" => ruby::extract(path, content),
        "php" => php::extract(path, content),
        "swift" => swift::extract(path, content),
        "kotlin" => kotlin::extract(path, content),
        "r" => rlang::extract(path, content),
        "scala" => scala::extract(path, content),
        "dart" => dart::extract(path, content),
        "lua" | "luau" => lua::extract(path, content, language),
        "c" | "cpp" => ccpp::extract(path, content, language),
        "typescript" | "tsx" | "javascript" | "jsx" | "arkts" => tsjs::extract(path, content, language),
        _ => Err(format!("no native grammar for {language}")),
    }
}

/// Published source facts use import-bound React component identities; `extract` preserves
/// the pinned syntactic oracle for compatibility diagnostics.
pub fn extract_for_index(path:&str, content:&str, language:&str)->Result<EmitOut,String>{
    if matches!(language, "lua" | "luau" | "r") {
        if content.len() > 4 * 1024 * 1024 {
            return Err("file exceeds 4 MiB parser budget".into());
        }
        return if language == "r" {
            rlang::extract_mode(path, content, true)
        } else {
            lua::extract_mode(path, content, language, true)
        };
    }
    if language == "terraform" {
        if content.len() > 4 * 1024 * 1024 {
            return Err("file exceeds 4 MiB parser budget".into());
        }
        return iac::extract_mode(path, content, language, true);
    }
    if language == "java" {
        if content.len() > 4 * 1024 * 1024 {
            return Err("file exceeds 4 MiB parser budget".into());
        }
        return java::extract_mode(path, content, true);
    }
    if matches!(language,"tsx"|"jsx"|"typescript"|"javascript") {
        if content.len()>4*1024*1024{return Err("file exceeds 4 MiB parser budget".into())}
        return tsjs::extract_mode(path,content,language,true);
    }
    extract(path,content,language)
}
