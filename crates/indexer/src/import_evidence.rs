//! Narrow, source-only navigation. File dependence and static type use do not
//! imply runtime invocation, import-path configuration, or compiler validity.
mod ark_extend;
mod cpp_free;
pub(crate) use cpp_free::same_tu_c_cast_types;
mod go;
mod java;
mod python;
pub(crate) mod python_roots;
mod quoted_header;
mod scala;

use cg_core::{Edge, GraphFile, Reference};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use tree_sitter::{Node, Parser};

type Links = BTreeMap<String, Vec<Edge>>;
type Covered<'a> = BTreeSet<&'a str>;
#[derive(Default)]
pub(super) struct Bridge {
    ark: Links,
    cpp_free: cpp_free::Evidence,
    scala: scala::Evidence,
    py: python::Evidence,
    py_root: Option<(python_roots::Manifest, python_roots::Evidence)>,
    java: java::Evidence,
    go: go::Evidence,
    local_header: quoted_header::Evidence,
}
impl Bridge {
    pub fn declared_python_root(&mut self, manifest: &python_roots::Manifest) {
        self.py_root = Some((manifest.clone(), Default::default()));
    }
    pub fn declared_python_links(&self, files: &[GraphFile], covered: &Covered<'_>) -> Vec<python_roots::PendingLink> {
        self.py_root.as_ref().map_or_else(Vec::new, |(m, e)| e.pending(m, files, covered))
    }
    #[cfg(test)]
    pub fn scan(&mut self, f: &GraphFile, src: &str) {
        self.scan_with_declared_source(f, src, false);
    }
    pub fn scan_with_declared_source(&mut self, f: &GraphFile, src: &str, declared_source: bool) {
        if matches!(f.language.as_str(), "c" | "cpp") {
            self.cpp_free.census(f);
        }
        let needed = match f.language.as_str() {
            "python" => self.py.file(f) || declared_source && self.py_root.as_ref().is_some_and(|(m, _)| m.module_for_path(&f.path).is_some()),
            "c" | "cpp" => {
                self.local_header.file(f, src)
                    || (cpp_free::header_file(f) && src.len() <= 128 * 1024)
                    || (f.language == "cpp" && src.contains("<string>"))
            }
            "arkts" => src.contains("Extend"),
            "java" | "go" | "scala" => true,
            _ => false,
        };
        if !needed {
            return;
        }
        let mut p = Parser::new();
        let Some(tree) = cg_kernel::grammar_for(&f.language)
            .and_then(|l| p.set_language(&l).ok())
            .and_then(|()| p.parse(src, None))
        else {
            return;
        };
        let root = tree.root_node();
        // Extraction can publish diagnostic-bearing partial files, never use
        // their incomplete scopes as evidence for one of these paths.
        if root.has_error() || !f.diagnostics.is_empty() {
            let eof_only = matches!(f.language.as_str(), "c" | "cpp")
                && !f.diagnostics.is_empty()
                && f.diagnostics.iter().all(|d| {
                    serde_json::from_str::<serde_json::Value>(d)
                        .ok()
                        .is_some_and(|j| {
                            j["code"] == "parse_recovery"
                                && j["reason"] == "cpp_include_eof_newline"
                        })
                });
            if eof_only && cg_kernel::certified_include_eof(&mut p, &tree, src).is_some() {
                // Retain original byte/line coordinates. No other resolver sees this partial tree.
                self.local_header.scan(f, root, src);
            }

            if f.language == "scala" {
                self.scala.opaque(f);
            }
            return;
        }
        if matches!(f.language.as_str(), "c" | "cpp") {
            self.cpp_free.scan(f, root, src);
        }
        match f.language.as_str() {
            "arkts" => {
                let e = ark_extend::edges(f, root, src);
                if !e.is_empty() {
                    self.ark.insert(f.path.clone(), e);
                }
            }
            "scala" => self.scala.scan(f, root, src),
            "python" => {
                self.py.scan(f, root, src);
                if declared_source {
                    if let Some((manifest, evidence)) = &mut self.py_root {
                        evidence.scan(manifest, f, src, root);
                    }
                }
            }
            "c" | "cpp" => self.local_header.scan(f, root, src),
            "java" => self.java.scan(f, root, src),
            "go" => self.go.scan(f, root, src),
            _ => unreachable!(),
        }
    }
    pub fn prepare_headers(&mut self, root: &cap_std::fs::Dir, abs: &Path) -> Vec<Option<String>> {
        self.local_header.prepare(root, abs)
    }
    pub fn visible_headers(&self) -> &BTreeSet<(String, String)> {
        &self.local_header.default_scope
    }
    pub fn apply(self, covered: &Covered<'_>, values_enabled: bool) -> Links {
        let mut out: Links = self
            .ark
            .into_iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
            .collect();
        self.cpp_free
            .link(covered, &self.local_header.default_scope, values_enabled, &mut out);
        self.scala.link(covered, &mut out);
        self.py.link(covered, &mut out);
        self.java.link(covered, &mut out);
        self.go.link(covered, &mut out);
        self.local_header.link(covered, &mut out);
        out
    }
}
fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn walk<'tree>(n: Node<'tree>, mut visit: impl FnMut(Node<'tree>)) {
    let mut c = n.walk();
    loop {
        visit(c.node());
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return;
            }
        }
    }
}
fn text<'s>(n: Node<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn ident(s: &str) -> bool {
    crate::resolution::ident(s)
}
fn dir(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |(parent, _)| parent)
}
fn file_name(p: &str) -> &str {
    Path::new(p)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("")
}
/// UTF-16 columns are part of our public graph. Build a sparse conversion
/// index once rather than walking a long/minified line once per reference.
struct References<'a> {
    sites: BTreeMap<(u32, u32, &'a str), Vec<&'a Reference>>,
    offsets: BTreeMap<usize, Vec<(usize, usize)>>,
}
impl<'a> References<'a> {
    fn of(f: &'a GraphFile, kind: &str, src: &str) -> Self {
        let mut sites = BTreeMap::<_, Vec<_>>::new();
        for r in f.references.iter().filter(|r| r.reference_kind == kind) {
            sites
                .entry((r.line, r.column, r.reference_name.as_str()))
                .or_default()
                .push(r);
        }
        let mut offsets = BTreeMap::<_, Vec<_>>::new();
        if !sites.is_empty() && !src.is_ascii() {
            for (row, line) in src.split('\n').enumerate() {
                let mut excess = 0;
                for (i, c) in line.char_indices().filter(|(_, c)| !c.is_ascii()) {
                    excess += c.len_utf8() - c.len_utf16();
                    offsets
                        .entry(row)
                        .or_default()
                        .push((i + c.len_utf8(), excess));
                }
            }
        }
        Self { sites, offsets }
    }
    fn at(&self, n: Node<'_>, name: &str) -> Option<&Reference> {
        let p = n.start_position();
        let delta = self
            .offsets
            .get(&p.row)
            .and_then(|v| {
                let past = v.partition_point(|(end, _)| *end <= p.column);
                past.checked_sub(1).map(|i| v[i].1)
            })
            .unwrap_or(0);
        let [r] = self
            .sites
            .get(&(p.row as u32 + 1, (p.column - delta) as u32, name))?
            .as_slice()
        else {
            return None;
        };
        Some(r)
    }
}
/// Lookup by line and spelling while retaining duplicates as ambiguity vetoes.
struct Declared<'a>(BTreeMap<(u32, &'a str), Vec<&'a cg_core::Node>>);
impl<'a> Declared<'a> {
    fn of(f: &'a GraphFile, kinds: &[&str]) -> Self {
        let mut map = BTreeMap::<_, Vec<_>>::new();
        for n in f.nodes.iter().filter(|n| kinds.contains(&n.kind.as_str())) {
            map.entry((n.start_line, n.name.as_str()))
                .or_default()
                .push(n);
        }
        Self(map)
    }
    fn single(&self, row: usize, name: &str) -> Option<&cg_core::Node> {
        let [n] = self.0.get(&(row as u32 + 1, name))?.as_slice() else {
            return None;
        };
        Some(n)
    }
}
struct Site {
    path: String,
    owner: String,
    line: u32,
    col: u32,
}
impl Site {
    fn new(f: &GraphFile, r: &Reference) -> Self {
        Self {
            path: f.path.clone(),
            owner: r.from_node_id.clone(),
            line: r.line,
            col: r.column,
        }
    }
    fn emit(
        &self,
        target: &Target,
        relation: &str,
        basis: &str,
        covered: &Covered<'_>,
        out: &mut Links,
    ) {
        if target.path == self.path
            || covered.contains(target.path.as_str())
            || covered.contains(self.path.as_str())
        {
            return;
        }
        out.entry(self.path.clone()).or_default().push(Edge {
            source: self.owner.clone(),
            target: target.id.clone(),
            kind: relation.into(),
            line: Some(self.line),
            column: Some(self.col),
            provenance: "heuristic".into(),
            metadata: serde_json::json!({"basis":basis,"runtimeVerified":false}),
        });
    }
}
struct Target {
    path: String,
    id: String,
}

#[cfg(test)]
mod tests;
