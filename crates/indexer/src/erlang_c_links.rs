// MIT, adapted from the pinned SpannerCG behaviour and function-pointer synthesis.
//! Conservative static cross-file synthesis. Scans are local to the already
//! authorized indexed corpus; no global symbol fallback or external I/O.
//! Edges use the original's `registeredAt` (which points to the call site,
//! **not** to the registration). The explicit `dispatchAt` alias is preferred.
//! Erlang requires a unique callback Behaviour/arity and unambiguous,
//! explicitly implementing module identity. C support certifies typed local arrays,
//! callback fields, and literal row projections from a directly included header.
//! A dynamic-index edge is a possible handler, not evidence that it ran.
//! No global bare-name fallback, general preprocessor or runtime execution.
mod c_arrays;
mod c_macros;
mod c_tables;
mod erlang;
use cg_core::{Edge, GraphFile};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};
#[derive(Default)]
pub(crate) struct Bridge {
    erlang: erlang::Behaviours,
    macros: c_macros::Macros,
    c_edges: BTreeMap<String, Vec<Edge>>,
}
impl Bridge {
    pub(crate) fn scan(&mut self, g: &GraphFile, source: &str) {
        self.try_scan(g, source);
    }
    /// True only when the grammar and bounded C-family scanner ran. The
    /// ordinary index remains conservative when a source cannot be scanned.
    pub(crate) fn try_scan(&mut self, g: &GraphFile, source: &str) -> bool {
        if !matches!(g.language.as_str(), "erlang" | "c" | "cpp") {
            return false;
        }
        let Some(grammar) = cg_kernel::grammar_for(&g.language) else {
            return false;
        };
        let mut parser = Parser::new();
        if parser.set_language(&grammar).is_err() {
            return false;
        }
        let Some(mut tree) = parser.parse(source, None) else {
            return false;
        };
        let mut guard = None;
        if tree.root_node().has_error() {
            if g.language != "c" {
                return false;
            }
            if let Some((control, _, _)) =
                cg_kernel::c_typedef_control::certify(&mut parser, &tree, source)
            {
                tree = control;
            } else if let Some(ctrl) = g
                .path
                .ends_with(".h")
                .then(|| cg_kernel::c_conditional_table::certify(&mut parser, source))
                .flatten()
            {
                tree = ctrl.layout;
                guard = Some(ctrl.switch);
            } else {
                return false;
            }
        }
        let macro_scan_available = g.language != "c"
            || self
                .macros
                .scan(&g.path, Some(g), source, tree.root_node(), guard);
        if g.language == "erlang" {
            self.erlang.scan(g, source, tree.root_node())
        } else if let Some(edges) = c_tables::edges(g, source, tree.root_node()) {
            self.c_edges.insert(g.path.clone(), edges);
        }
        // c_tables::edges returns None when there is no candidate at all
        // (including intentionally ambiguous registrations), not a parse error.
        macro_scan_available
    }
    pub(crate) fn needs_unretained_aux(&self) -> bool {
        !self.macros.aux_requested().is_empty()
    }
    /// Only read fragments requested by actual quoted includes that survived
    /// the authorized corpus census. No network, fallback paths, globbing or
    /// recursive reads. Hash path+content so derived edges change the revision.
    pub(crate) fn load_aux(
        &mut self,
        dir: &cap_std::fs::Dir,
        admitted: &BTreeMap<String, crate::corpus::AuxIdentity>,
    ) -> anyhow::Result<Vec<u8>> {
        use sha2::{Digest, Sha256};
        let wanted = self
            .macros
            .aux_requested()
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let mut budget = 8 * 1024 * 1024usize;
        let mut digest = Sha256::new();
        let mut seen = false;
        for path in wanted.into_iter().take(512) {
            let Some(&identity) = admitted.get(&path) else {
                continue;
            };
            if identity.len() > budget as u64 {
                continue;
            }
            let Some(bytes) = identity.read(dir, std::path::Path::new(&path))? else {
                continue;
            };
            let Some(remaining) = budget.checked_sub(bytes.len()) else {
                break;
            };
            budget = remaining;
            let Ok(s) = std::str::from_utf8(&bytes) else {
                continue;
            };
            if s.contains('\0') {
                continue;
            }
            let mut parser = Parser::new();
            let Some(lang) = cg_kernel::grammar_for("c") else {
                continue;
            };
            parser.set_language(&lang)?;
            let Some(t) = parser.parse(s, None) else {
                continue;
            };
            self.macros.scan(&path, None, s, t.root_node(), None);
            digest.update((path.len() as u64).to_le_bytes());
            digest.update(path.as_bytes());
            digest.update((bytes.len() as u64).to_le_bytes());
            digest.update(bytes);
            seen = true;
        }
        Ok(if seen {
            digest.finalize().to_vec()
        } else {
            vec![]
        })
    }
    pub(crate) fn apply(self, covered: &BTreeSet<&str>) -> BTreeMap<String, Vec<Edge>> {
        let mut links = self.erlang.apply(covered);
        links.extend(self.macros.edges(covered));
        for (path, edges) in self.c_edges {
            if !covered.contains(path.as_str()) {
                links.entry(path).or_default().extend(edges)
            }
        }
        links
    }
}
fn children(n: Node) -> Vec<Node> {
    let mut c = n.walk();
    n.named_children(&mut c).collect()
}
fn field<'a>(n: Node<'a>, f: &str) -> Option<Node<'a>> {
    n.child_by_field_name(f)
}
fn text<'a>(s: &'a str, n: Node) -> &'a str {
    &s[n.byte_range()]
}
fn find<'a>(n: Node<'a>, k: &str) -> Option<Node<'a>> {
    children(n).into_iter().find(|c| c.kind() == k)
}
/// Limit new walkers even when graph bytes are reused from the content cache.
fn traverse<'a>(root: Node<'a>, mut visit: impl FnMut(Node<'a>)) {
    let mut c = root.walk();
    let mut count = 0;
    loop {
        count += 1;
        if count > 1_000_000 || c.depth() > 96 {
            return;
        }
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
fn position(n: Node, source: &str) -> (u32, u32) {
    let p = n.start_position();
    let at = n.start_byte();
    let start = source[..at].rfind('\n').map_or(0, |x| x + 1);
    (
        p.row as u32 + 1,
        source[start..at].encode_utf16().count() as u32,
    )
}
