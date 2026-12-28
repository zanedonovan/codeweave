//! Navigation from explicit language syntax to admitted files. No filesystem
//! lookups, package loaders, preprocessors, external schemes, or global joins.
mod dart;
pub(crate) use dart::uri as dart_plain_import_uri;
mod directives;
mod ruby_mixins;
use cg_core::{Edge, GraphFile, Node as Symbol};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub(super) struct Dependencies {
    units: BTreeMap<String, Unit>,
    ruby_loader_shadow: bool,
    ruby_require_shadow: bool,
    ruby_mixins: ruby_mixins::Evidence,
}
#[derive(Default)]
struct Unit {
    // All relative imports must be accounted for before a type use can bind.
    paths: Vec<String>,
    exports: BTreeMap<String, Option<String>>,
    import_sites: Vec<(String, u32, u32)>,
    ruby_require_sites: Vec<(String, u32, u32)>,
    type_sites: Vec<(String, String, String, u32, u32)>,
    complete_dart_scope: bool,
}
struct Spans(Vec<(usize, usize)>);
impl Spans {
    fn new(s: &str) -> Self {
        let mut extra = 0;
        Self(
            s.char_indices()
                .filter_map(|(i, c)| {
                    extra += c.len_utf8() - c.len_utf16();
                    (!c.is_ascii()).then_some((i + c.len_utf8(), extra))
                })
                .collect(),
        )
    }
    fn excess(&self, byte: usize) -> usize {
        self.0
            .partition_point(|(end, _)| *end <= byte)
            .checked_sub(1)
            .map_or(0, |i| self.0[i].1)
    }
    fn pos(&self, n: Node) -> (u32, u32) {
        let at = n.start_byte();
        let pos = n.start_position();
        (
            (pos.row + 1) as u32,
            (pos.column - (self.excess(at) - self.excess(at - pos.column))) as u32,
        )
    }
}
fn kids(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut ks = kids(n);
    let one = ks.next()?;
    ks.next().is_none().then_some(one)
}
fn walk(root: Node, mut visit: impl FnMut(Node)) {
    let mut c = root.walk();
    loop {
        visit(c.node());
        if c.goto_first_child() {
            continue;
        }
        loop {
            if c.goto_next_sibling() {
                break;
            }
            if !c.goto_parent() {
                return;
            }
        }
    }
}
fn text<'a>(s: &'a str, n: Node) -> &'a str {
    &s[n.byte_range()]
}
fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}
fn local(origin: &str, operand: &str) -> Option<String> {
    if operand.is_empty()
        || operand.len() > 1024
        || operand.starts_with('/')
        || operand.ends_with('/')
    {
        return None;
    }
    let mut parts: Vec<_> = origin.split('/').collect();
    parts.pop()?;
    for part in operand.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            "" => return None,
            s if ident(s) => parts.push(s),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}
