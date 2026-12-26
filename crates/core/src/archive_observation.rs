//! Single-file source evidence and streaming symbol IDs from an already pinned read transaction.
use crate::{config_guard, display_source_allowed, ReadView, Store};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, DatabaseName, OptionalExtension};
use sha2::{Digest, Sha256};
use std::ops::ControlFlow;

pub const MAX_OBSERVED_SOURCE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug)]
pub enum IndexedSource {
    NotIndexed,
    Withheld,
    Available {
        sha256: String,
        retained: Option<String>,
    },
}

/// A stop requested by the caller is not evidence that the remaining scan is empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScanEnd {
    Complete,
    Limit,
    Stopped,
}

/// Indexed file identity for a bounded explicit local reader. Never loads retained text.
pub(crate) enum CheckoutDigest {
    NotIndexed,
    Withheld,
    Available(String),
}
pub(crate) fn checkout_digest(
    db: &rusqlite::Connection,
    repo: &str,
    path: &str,
) -> Result<CheckoutDigest> {
    validate_source_path(path)?;
    let Some((lang, facts)) = db.query_row(
        "SELECT CASE WHEN octet_length(language)<=128 THEN language END,octet_length(data) FROM file WHERE repo=? AND path=?",
        [repo,path], |r| Ok((r.get::<_,Option<String>>(0)?,r.get::<_,u64>(1)?))).optional()? else {
        return Ok(CheckoutDigest::NotIndexed)
    };
    let lang = lang.context("invalid indexed language")?;
    if !display_source_allowed(path, &lang) {
        return Ok(CheckoutDigest::Withheld);
    }
    ensure!(facts <= 16 * 1024 * 1024, "indexed source evidence exceeds read budget");
    let hash: Option<String> = db.query_row(
        "SELECT CASE WHEN json_valid(data) THEN CASE WHEN json_extract(data,'$.path')=path AND json_extract(data,'$.language')=language
         AND json_type(data,'$.contentHash')='text' AND length(json_extract(data,'$.contentHash'))=64
         THEN json_extract(data,'$.contentHash') END END FROM file WHERE repo=? AND path=?",
        [repo,path], |r| r.get(0))?;
    let hash = hash.context("invalid indexed file identity")?;
    validate_content_hash(&hash)?;
    Ok(CheckoutDigest::Available(hash))
}

fn validate_source_path(path: &str) -> Result<()> {
    ensure!(
        !path.is_empty()
            && path.len() <= 4096
            && !path.contains('\\')
            && !path.chars().any(char::is_control)
            && !path.split('/').any(|p| matches!(p, "" | "." | ".."))
            && !(path.as_bytes().get(1) == Some(&b':')
                && path.as_bytes()[0].is_ascii_alphabetic()),
        "expected one canonical relative file name"
    );
    Ok(())
}
fn validate_content_hash(hash: &str) -> Result<()> {
    ensure!(
        hash.len() == 64
            && hash.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
        "invalid indexed content hash"
    );
    Ok(())
}

impl ReadView<'_> {
    /// One exact relative name. Never consults a filesystem, decodes all graph nodes,
    /// or returns retained text whose digest disagrees with the indexed content.
    pub fn indexed_source(&self, repo: &str, path: &str) -> Result<IndexedSource> {
        validate_source_path(path)?;
        config_guard::allow_navigation(&self.transaction)?;
        self.snapshot_revision(repo)?;
        let Some((lang, facts, size)) = self.transaction.query_row(
            "SELECT CASE WHEN octet_length(language)<=128 THEN language END,octet_length(data),octet_length(source) FROM file WHERE repo=? AND path=?",
            [repo,path], |r| Ok((r.get::<_,Option<String>>(0)?,r.get::<_,u64>(1)?,r.get::<_,Option<u64>>(2)?))).optional()? else {
            return Ok(IndexedSource::NotIndexed)
        };
        let lang = lang.context("invalid indexed language")?;
        if !display_source_allowed(path, &lang) {
            return Ok(IndexedSource::Withheld);
        }
        ensure!(
            facts <= 16 * 1024 * 1024 && size.unwrap_or(0) <= MAX_OBSERVED_SOURCE_BYTES as u64,
            "indexed source evidence exceeds read budget"
        );
        let (hash, text) = self.transaction.query_row(
            "SELECT CASE WHEN json_valid(data) THEN CASE WHEN json_extract(data,'$.path')=path AND json_extract(data,'$.language')=language
             AND json_type(data,'$.contentHash')='text' AND length(json_extract(data,'$.contentHash'))=64
             THEN json_extract(data,'$.contentHash') END END, source FROM file WHERE repo=? AND path=?",
            [repo,path], |r| Ok((r.get::<_,Option<String>>(0)?,r.get::<_,Option<String>>(1)?)))?;
        let hash = hash.context("invalid indexed file identity")?;
        validate_content_hash(&hash)?;
        if let Some(text) = &text {
            ensure!(
                format!("{:x}", Sha256::digest(text.as_bytes())) == hash,
                "retained source differs from its indexed digest"
            );
        }
        Ok(IndexedSource::Available {
            sha256: hash,
            retained: text,
        })
    }

    /// Calls `visit` for one ordered exact ID at a time (max 4 KiB per ID,
    /// 100,000 per scan). No giant node/metadata array and no partial-as-complete result.
    pub fn visit_node_ids_by_kind(
        &self,
        repo: &str,
        kind: &str,
        limit: usize,
        mut visit: impl FnMut(&str) -> Result<ControlFlow<()>>,
    ) -> Result<ScanEnd> {
        ensure!(
            !kind.is_empty() && kind.len() <= 128 && !kind.chars().any(char::is_control),
            "invalid node kind"
        );
        ensure!((1..=100_000).contains(&limit), "invalid scan limit");
        config_guard::allow_navigation(&self.transaction)?;
        self.snapshot_revision(repo)?;
        // The UNIQUE(repo,id) index supplies this prefix/order without assembling node bodies.
        let mut stmt=self.transaction.prepare_cached("SELECT CASE WHEN octet_length(id) BETWEEN 1 AND 4096 THEN id END FROM node WHERE repo=? AND kind=? ORDER BY id LIMIT ?")?;
        let mut rows = stmt.query(params![repo, kind, limit as i64 + 1])?;
        let mut seen = 0;
        while let Some(row) = rows.next()? {
            if seen == limit {
                return Ok(ScanEnd::Limit);
            }
            let id = row
                .get_ref(0)?
                .as_str()
                .context("invalid indexed node ID")?;
            if visit(id)?.is_break() {
                return Ok(ScanEnd::Stopped);
            }
            seen += 1;
        }
        Ok(ScanEnd::Complete)
    }
}

impl Store {
    /// Let SQLite choose bounded planner-statistic maintenance. No checkpoint,
    /// graph rebuild, scope deletion, or raw SQL surface.
    pub fn optimize_planner(&mut self) -> Result<()> {
        ensure!(
            !self.db.is_readonly(DatabaseName::Main)?,
            "optimization requires a writer"
        );
        self.db.execute_batch("PRAGMA optimize")?;
        Ok(())
    }
}
