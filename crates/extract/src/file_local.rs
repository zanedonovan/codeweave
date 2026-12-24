//! Strict selected-only tracking profile. The ordinary data adapters keep
//! their existing tolerant behavior; a selected certificate is stricter.
use crate::{detect_language, extract, ExtractError};
use cg_core::GraphFile;
use std::collections::BTreeSet;

/// The exact supported suffix/detector pair, evaluated without source sniffing.
pub fn file_local_language(path: &str) -> Option<&'static str> {
    let mode = if path.ends_with(".yaml") || path.ends_with(".yml") {
        "yaml"
    } else if path.ends_with(".properties") {
        "properties"
    } else if path.ends_with(".twig") {
        "twig"
    } else {
        return None;
    };
    (detect_language(path, "") == Some(mode)).then_some(mode)
}
fn syntax_yaml(source: &str) -> bool {
    let mut parser = tree_sitter::Parser::new();
    if parser
        .set_language(&tree_sitter_yaml::LANGUAGE.into())
        .is_err()
    {
        return false;
    }
    let Some(tree) = parser.parse(source, None) else {
        return false;
    };
    if tree.root_node().has_error() {
        return false;
    }
    let mut cursor = tree.walk();
    let mut seen = 0usize;
    loop {
        let n = cursor.node();
        seen += 1;
        let kind = n.kind();
        if seen > 262_144
            || n.is_missing()
            || n.is_error()
            || ["anchor", "alias", "tag", "directive"]
                .iter()
                .any(|k| kind.contains(k))
        {
            return false;
        }
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return true;
            }
        }
    }
}
fn syntax_properties(source: &str) -> bool {
    !source.contains('\\')
        // Match physical-line authority: the native adapter splits CR or LF.
        // A lone CR could otherwise hide an unvalidated subsequent key.
        && source.as_bytes().iter().enumerate().all(|(i,b)| *b!=b'\r' || source.as_bytes().get(i+1)==Some(&b'\n'))
        && source.lines().all(|line| {
            let line = line.trim_start_matches([' ', '\t']);
            if line.is_empty() || line.starts_with(['#', '!']) {
                return true;
            }
            let Some(at) = line.find(['=', ':']) else {
                return false;
            };
            let key = line[..at].trim_end_matches([' ', '\t']);
            !key.is_empty()
                && key.len() <= 1024
                && key
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']'))
        })
}
fn identifier(s: &str) -> bool {
    let mut bytes = s.bytes();
    bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn syntax_twig(mut source: &str) -> bool {
    if ["{%", "%}", "{#", "#}"].iter().any(|v| source.contains(v)) {
        return false;
    }
    while let Some(at) = source.find("{{") {
        if source[..at].contains("}}") {
            return false;
        }
        source = &source[at + 2..];
        let Some(end) = source.find("}}") else {
            return false;
        };
        if !source[..end].trim().split('.').all(identifier) {
            return false;
        }
        source = &source[end + 2..];
    }
    !source.contains("}}")
}
fn actual_ranges(g: &GraphFile, source: &str) -> bool {
    let lengths: Vec<_> = source
        .split('\n')
        .map(|s| s.encode_utf16().count())
        .collect();
    let coord = |line: u32, col: u32| {
        line.checked_sub(1)
            .and_then(|i| lengths.get(i as usize))
            .is_some_and(|n| col as usize <= *n)
    };
    let mut ids = BTreeSet::new();
    g.nodes.iter().all(|n| {
        matches!(g.language.as_str(), "yaml" | "properties")
            && n.kind == "constant"
            && n.file_path == g.path
            && n.language == g.language
            && !n.qualified_name.is_empty()
            && n.qualified_name.len() <= 1024
            && !n.qualified_name.chars().any(char::is_control)
            && !n.name.is_empty()
            && Some(n.name.as_str()) == n.qualified_name.rsplit('.').next()
            && n.signature.as_deref() == Some(n.qualified_name.as_str())
            && n.docstring.is_none()
            && n.scip_symbol.is_none()
            && n.metadata == serde_json::json!({"configKeyOrigin":"structural-v1"})
            && n.id == cg_kernel::node_id(&g.path, "constant", &n.qualified_name, n.start_line)
            && ids.insert(n.id.as_str())
            && coord(n.start_line, n.start_column)
            && coord(n.end_line, n.end_column)
            && (n.start_line, n.start_column) < (n.end_line, n.end_column)
    })
}
/// Native data facts with a deliberately conservative local syntax and fact
/// certificate, not an assertion of application or template reachability.
pub fn certified_file_local(
    path: &str,
    source: &str,
    language: &str,
) -> Result<GraphFile, ExtractError> {
    if file_local_language(path) != Some(language)
        || source.len() > 4 * 1024 * 1024
        || source
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(ExtractError::Contract(
            "unsupported bounded file-local input".into(),
        ));
    }
    let syntax = match language {
        "yaml" => syntax_yaml(source),
        "properties" => syntax_properties(source),
        "twig" => syntax_twig(source),
        _ => false,
    };
    if !syntax {
        return Err(ExtractError::Syntax(
            "unsupported file-local source shape".into(),
        ));
    }
    let graph = extract(path, source, language)?;
    if graph.path != path
        || graph.language != language
        || graph.source.is_some()
        || !graph.edges.is_empty()
        || !graph.references.is_empty()
        || !graph.diagnostics.is_empty()
        || !actual_ranges(&graph, source)
    {
        return Err(ExtractError::Contract(
            "unsupported file-local facts".into(),
        ));
    }
    Ok(graph)
}