fn file(g: &GraphFile) -> Option<&Symbol> {
    let mut fs = g
        .nodes
        .iter()
        .filter(|n| n.kind == "file" && n.file_path == g.path);
    let f = fs.next()?;
    fs.next().is_none().then_some(f)
}
fn edge(from: &str, to: &str, kind: &str, line: u32, col: u32, basis: &str) -> Edge {
    Edge {
        source: from.into(),
        target: to.into(),
        kind: kind.into(),
        line: Some(line),
        column: Some(col),
        provenance: "heuristic".into(),
        metadata: json!({"basis":basis,"runtimeVerified":false}),
        ..Default::default()
    }
}
impl Dependencies {
    pub fn scan(&mut self, g: &GraphFile, s: &str) {
        if !matches!(g.language.as_str(), "ruby" | "dart" | "pascal") {
            return;
        }
        if s.len() > 4 * 1024 * 1024 {
            if g.language == "ruby" {
                self.ruby_mixins.invalidate();
                self.ruby_require_shadow |= s.contains("require");
                if s.contains("require_relative") {
                    self.ruby_loader_shadow = true;
                }
            }
            return;
        }
        if g.language == "pascal" && (!g.path.ends_with(".pas") || !s.contains('$')) {
            return;
        }
        let mut p = Parser::new();
        let Some(t) = cg_kernel::grammar_for(&g.language)
            .and_then(|l| p.set_language(&l).ok())
            .and_then(|_| p.parse(s, None))
        else {
            if g.language == "ruby" {
                self.ruby_mixins.invalidate();
                self.ruby_require_shadow |= s.contains("require");
            }
            return;
        };
        let root = t.root_node();
        if root.has_error() {
            if g.language == "ruby" {
                self.ruby_mixins.invalidate();
                self.ruby_require_shadow |= s.contains("require");
                if s.contains("require_relative") {
                    self.ruby_loader_shadow = true;
                }
            }
            return;
        }
        let spans = Spans::new(s);
        let unit = match g.language.as_str() {
            "dart" => dart::unit(g, s, root, &spans),
            "ruby" => {
                let mut relative =
                    directives::ruby(g, s, root, &spans, &mut self.ruby_loader_shadow);
                let plain =
                    directives::ruby_require(s, root, &spans, &mut self.ruby_require_shadow);
                if !plain.is_empty() {
                    relative
                        .get_or_insert_with(Unit::default)
                        .ruby_require_sites = plain;
                }
                relative
            }
            _ => directives::pascal(g, s, root, &spans),
        };
        if g.language == "ruby" {
            self.ruby_mixins.scan(g, root, s, &spans, unit.as_ref());
        }
        if let Some(unit) = unit {
            self.units.insert(g.path.clone(), unit);
        }
    }
    pub fn apply(self, fs: &[GraphFile], covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let files = fs
            .iter()
            .filter(|f| matches!(f.language.as_str(), "ruby" | "dart" | "pascal"))
            .map(|g| (g.path.as_str(), g))
            .collect::<BTreeMap<_, _>>();
        let mut folds = BTreeMap::new();
        for path in files.keys() {
            *folds.entry(path.to_ascii_lowercase()).or_insert(0usize) += 1;
        }
        // Index only requested suffixes; do not enumerate a candidate per call/file pair.
        let requested: BTreeSet<&str> = self
            .units
            .values()
            .flat_map(|u| {
                u.ruby_require_sites
                    .iter()
                    .map(|(path, _, _)| path.as_str())
            })
            .collect();
        let mut suffixes = BTreeMap::<&str, Option<&GraphFile>>::new();
        for (&path, &g) in &files {
            if g.language != "ruby" {
                continue;
            }
            for (at, _) in path.match_indices('/') {
                let suffix = &path[at + 1..];
                if requested.contains(suffix) {
                    suffixes
                        .entry(suffix)
                        .and_modify(|candidate| *candidate = None)
                        .or_insert(Some(g));
                }
            }
        }
        let mut out = BTreeMap::new();
        for (src, u) in &self.units {
            if covered.contains(src.as_str()) || folds.get(&src.to_ascii_lowercase()) != Some(&1) {
                continue;
            }
            let Some(f) = files.get(src.as_str()) else {
                continue;
            };
            let Some(owner) = file(f) else { continue };
            let mut edges = Vec::new();
            if f.language == "ruby" && !self.ruby_require_shadow {
                for (p, l, c) in &u.ruby_require_sites {
                    // Upstream name-matcher prefers exact paths then suffixes. Unlike its
                    // proximity tiebreaker, leave competing load-path candidates unresolved.
                    let candidate = match files.get(p.as_str()) {
                        Some(g) => Some(*g),
                        None => suffixes.get(p.as_str()).copied().flatten(),
                    };
                    let Some(g) = candidate.filter(|g| {
                        g.language == "ruby"
                            && folds.get(&g.path.to_ascii_lowercase()) == Some(&1)
                            && !covered.contains(g.path.as_str())
                    }) else {
                        continue;
                    };
                    let Some(dst) = file(g) else {
                        continue;
                    };
                    if dst.id != owner.id {
                        edges.push(edge(
                            &owner.id,
                            &dst.id,
                            "imports",
                            *l,
                            *c,
                            "ruby-require-load-path-candidate",
                        ));
                    }
                }
            }
            for (p, l, c) in &u.import_sites {
                if f.language == "ruby" && self.ruby_loader_shadow {
                    continue;
                }
                let Some(g) = files.get(p.as_str()).filter(|g| {
                    g.language == f.language
                        && folds[&p.to_ascii_lowercase()] == 1
                        && !covered.contains(p.as_str())
                }) else {
                    continue;
                };
                if f.language == "pascal" && !g.nodes.iter().any(|n| n.kind == "component") {
                    continue;
                }
                let Some(dst) = file(g) else { continue };
                if dst.id == owner.id {
                    continue;
                }
                let basis = match f.language.as_str() {
                    "dart" => "dart-relative-library",
                    "ruby" => "ruby-require-relative-candidate",
                    _ => "delphi-form-resource",
                };
                edges.push(edge(&owner.id, &dst.id, "imports", *l, *c, basis));
            }
            if f.language == "dart" && u.complete_dart_scope {
                let deps = u
                    .paths
                    .iter()
                    .map(|p| {
                        files.get(p.as_str()).filter(|g| {
                            g.language == "dart"
                                && !covered.contains(p.as_str())
                                && folds[&p.to_ascii_lowercase()] == 1
                        })?;
                        self.units.get(p).filter(|v| v.complete_dart_scope)
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(deps) = deps {
                    for (from, name, kind, line, col) in &u.type_sites {
                        if u.exports.contains_key(name) {
                            continue;
                        }
                        let mut defs = deps.iter().filter_map(|v| v.exports.get(name));
                        let Some(Some(target)) = defs.next() else {
                            continue;
                        };
                        if defs.next().is_none() {
                            edges.push(edge(
                                from,
                                target,
                                kind,
                                *line,
                                *col,
                                "dart-imported-declaration",
                            ));
                        }
                    }
                }
            }
            if !edges.is_empty() {
                out.insert(src.clone(), edges);
            }
        }
        self.ruby_mixins
            .apply(fs, covered, self.ruby_loader_shadow, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn links(inputs: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        let fs: Vec<_> = inputs
            .iter()
            .map(|(p, lang, src)| cg_extract::extract(p, src, lang).unwrap())
            .collect();
        let mut deps = Dependencies::default();
        for (f, (_, _, s)) in fs.iter().zip(inputs) {
            deps.scan(f, s);
        }
        deps.apply(&fs, &BTreeSet::new())
            .into_values()
            .flatten()
            .map(|e| {
                (
                    e.target,
                    e.kind,
                    e.metadata["basis"].as_str().unwrap().into(),
                )
            })
            .collect()
    }
    #[test]
    fn only_a_literal_operand_staying_inside_source_root() {
        assert_eq!(local("a/b.rb", "../leaf"), Some("leaf".into()));
        for invalid in [
            "../../leaf",
            "/x",
            "lib//leaf",
            "x/",
            "package:x",
            "x#{y}",
            "x\\y",
            "",
        ] {
            assert_eq!(local("a/b.rb", invalid), None);
        }
    }
    #[test]
    fn bare_imported_type_not_a_qualified_declaration_with_same_tail() {
        let check = |ty: &str| {
            let code = format!("import 'lib.dart';\nclass C extends {ty} {{}}\n");
            let facts = links(&[
                ("src.dart", "dart", &code),
                ("lib.dart", "dart", "class Base {}\n"),
            ]);
            facts
                .iter()
                .any(|(_, k, b)| k == "extends" && b == "dart-imported-declaration")
        };
        assert!(check("Base"));
        assert!(!check("foreign.Base"));
        assert!(!check("foreign. /* prefix still present */ Base"));
    }
    const MODEL: &str = "require_relative 'concerns'\nclass Model\n  include Trackable\n  prepend Cacheable\n  extend Loggable\nend\n";
    const CONCERNS: &str = "module Trackable\n  def track; end\nend\n\nmodule Cacheable\n  def cache; end\nend\n\nmodule Loggable\n  def log; end\nend\n";
    fn ruby_facts(inputs: &[(&str, &str)], covered: &[&str]) -> (Vec<GraphFile>, Vec<Edge>) {
        let fs: Vec<_> = inputs
            .iter()
            .map(|(p, s)| cg_extract::extract(p, s, "ruby").unwrap())
            .collect();
        let mut deps = Dependencies::default();
        for (f, (_, s)) in fs.iter().zip(inputs) {
            deps.scan(f, s);
        }
        let edges = deps
            .apply(&fs, &covered.iter().copied().collect())
            .into_values()
            .flatten()
            .collect();
        (fs, edges)
    }
    fn mixin_count(inputs: &[(&str, &str)]) -> usize {
        ruby_facts(inputs, &[])
            .1
            .iter()
            .filter(|e| e.metadata["basis"] == "ruby-explicit-local-mixin")
            .count()
    }
    #[test]
    fn ruby_explicit_local_mixin_declaration_sites_are_exact() {
        let inputs = [("lib/model.rb", MODEL), ("lib/concerns.rb", CONCERNS)];
        let (fs, edges) = ruby_facts(&inputs, &[]);
        let owner = fs[0].nodes.iter().find(|n| n.name == "Model").unwrap();
        let mixins: Vec<_> = edges
            .iter()
            .filter(|e| e.metadata["basis"] == "ruby-explicit-local-mixin")
            .collect();
        assert_eq!(mixins.len(), 3);
        for (name, operation, line) in [
            ("Trackable", "include", 3),
            ("Cacheable", "prepend", 4),
            ("Loggable", "extend", 5),
        ] {
            let target = fs[1].nodes.iter().find(|n| n.name == name).unwrap();
            let e = mixins.iter().find(|e| e.target == target.id).unwrap();
            assert_eq!(e.source, owner.id);
            assert_eq!(e.kind, "implements");
            assert_eq!((e.line, e.column), (Some(line), Some(2)));
            assert_eq!(e.metadata["mixinKind"], operation);
            assert_eq!(e.metadata["runtimeVerified"], false);
            assert_eq!(e.provenance, "heuristic");
        }
        assert!(edges
            .iter()
            .any(|e| e.metadata["basis"] == "ruby-require-relative-candidate"));
        for covered in ["lib/model.rb", "lib/concerns.rb"] {
            assert!(ruby_facts(&inputs, &[covered])
                .1
                .iter()
                .all(|e| e.metadata["basis"] != "ruby-explicit-local-mixin"));
        }
    }
    #[test]
    fn ruby_explicit_local_mixin_withholds_ambiguous_or_unproved_sources() {
        for source in [
            MODEL.replace("require_relative", "require"),
            MODEL.replace("'concerns'", "name"),
            MODEL.replace("'concerns'", "'concerns' if true"),
            MODEL.replace("require_relative 'concerns'\n", "") + "require_relative 'concerns'\n",
            MODEL.replace("'concerns'", "'../../concerns'"),
            MODEL.replace("class Model", "class Model < Parent"),
            MODEL.replace("include Trackable", "include Outer::Trackable"),
            MODEL.replace("include Trackable", "include Trackable if true"),
            MODEL.replace("include Trackable", "include Trackable, Cacheable"),
            MODEL.replace("include Trackable", "self.include Trackable"),
            MODEL.replace("include Trackable", "include x"),
            MODEL.replace(
                "include Trackable",
                "def include(x); end\n  include Trackable",
            ),
            MODEL.replace(
                "include Trackable",
                "Trackable = Module.new\n  include Trackable",
            ),
        ] {
            assert_eq!(
                mixin_count(&[("lib/model.rb", &source), ("lib/concerns.rb", CONCERNS)]),
                0,
                "{source}"
            );
        }
        for target in [
            "class Trackable; end",
            "module Outer; module Trackable; end; end",
            "require 'unknown'\nmodule Trackable; end",
            "module Other; end",
        ] {
            assert_eq!(
                mixin_count(&[("lib/model.rb", MODEL), ("lib/concerns.rb", target)]),
                0,
                "{target}"
            );
        }
        for competing in [
            "module Trackable; end",
            "class Trackable; end",
            "Trackable = Module.new",
            "module Outer; module Trackable; end; end",
        ] {
            assert_eq!(
                mixin_count(&[
                    ("lib/model.rb", MODEL),
                    ("lib/concerns.rb", CONCERNS),
                    ("extra.rb", competing)
                ]),
                2,
                "{competing}"
            );
        }
        for shadow in [
            "def require_relative(x); end",
            "def prepend(x); end",
            "alias include replacement",
            "eval('Trackable = nil')",
        ] {
            assert_eq!(
                mixin_count(&[
                    ("lib/model.rb", MODEL),
                    ("lib/concerns.rb", CONCERNS),
                    ("extra.rb", shadow)
                ]),
                0,
                "{shadow}"
            );
        }
        assert_eq!(
            mixin_count(&[
                ("lib/model.rb", MODEL),
                ("lib/concerns.rb", CONCERNS),
                ("lib/Concerns.rb", "module Other; end")
            ]),
            0
        );
        assert_eq!(mixin_count(&[("lib/model.rb", MODEL)]), 0);
    }
    #[test]
    fn ruby_plain_require_matches_only_unique_literal_path_candidates() {
        let source = "require \"app/fetcher\"\n";
        let target = "module App; class Fetcher; end; end\n";
        let basis = "ruby-require-load-path-candidate";
        let inputs = [
            ("lib/app/worker.rb", source),
            ("lib/app/fetcher.rb", target),
            ("lib/app/boot.rb", "require_relative 'fetcher'\n"),
        ];
        let (files, edges) = ruby_facts(&inputs, &[]);
        let dst = file(&files[1]).unwrap();
        assert!(edges.iter().any(|e| e.source == file(&files[0]).unwrap().id
            && e.target == dst.id
            && e.kind == "imports"
            && e.metadata["basis"] == basis
            && e.metadata["runtimeVerified"] == false));
        assert!(edges.iter().any(|e| e.source == file(&files[2]).unwrap().id
            && e.target == dst.id
            && e.metadata["basis"] == "ruby-require-relative-candidate"));
        for extra in ["other/app/fetcher.rb", "lib/App/Fetcher.rb"] {
            let mut cases = inputs.to_vec();
            cases.push((extra, target));
            assert!(ruby_facts(&cases, &[])
                .1
                .iter()
                .all(|e| e.metadata["basis"] != basis));
        }
        let mut cases = inputs.to_vec();
        cases.push(("app/fetcher.rb", target));
        let (files, edges) = ruby_facts(&cases, &[]);
        assert!(edges
            .iter()
            .any(|e| e.metadata["basis"] == basis && e.target == file(&files[3]).unwrap().id));
        for covered in ["lib/app/worker.rb", "lib/app/fetcher.rb"] {
            assert!(ruby_facts(&inputs, &[covered])
                .1
                .iter()
                .all(|e| e.metadata["basis"] != basis));
        }
        for code in [
            "require 'fetcher'",
            "require name",
            "require \"app/#{name}\"",
            "self.require 'app/fetcher'",
            "require 'app/fetcher' if condition",
            "require '../app/fetcher'",
            "require '/app/fetcher'",
            "require 'app//fetcher'",
            "require 'app/fetcher.so'",
        ] {
            assert!(
                ruby_facts(
                    &[("lib/app/worker.rb", code), ("lib/app/fetcher.rb", target)],
                    &[]
                )
                .1
                .iter()
                .all(|e| e.metadata["basis"] != basis),
                "{code}"
            );
        }
        for shadow in [
            "def require(x); end",
            "alias require replacement",
            "undef :require",
        ] {
            let mut cases = inputs.to_vec();
            cases.push(("hooks.rb", shadow));
            let (_, edges) = ruby_facts(&cases, &[]);
            assert!(edges.iter().all(|e| e.metadata["basis"] != basis));
            assert!(edges
                .iter()
                .any(|e| e.metadata["basis"] == "ruby-require-relative-candidate"));
        }
        for shadow in [
            "def require_relative(x); end",
            "alias require_relative replacement",
            "undef :require_relative",
        ] {
            let mut cases = inputs.to_vec();
            cases.push(("hooks.rb", shadow));
            let (_, edges) = ruby_facts(&cases, &[]);
            assert!(edges.iter().any(|e| e.metadata["basis"] == basis));
            assert!(edges
                .iter()
                .all(|e| e.metadata["basis"] != "ruby-require-relative-candidate"));
        }
        assert!(ruby_facts(
            &[
                ("lib/app/worker.rb", source),
                ("lib/notapp/fetcher.rb", target)
            ],
            &[]
        )
        .1
        .iter()
        .all(|e| e.metadata["basis"] != basis));
    }
    #[test]
    fn rewritten_or_undefined_loader_is_not_a_relative_import() {
        for (shadow, want) in [
            ("", true),
            ("def require_relative(x); end", false),
            ("alias require_relative replacement", false),
            ("undef :require_relative", false),
        ] {
            let facts = links(&[
                ("lib/boot.rb", "ruby", "require_relative 'worker'\n"),
                ("lib/worker.rb", "ruby", "module Work; end\n"),
                ("hooks.rb", "ruby", shadow),
            ]);
            assert_eq!(
                facts
                    .iter()
                    .any(|(_, _, b)| b == "ruby-require-relative-candidate"),
                want,
                "{shadow}"
            );
        }
    }
}
