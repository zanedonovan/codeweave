//! Published edge identity is scoped by archive repo + contributing file. Evidence is part of identity.
use crate::{Edge, GraphFile, Node, Reference};
use serde::Serialize;
use std::collections::HashSet;

/// Keep the first evidence record, retaining the input order. The seen set lives for
/// just this one file; the hot publication paths do not retain all repository edges.
pub(crate) fn unique(edges: &[Edge]) -> impl Iterator<Item = &Edge> {
    let mut seen = HashSet::new();
    edges.iter().filter(move |edge| seen.insert(*edge))
}

/// The file table separately owns retained source. Borrow the remaining fields rather
/// than cloning potentially large source text or deduplicating entire nodes/refs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FileFacts<'a> {
    path: &'a str,
    language: &'a str,
    content_hash: &'a str,
    source: Option<&'a str>,
    nodes: &'a [Node],
    edges: Vec<&'a Edge>,
    references: &'a [Reference],
    diagnostics: &'a [String],
}
impl<'a> From<&'a GraphFile> for FileFacts<'a> {
    fn from(file: &'a GraphFile) -> Self {
        // Exhaustive: adding a field to the archive model requires an explicit decision here.
        let GraphFile {
            path,
            language,
            content_hash,
            source: _,
            nodes,
            edges,
            references,
            diagnostics,
        } = file;
        Self {
            path,
            language,
            content_hash,
            source: None,
            nodes,
            edges: unique(edges).collect(),
            references,
            diagnostics,
        }
    }
}
