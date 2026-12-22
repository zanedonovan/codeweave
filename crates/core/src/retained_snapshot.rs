//! Scope and preflight a source-bearing snapshot before loading its rows.
use crate::{store::decode, GraphFile, Snapshot, Store};
use anyhow::{ensure, Result};
use rusqlite::{params, OptionalExtension};

const MAX_LANGUAGES: usize = 32;
const MAX_ROWS: i64 = 100_000;

impl Store {
    /// Read only the requested repo/languages. `source_limit` limits each retained
    /// source; `total_limit` independently bounds aggregate source and graph-JSON
    /// bytes. Missing repository is distinct from an empty matching selection.
    /// No source is synthesized. The census and materialization use one transaction.
    pub fn retained_snapshot_for_languages(
        &self,
        repo: &str,
        languages: &[&str],
        source_limit: usize,
        total_limit: usize,
    ) -> Result<Option<Snapshot>> {
        ensure!(
            !languages.is_empty()
                && languages.len() <= MAX_LANGUAGES
                && languages.iter().all(|l| !l.is_empty()
                    && l.len() <= 32
                    && l.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))),
            "invalid retained-source language selection"
        );
        let labels = serde_json::to_string(languages)?;
        let tx = self.db.unchecked_transaction()?;
        let Some(revision) = tx
            .query_row("SELECT revision FROM repo WHERE id=?1", [repo], |r| {
                r.get(0)
            })
            .optional()?
        else {
            return Ok(None);
        };
        let (count,retained,largest,total,graph_bytes):(i64,i64,i64,i64,i64)=tx.query_row(
            "SELECT count(*),count(source),coalesce(max(length(CAST(source AS BLOB))),0),
                coalesce(sum(length(CAST(source AS BLOB))),0),coalesce(sum(length(CAST(data AS BLOB))),0)
             FROM file WHERE repo=?1 AND language IN (SELECT value FROM json_each(?2))",
            params![repo,labels],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        ensure!(
            count == retained,
            "one or more selected sources were not retained"
        );
        ensure!(
            count <= MAX_ROWS
                && usize::try_from(largest)? <= source_limit
                && usize::try_from(total)? <= total_limit
                && usize::try_from(graph_bytes)? <= total_limit,
            "retained source or graph data exceeds read budget"
        );
        let mut st=tx.prepare("SELECT path,language,data,source FROM file WHERE repo=?1 AND language IN (SELECT value FROM json_each(?2)) ORDER BY ord")?;
        let mut rows = st.query(params![repo, labels])?;
        let mut files = Vec::with_capacity(usize::try_from(count)?);
        while let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            let language: String = row.get(1)?;
            let mut f: GraphFile = decode(row.get(2)?)?;
            ensure!(
                f.path == path && f.language == language,
                "stored graph row disagrees with selection"
            );
            f.source = Some(row.get(3)?);
            files.push(f);
        }
        Ok(Some(Snapshot {
            repo: repo.into(),
            revision,
            files,
        }))
    }
}
