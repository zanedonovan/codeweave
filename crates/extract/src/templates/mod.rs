// Copyright 2026 Google LLC; includes MIT-derived SpannerCG extractor behavior.
//! Extraction of mixed-language components without executing project scripts.
mod coldfusion;
mod component;
pub use component::{embedded_component_bindings, embedded_modules};
mod config_keys;
mod data;
mod drupal;
mod theme_sections;
pub use theme_sections::target as shopify_section_target;
mod xml_authority;
pub use xml_authority::{
    legacy_sql_map, mybatis_mapper_authority, mybatis_mapper_namespace, LegacyDeclaration,
    LegacyInclude, LegacySqlMap, UnprovenSqlMap,
};
mod lex;
use crate::ExtractError;
use cg_core::{Edge, GraphFile, Node, Reference};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;
use std::sync::OnceLock;
macro_rules! re {
    ($pattern:literal) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($pattern).expect("constant extractor regex"))
    }};
}
pub(super) use re;
pub fn is_play_routes(path: &str) -> bool {
    path == "conf/routes" || path.ends_with("/conf/routes") || path.ends_with(".routes")
}
pub(super) fn detect(path: &str, _source: &str) -> Option<&'static str> {
    if is_play_routes(path) {
        return Some("yaml");
    }
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "vue" => "vue",
        "svelte" => "svelte",
        "astro" => "astro",
        "liquid" => "liquid",
        "razor" | "cshtml" => "razor",
        "cfc" | "cfm" => "cfml",
        "cfs" => "cfscript",
        "yml" | "yaml" => "yaml",
        "properties" => "properties",
        "twig" => "twig",
        "xml" => "xml",
        "json"
            if path.split('/').any(|p| {
                p.eq_ignore_ascii_case("sections") || p.eq_ignore_ascii_case("templates")
            }) =>
        {
            "liquid"
        }
        _ => return None,
    })
}
struct Writer<'s> {
    src: &'s str,
    path: &'s str,
    lang: &'s str,
    g: GraphFile,
    lines: Vec<usize>,
    unicode: Vec<(usize, usize)>,
    ids: BTreeMap<String, usize>,
    refs: BTreeSet<(String, String, String, usize)>,
}
impl<'s> Writer<'s> {
    fn new(path: &'s str, src: &'s str, lang: &'s str) -> Self {
        let mut lines = vec![0];
        let mut unicode = vec![];
        let mut excess = 0;
        for (i, c) in src.char_indices() {
            if c == '\n' {
                lines.push(i + 1)
            }
            if !c.is_ascii() {
                excess += c.len_utf8() - c.len_utf16();
                unicode.push((i + c.len_utf8(), excess));
            }
        }
        Self {
            path,
            src,
            lang,
            g: GraphFile {
                path: path.into(),
                language: lang.into(),
                ..Default::default()
            },
            lines,
            unicode,
            ids: BTreeMap::new(),
            refs: BTreeSet::new(),
        }
    }
    fn u16off(&self, i: usize) -> usize {
        let k = self.unicode.partition_point(|(end, _)| *end <= i);
        i - if k == 0 { 0 } else { self.unicode[k - 1].1 }
    }
    fn pos(&self, i: usize) -> (u32, u32) {
        let n = self.lines.partition_point(|&x| x <= i);
        (
            n as u32,
            (self.u16off(i) - self.u16off(self.lines[n - 1])) as u32,
        )
    }
    fn node(&mut self, kind: &str, name: &str, q: String, id: String, r: Range<usize>) -> String {
        let (sl, sc) = self.pos(r.start);
        let (el, ec) = self.pos(r.end);
        let mut id = id;
        if let Some(&row) = self.ids.get(&id) {
            let existing = &self.g.nodes[row];
            if (existing.start_line, existing.start_column) == (sl, sc) {
                return id;
            }
            id = format!("{id}@{}", r.start);
            if self.ids.contains_key(&id) {
                return id;
            }
        }
        self.ids.insert(id.clone(), self.g.nodes.len());
        self.g.nodes.push(Node {
            id: id.clone(),
            kind: kind.into(),
            name: name.into(),
            qualified_name: q,
            file_path: self.path.into(),
            language: self.lang.into(),
            start_line: sl,
            end_line: el,
            start_column: sc,
            end_column: ec,
            metadata: serde_json::json!({}),
            ..Default::default()
        });
        id
    }
    /// Metadata belongs to the identity returned by an adapter. Repeated visits
    /// can return a prior row, not necessarily the most recently inserted one.
    fn stored(&mut self, id: &str) -> &mut Node {
        &mut self.g.nodes[self.ids[id]]
    }
    fn root(&mut self, component: bool) -> String {
        let path = Path::new(self.path);
        let key = if component { "component" } else { "file" };
        let name = if component {
            path.file_stem()
        } else {
            path.file_name()
        }
        .and_then(|x| x.to_str())
        .unwrap_or(self.path);
        let id = cg_kernel::node_id(self.path, key, if component { name } else { self.path }, 1);
        let q = if component {
            format!("{}::{name}", self.path)
        } else {
            self.path.into()
        };
        let id = self.node(key, name, q, id, 0..self.src.len());
        if component {
            self.stored(&id).metadata["isExported"] = true.into()
        }
        id
    }
    fn child(
        &mut self,
        parent: &str,
        kind: &str,
        name: &str,
        key: &str,
        q: String,
        span: Range<usize>,
    ) -> String {
        let id = cg_kernel::node_id(self.path, kind, key, self.pos(span.start).0);
        let id = self.node(kind, name, q, id, span);
        self.contains(parent, &id);
        id
    }
    fn contains(&mut self, parent: &str, child: &str) {
        self.g.edges.push(Edge {
            source: parent.into(),
            target: child.into(),
            kind: "contains".into(),
            provenance: "heuristic".into(),
            ..Default::default()
        })
    }
    fn reference(&mut self, from: &str, name: &str, kind: &str, at: usize) {
        let key = (from.to_owned(), name.to_owned(), kind.to_owned(), at);
        if !self.refs.insert(key) {
            return;
        }
        let (line, column) = self.pos(at);
        self.g.references.push(Reference {
            from_node_id: from.into(),
            reference_name: name.into(),
            reference_kind: kind.into(),
            line,
            column,
            ..Default::default()
        })
    }
    // Offset existing native parser coordinates onto the original source. Disambiguate
    // equal IDs across blocks; never copy a synthetic filename into published metadata.
    fn embed(
        &mut self,
        parent: &str,
        language: &str,
        span: Range<usize>,
        canonical: bool,
    ) -> Result<(), ExtractError> {
        let content = &self.src[span.clone()];
        if content.trim().is_empty() {
            return Ok(());
        }
        let raw = crate::extract_mode(self.path, content, language, canonical)?;
        self.merge_block(parent, span.start, raw);
        Ok(())
    }
    /// Rebase a compiler-emitted block by byte location. Unowned endpoints are
    /// ignored rather than attributed to an unrelated component or another script.
    fn merge_block(&mut self, parent: &str, start: usize, raw: GraphFile) {
        let (line, col) = self.pos(start);
        let offset = |l: u32, c: u32| (l + line - 1, c + if l == 1 { col } else { 0 });
        let mut ids = BTreeMap::new();
        for mut n in raw.nodes {
            if n.kind == "file" {
                if !self.ids.contains_key(&n.id) {
                    let file_id = self.node(
                        "file",
                        &n.name,
                        self.path.into(),
                        n.id.clone(),
                        0..self.src.len(),
                    );
                    self.contains(parent, &file_id);
                }
                ids.insert(n.id.clone(), n.id);
                continue;
            }
            let prior = n.id.clone();
            (n.start_line, n.start_column) = offset(n.start_line, n.start_column);
            (n.end_line, n.end_column) = offset(n.end_line, n.end_column);
            if let Some(&row) = self.ids.get(&n.id) {
                let old = &self.g.nodes[row];
                if (old.start_line, old.start_column) != (n.start_line, n.start_column) {
                    n.id = format!("{}@{}", n.id, start);
                }
            }
            ids.insert(prior, n.id.clone());
            if self.ids.contains_key(&n.id) {
                continue;
            }
            self.ids.insert(n.id.clone(), self.g.nodes.len());
            n.language = self.lang.into();
            self.contains(parent, &n.id);
            self.g.nodes.push(n);
        }
        for mut e in raw.edges {
            let (Some(from), Some(to)) = (ids.get(&e.source), ids.get(&e.target)) else {
                continue;
            };
            if from == to || (from == parent && e.kind == "contains") {
                continue;
            }
            e.source = from.clone();
            e.target = to.clone();
            if let Some(l) = e.line {
                let (ln, cl) = offset(l, e.column.unwrap_or(0));
                e.line = Some(ln);
                if e.column.is_some() {
                    e.column = Some(cl);
                }
            }
            self.g.edges.push(e)
        }
        for mut r in raw.references {
            let Some(id) = ids.get(&r.from_node_id) else {
                continue;
            };
            r.from_node_id = id.clone();
            (r.line, r.column) = offset(r.line, r.column);
            self.g.references.push(r)
        }
        self.g.diagnostics.extend(raw.diagnostics);
    }
}
pub(super) fn extract(
    path: &str,
    src: &str,
    lang: &str,
    canonical: bool,
) -> Option<Result<GraphFile, ExtractError>> {
    let adapter: fn(&mut Writer<'_>, bool) -> Result<(), ExtractError> = match lang {
        "cfml" | "cfscript" | "cfquery" => coldfusion::build,
        "svelte" | "vue" | "astro" | "razor" => component::build,
        "liquid" | "yaml" | "properties" | "twig" | "xml" => |w, canonical| {
            data::build(w, canonical);
            Ok(())
        },
        _ => return None,
    };
    let mut w = Writer::new(path, src, lang);
    Some(adapter(&mut w, canonical).map(|()| w.g))
}

#[cfg(test)]
#[path = "../../tests/support/template_merge_contract.rs"]
mod merge_contract;
