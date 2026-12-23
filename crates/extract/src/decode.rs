//! Decoder of v2 of the upstream grammar-walker row layout (MIT). Check every
//! row, arena string and endpoint index before exposing a graph.
use super::{identity::Identity, ExtractError};
use cg_core::{Edge, GraphFile, Node, Reference};
use cg_kernel::{
    EmitOut, EDGE_KINDS, EDGE_ROW_SIZE, FUNCTION_REF_CODE, KERNEL_ABI_VERSION, META_SIZE,
    NODE_KINDS, NODE_ROW_SIZE, NONE, REF_ROW_SIZE,
};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
type Result<T> = std::result::Result<T, ExtractError>;
fn bad(s: impl Into<String>) -> ExtractError {
    ExtractError::Contract(s.into())
}
struct Row<'a>(&'a [u8]);
impl Row<'_> {
    fn bytes<const N: usize>(&self, i: usize) -> Result<[u8; N]> {
        self.0
            .get(i..i + N)
            .and_then(|b| b.try_into().ok())
            .ok_or_else(|| bad("truncated row"))
    }
    fn u8(&self, i: usize) -> Result<u8> {
        Ok(self.bytes::<1>(i)?[0])
    }
    fn u16(&self, i: usize) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(i)?))
    }
    fn u32(&self, i: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(i)?))
    }
    fn opt(&self, i: usize) -> Result<Option<u32>> {
        Ok(Some(self.u32(i)?).filter(|v| *v != NONE))
    }
}
struct Arena<'a>(&'a str);
impl Arena<'_> {
    fn text(&self, r: &Row<'_>, at: usize) -> Result<Option<&str>> {
        let Some(start) = r.opt(at)? else {
            return Ok(None);
        };
        let end = start
            .checked_add(r.u32(at + 4)?)
            .ok_or_else(|| bad("arena offset overflow"))?;
        self.0
            .get(start as usize..end as usize)
            .map(Some)
            .ok_or_else(|| bad("invalid string boundary"))
    }
    fn req(&self, r: &Row<'_>, at: usize) -> Result<String> {
        self.text(r, at)?
            .map(str::to_owned)
            .ok_or_else(|| bad("missing required string"))
    }
    fn endpoint(
        &self,
        r: &Row<'_>,
        at: usize,
        fallback: usize,
        ids: &Identity,
        ambiguous: &mut BTreeSet<String>,
    ) -> Result<Option<String>> {
        if let Some(i) = r.opt(at)? {
            return ids
                .row_id(i)
                .map(|s| Some(s.to_owned()))
                .ok_or_else(|| bad("invalid node index"));
        }
        let id = self.req(r, fallback)?;
        if ids.ambiguous(&id) {
            ambiguous.insert(id);
            Ok(None)
        } else {
            Ok(Some(id))
        }
    }
}
fn kind(table: &'static [&'static str], i: u8) -> Result<&'static str> {
    table
        .get(i as usize)
        .copied()
        .ok_or_else(|| bad("invalid kind"))
}
fn value(s: &str) -> Result<Value> {
    serde_json::from_str(s).map_err(|e| bad(e.to_string()))
}
fn rows(raw: &[u8], count: u32, width: usize) -> Result<impl Iterator<Item = Row<'_>>> {
    if (count as usize).checked_mul(width) != Some(raw.len()) {
        return Err(bad("row count/length mismatch"));
    }
    Ok(raw.chunks_exact(width).map(Row))
}
fn node(r: &Row<'_>, a: &Arena<'_>, path: &str, language: &str) -> Result<Node> {
    let mut meta = Map::new();
    let vis = kind(
        &["", "public", "private", "protected", "internal"],
        r.u8(1)?,
    )?;
    if !vis.is_empty() {
        meta.insert("visibility".into(), vis.into());
    }
    let flags = r.u16(2)?;
    for (i, key) in ["isExported", "isAsync", "isStatic", "isAbstract"]
        .iter()
        .enumerate()
    {
        if flags & (1u16 << (i * 2)) != 0 {
            meta.insert((*key).into(), (flags & (2u16 << (i * 2)) != 0).into());
        }
    }
    for (i, key) in [(60, "decorators"), (68, "typeParameters")] {
        if let Some(s) = a.text(r, i)? {
            meta.insert(key.into(), Value::from(s.split('\0').collect::<Vec<_>>()));
        }
    }
    if let Some(s) = a.text(r, 76)? {
        meta.insert("returnType".into(), s.into());
    }
    if let Some(s) = a.text(r, 84)? {
        let Value::Object(extras) = value(s)? else {
            return Err(bad("node extras not an object"));
        };
        meta.extend(extras);
    }
    Ok(Node {
        id: a.req(r, 36)?,
        kind: kind(&NODE_KINDS, r.u8(0)?)?.into(),
        name: a.req(r, 20)?,
        qualified_name: a.req(r, 28)?,
        file_path: path.into(),
        language: language.into(),
        start_line: r.u32(4)?,
        end_line: r.u32(8)?,
        start_column: r.u32(12)?,
        end_column: r.u32(16)?,
        docstring: a.text(r, 44)?.map(str::to_owned),
        signature: a.text(r, 52)?.map(str::to_owned),
        metadata: meta.into(),
        ..Default::default()
    })
}
pub fn decode(raw: EmitOut, path: &str, lang: &str, canonical: bool) -> Result<GraphFile> {
    let m = Row(&raw.meta);
    if raw.meta.len() != META_SIZE || m.u8(0)? != KERNEL_ABI_VERSION {
        return Err(bad("incompatible ABI"));
    }
    if m.u32(16)? as usize != raw.arena.len() {
        return Err(bad("arena length mismatch"));
    }
    let a = Arena(std::str::from_utf8(&raw.arena).map_err(|_| bad("invalid UTF-8 arena"))?);
    let nodes = rows(&raw.nodes, m.u32(4)?, NODE_ROW_SIZE)?
        .map(|r| node(&r, &a, path, lang))
        .collect::<Result<Vec<_>>>()?;
    let ids = Identity::from_rows(nodes, canonical);
    let mut skipped = BTreeSet::new();
    let mut edges = Vec::new();
    let mut references = Vec::new();
    let mut known_edges = BTreeSet::new();
    let mut known_refs = BTreeSet::new();
    for r in rows(&raw.edges, m.u32(8)?, EDGE_ROW_SIZE)? {
        let Some(source) = a.endpoint(&r, 0, 28, &ids, &mut skipped)? else {
            continue;
        };
        let Some(target) = a.endpoint(&r, 4, 36, &ids, &mut skipped)? else {
            continue;
        };
        let e = Edge {
            source,
            target,
            kind: kind(&EDGE_KINDS, r.u8(8)?)?.into(),
            line: r.opt(12)?,
            column: r.opt(16)?,
            provenance: kind(
                &["tree-sitter", "tree-sitter", "scip", "heuristic"],
                r.u8(9)?,
            )?
            .into(),
            metadata: a
                .text(&r, 20)?
                .map(value)
                .transpose()?
                .unwrap_or(Value::Null),
        };
        if !canonical
            || known_edges.insert(serde_json::to_string(&e).map_err(|e| bad(e.to_string()))?)
        {
            edges.push(e);
        }
    }
    for r in rows(&raw.refs, m.u32(12)?, REF_ROW_SIZE)? {
        let Some(from_node_id) = a.endpoint(&r, 0, 32, &ids, &mut skipped)? else {
            continue;
        };
        let k = r.u8(4)?;
        let v = Reference {
            from_node_id,
            reference_name: a.req(&r, 16)?,
            // ABI v2 carries no arbitrary path string here: bit 0 selects only
            // this extraction's own path. Leave ordinary references unmarked.
            source_file_path: (r.u8(5)? & 1 != 0).then(|| path.to_owned()),
            reference_kind: if k == FUNCTION_REF_CODE {
                "function_ref"
            } else {
                kind(&EDGE_KINDS, k)?
            }
            .into(),
            line: r.u32(8)?,
            column: r.u32(12)?,
            candidates: a
                .text(&r, 24)?
                .map(|s| s.split('\0').map(str::to_owned).collect())
                .unwrap_or_default(),
            ..Default::default()
        };
        if !canonical
            || known_refs.insert(serde_json::to_string(&v).map_err(|e| bad(e.to_string()))?)
        {
            references.push(v);
        }
    }
    let mut diagnostics: Vec<String> = match a.text(&m, 20)? {
        None => vec![],
        Some(s) => serde_json::from_str::<Vec<Value>>(s)
            .map_err(|e| bad(e.to_string()))?
            .into_iter()
            .map(|v| v.to_string())
            .collect(),
    };
    diagnostics.extend(
        skipped
            .into_iter()
            .map(|id| format!("skipped ambiguous text-only endpoint: {id}")),
    );
    let nodes = ids.nodes;
    Ok(GraphFile {
        path: path.into(),
        language: lang.into(),
        nodes,
        edges,
        references,
        diagnostics,
        ..Default::default()
    })
}

#[cfg(test)]
#[path = "../tests/support/decode_contract.rs"]
mod contract_tests;
