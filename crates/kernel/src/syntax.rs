// MIT. Shared facts emitter and bounds for native visitors.
use crate::{buffers::*, ids, langs, limits, textutil};
use std::collections::VecDeque;
use tree_sitter::{Node, Parser, Tree};
pub(crate) fn parse_tree(source: &str, language: &str) -> Result<Tree, String> {
    let grammar = langs::grammar_for(language).ok_or("unsupported grammar")?;
    let mut parser = Parser::new();
    parser.set_language(&grammar).map_err(|e| e.to_string())?;
    let tree = parser
        .parse(source, None)
        .ok_or("parser returned null tree")?;
    limits::validate_tree(&tree)?;
    Ok(tree)
}
pub(crate) struct Context<'a> {
    pub(crate) source: &'a str,
    pub(crate) path: &'a str,
    starts: Vec<usize>,
    pub(crate) stack: Vec<(u32, String)>,
    arena: Arena,
    tables: Tables,
}
#[derive(Default)]
pub(crate) struct Attributes<'a> {
    pub(crate) visibility: u8,
    pub(crate) static_: Option<bool>,
    pub(crate) abstract_: Option<bool>,
    pub(crate) async_: Option<bool>,
    pub(crate) return_type: Option<&'a str>,
    pub(crate) qualified: Option<&'a str>,
    pub(crate) signature: Option<&'a str>,
    pub(crate) exported: Option<bool>,
    pub(crate) docstring: Option<&'a str>,
}
impl<'a> Context<'a> {
    pub(crate) fn new(path: &'a str, source: &'a str) -> Self {
        let starts = textutil::line_starts(source);
        let mut ctx = Self {
            source,
            path,
            starts,
            stack: Vec::new(),
            arena: Arena::default(),
            tables: Tables::default(),
        };
        let (name, qualified_name, id) = (
            ctx.arena
                .put(path.rsplit(['/', '\\']).next().unwrap_or(path)),
            ctx.arena.put(path),
            ctx.arena.put(&ids::file_node_id(path)),
        );
        let mut flags = BoolFlags::default();
        flags.set(FLAG_IS_EXPORTED, false);
        ctx.tables.push_node(&NodeRow {
            kind: node_kind_index("file").unwrap(),
            visibility: 0,
            flags,
            start_line: 1,
            end_line: ctx.starts.len() as u32,
            start_column: 0,
            end_column: 0,
            name,
            qualified_name,
            id,
            docstring: NONE_STR,
            signature: NONE_STR,
            decorators: NONE_STR,
            type_parameters: NONE_STR,
            return_type: NONE_STR,
            extra_json: NONE_STR,
        });
        ctx
    }
    pub(crate) fn text(&self, n: Node) -> &'a str {
        &self.source[n.byte_range()]
    }
    pub(crate) fn top(&self) -> u32 {
        self.stack.last().map(|(r, _)| *r).unwrap_or(0)
    }
    pub(crate) fn position(&self, n: Node) -> (u32, u32) {
        (
            n.start_position().row as u32 + 1,
            textutil::col16(
                self.source,
                &self.starts,
                n.start_position().row,
                n.start_byte(),
            ),
        )
    }
    pub(crate) fn emit(&mut self, kind: &str, name: &str, n: Node, attrs: Attributes) -> u32 {
        let (start_line, start_column) = self.position(n);
        let parent = self.top();
        let mut flags = BoolFlags::default();
        if let Some(exported) = attrs.exported {
            flags.set(FLAG_IS_EXPORTED, exported)
        }
        for (flag, val) in [
            (FLAG_IS_STATIC, attrs.static_),
            (FLAG_IS_ABSTRACT, attrs.abstract_),
            (FLAG_IS_ASYNC, attrs.async_),
        ] {
            if let Some(v) = val {
                flags.set(flag, v);
            }
        }
        let qualified = match attrs.qualified {
            Some(q) => q.into(),
            None => self
                .stack
                .iter()
                .map(|(_, s)| s.as_str())
                .chain(std::iter::once(name))
                .collect::<Vec<_>>()
                .join("::"),
        };
        let row = self.tables.push_node(&NodeRow {
            kind: node_kind_index(kind).unwrap(),
            visibility: attrs.visibility,
            flags,
            start_line,
            end_line: n.end_position().row as u32 + 1,
            start_column,
            end_column: textutil::col16(
                self.source,
                &self.starts,
                n.end_position().row,
                n.end_byte(),
            ),
            name: self.arena.put(name),
            qualified_name: self.arena.put(&qualified),
            id: self
                .arena
                .put(&ids::node_id(self.path, kind, name, start_line)),
            docstring: self.arena.put_opt(attrs.docstring),
            signature: self.arena.put_opt(attrs.signature),
            decorators: NONE_STR,
            type_parameters: NONE_STR,
            return_type: self.arena.put_opt(attrs.return_type),
            extra_json: NONE_STR,
        });
        self.tables.push_edge(&EdgeRow {
            source_idx: parent,
            target_idx: row,
            kind: edge_kind_index("contains").unwrap(),
            provenance: 0,
            line: NONE,
            column: NONE,
            metadata_json: NONE_STR,
            source_id_str: NONE_STR,
            target_id_str: NONE_STR,
        });
        row
    }
    pub(crate) fn reference(&mut self, from: u32, kind: &str, name: &str, n: Node) {
        let (line, column) = self.position(n);
        self.tables.push_ref(&RefRow {
            from_idx: from,
            kind: if kind == "function_ref" {
                FUNCTION_REF_CODE
            } else {
                edge_kind_index(kind).unwrap()
            },
            line,
            column,
            reference_name: self.arena.put(name),
            candidates: NONE_STR,
            from_id_str: NONE_STR,
        });
    }
    pub(crate) fn extend_end_line(&mut self, row: u32, end: u32) {
        let start = row as usize * NODE_ROW_SIZE + 8;
        self.tables.nodes[start..start + 4].copy_from_slice(&end.to_le_bytes());
    }
    pub(crate) fn finish(self) -> EmitOut {
        let meta = build_meta(&self.tables, self.arena.len(), NONE_STR, 0.0);
        EmitOut {
            meta,
            nodes: self.tables.nodes,
            edges: self.tables.edges,
            refs: self.tables.refs,
            arena: self.arena.into_vec(),
        }
    }
}
pub(crate) fn children(n: Node) -> Vec<Node> {
    let mut c = n.walk();
    n.named_children(&mut c).collect()
}
pub(crate) fn child_kind<'t>(n: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = n.walk();
    let result = n.named_children(&mut cursor).find(|c| c.kind() == kind);
    result
}
pub(crate) fn bfs(n: Node, mut visit: impl FnMut(Node) -> bool) {
    let mut q = VecDeque::from([n]);
    while let Some(n) = q.pop_front() {
        if visit(n) {
            q.extend(children(n))
        }
    }
}
