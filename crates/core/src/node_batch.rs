//! Exact, metadata-only ID lookup. No cache outlives the read transaction.
use crate::ReadView;
use anyhow::{ensure, Result};
use rusqlite::params_from_iter;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchNode {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub file_path: String,
    pub language: String,
    pub start_line: u32,
    pub end_line: u32,
}

impl ReadView<'_> {
    /// At most 4096 requested IDs; 1 MiB of input strings and 2 MiB of raw
    /// projected strings (including map keys), before JSON encoding.
    pub fn nodes_by_ids(&self, repo: &str, ids: &[String]) -> Result<BTreeMap<String, BatchNode>> {
        ensure!(ids.len() <= 4096, "too many requested IDs");
        let mut input = 0usize;
        for id in ids {
            ensure!(!id.is_empty() && id.len() <= 4096, "invalid node ID");
            input += id.len();
        }
        ensure!(input <= 1024 * 1024, "node ID input exceeds budget");
        crate::config_guard::allow_navigation(&self.transaction)?;
        self.snapshot_revision(repo)?;
        let ids: Vec<_> = ids
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut found = BTreeMap::new();
        let mut remaining = 2 * 1024 * 1024;
        let mut decode_budget = 16 * 1024 * 1024;
        for chunk in ids.chunks(256) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            // Bound input to SQLite's JSON extraction as well as result bytes.
            // octet_length(TEXT-column) reads the stored byte length without
            // decoding its contents. Both queries run in the same pinned view.
            let scope = format!(" FROM node n WHERE repo=? AND id IN ({placeholders})");
            let sum = format!("SELECT coalesce(sum(octet_length(data)),0){scope}");
            let params = || params_from_iter(std::iter::once(repo).chain(chunk.iter().copied()));
            let bytes: u64 = self
                .transaction
                .prepare_cached(&sum)?
                .query_row(params(), |r| r.get(0))?;
            ensure!(bytes <= decode_budget, "node batch decode exceeds budget");
            decode_budget -= bytes;
            let sql = format!("SELECT id,name,kind,path,language,start_line,end_line,
              CASE WHEN octet_length(data)>1048576 OR NOT json_valid(data) THEN 0
                   ELSE json_type(data,'$.id')='text' AND json_extract(data,'$.id')=id
                   AND json_type(data,'$.filePath')='text' AND json_extract(data,'$.filePath')=path
                   AND json_type(data,'$.name')='text' AND json_extract(data,'$.name')=name
                   AND json_type(data,'$.kind')='text' AND json_extract(data,'$.kind')=kind
                   AND json_type(data,'$.language')='text' AND json_extract(data,'$.language')=language
                   AND json_type(data,'$.startLine')='integer' AND json_extract(data,'$.startLine')=start_line
                   AND json_type(data,'$.endLine')='integer' AND json_extract(data,'$.endLine')=end_line END,
              EXISTS(SELECT 1 FROM file f WHERE f.repo=n.repo AND f.path=n.path)
              {scope}");
            let mut stmt = self.transaction.prepare_cached(&sql)?;
            let mut rows = stmt.query(params_from_iter(
                std::iter::once(repo).chain(chunk.iter().copied()),
            ))?;
            while let Some(row) = rows.next()? {
                ensure!(
                    row.get::<_, bool>(7)? && row.get::<_, bool>(8)?,
                    "invalid indexed node or file ownership"
                );
                let len = |i| -> Result<usize> { Ok(row.get_ref(i)?.as_str()?.len()) };
                let bytes = 2 * len(0)? + len(1)? + len(2)? + len(3)? + len(4)?;
                ensure!(bytes <= remaining, "node batch output exceeds budget");
                remaining -= bytes;
                let node = BatchNode {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: row.get(2)?,
                    file_path: row.get(3)?,
                    language: row.get(4)?,
                    start_line: row.get(5)?,
                    end_line: row.get(6)?,
                };
                ensure!(
                    node.start_line > 0 && node.start_line <= node.end_line,
                    "invalid node line range"
                );
                found.insert(node.id.clone(), node);
            }
        }
        Ok(found)
    }
}

impl ReadView<'_> {
    /// UTC timestamp of the published revision, at the archive's second precision.
    pub fn published_at_iso(&self, repo: &str) -> Result<String> {
        self.published_at_iso_optional(repo)?
            .ok_or_else(|| anyhow::anyhow!("repository has not been indexed"))
    }
    pub fn published_at_iso_optional(&self, repo: &str) -> Result<Option<String>> {
        if self.unindexed(repo)? {
            return Ok(None);
        }
        Ok(Some(self.transaction.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ',indexed_at,'unixepoch') FROM repo WHERE id=?",
            [repo],
            |r| r.get(0),
        )?))
    }
}
