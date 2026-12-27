//! Runtime-free adapter around the pinned upstream tree-sitter walkers.
//! Parsing source does not execute it or access the filesystem/network.
mod decode;
mod delphi_forms;
mod identity;
mod file_local;
pub use file_local::{certified_file_local, file_local_language};
mod language;
mod preparse;
pub use preparse::CFamilyRule;
mod templates;
pub mod swift_objc;
use cg_core::GraphFile;
pub use cg_kernel::LANGUAGES as NATIVE_LANGUAGES;
pub use language::detect_language;
pub use templates::shopify_section_target;
pub use templates::{
    legacy_sql_map, mybatis_mapper_authority, LegacyDeclaration, LegacyInclude, LegacySqlMap,
    UnprovenSqlMap,
};
use std::fmt;
pub use templates::{embedded_component_bindings, embedded_modules, is_play_routes, mybatis_mapper_namespace};

#[derive(Debug)]
pub enum ExtractError {
    Unsupported(String),
    Syntax(String),
    Contract(String),
}
impl ExtractError {
    /// Only the native walker explicitly refusing an error-bearing parse tree.
    /// Parser limits, missing grammar, null trees and contract errors are fatal.
    pub fn is_rejected_parse_tree(&self) -> bool {
        matches!(self, Self::Syntax(message) if message == "parse tree contains syntax errors; no graph produced")
    }
}
impl fmt::Display for ExtractError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(lang) => write!(f, "no native grammar for {lang}"),
            Self::Syntax(msg) => write!(f, "cannot extract file: {msg}"),
            Self::Contract(msg) => write!(f, "invalid native kernel output: {msg}"),
        }
    }
}
impl std::error::Error for ExtractError {}
/// Native grammar and specialized extractor mode IDs. This is a capability
/// inventory, not a guarantee of extraction for every source in that language.
pub fn supported_languages() -> impl Iterator<Item = &'static str> {
    NATIVE_LANGUAGES.into_iter().chain([
        "cfml", "cfscript", "cfquery", "svelte", "vue", "astro", "razor",
        "liquid", "yaml", "properties", "twig", "xml",
    ])
}
/// Parse source-local facts. Resolution, hashing, storage policy and repo path
/// validation belong to the indexing layer. Lines are 1-based, columns UTF-16.
pub fn extract(path: &str, source: &str, language: &str) -> Result<GraphFile, ExtractError> {
    extract_mode(path, source, language, true)
}
/// Original walker facts, before publication-time duplicate normalization.
/// Useful for differential testing; do not insert raw rows into a unique-ID store.
pub fn extract_raw(path: &str, source: &str, language: &str) -> Result<GraphFile, ExtractError> {
    extract_mode(path, source, language, false)
}
fn extract_mode(
    path: &str,
    source: &str,
    language: &str,
    canonical: bool,
) -> Result<GraphFile, ExtractError> {
    if source.len() > 4 * 1024 * 1024 {
        return Err(ExtractError::Syntax(
            "file exceeds 4 MiB parser budget".into(),
        ));
    }
    if language == "pascal" && delphi_forms::matches(path) {
        return Ok(delphi_forms::parse(path, source));
    }
    if let Some(result) = templates::extract(path, source, language, canonical) {
        return result;
    }
    if !NATIVE_LANGUAGES.contains(&language) {
        return Err(ExtractError::Unsupported(language.into()));
    }
    let prepared = preparse::prepare(path, source, language);
    let extract = if canonical {
        cg_kernel::extract_for_index
    } else {
        cg_kernel::extract
    };
    let metal = (language == "cpp" && path.to_ascii_lowercase().ends_with(".metal"))
        .then(|| preparse::shader::metal_entries(&prepared))
        .flatten();
    let input = metal.as_ref().map_or(prepared.as_ref(), |(text, _)| text.as_str());
    let raw = extract(path, input, language).map_err(ExtractError::Syntax)?;
    let mut facts = decode::decode(raw, path, language, canonical)?;
    if let Some((_, entries)) = metal {
        preparse::shader::qualify(&mut facts, &entries);
    }
    if canonical && language == "swift" {
        swift_objc::annotate(&mut facts, source);
    }
    Ok(facts)
}
