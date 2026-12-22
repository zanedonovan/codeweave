//! Older line-based extractors could turn config VALUE fragments into graph
//! identities. Mixed-repository navigation shares a trust domain; do not emit
//! even a search result count or opaque edge until its legacy keys are rebuilt.
use anyhow::{ensure, Result};
use rusqlite::Connection;
// This identical predicate allows SQLite to use the partial index. An existing
// read-only database without the optional index still gets the same answer.
const LEGACY_KEYS:&str = "kind='constant' AND (lower(language) IN ('yaml','yml','properties') OR lower(path) GLOB '*.yml' OR lower(path) GLOB '*.yaml' OR lower(path) GLOB '*.properties') AND json_extract(data,'$.metadata.configKeyOrigin') IS NOT 'structural-v1'";
pub(crate) fn prepare(db: &Connection) -> Result<()> {
    db.execute_batch(&format!(
        "CREATE INDEX IF NOT EXISTS legacy_config_display ON node(repo) WHERE {LEGACY_KEYS}"
    ))?;
    Ok(())
}
pub(crate) fn allow_navigation(db: &Connection) -> Result<()> {
    let unsafe_keys: bool = db.query_row(
        &format!("SELECT EXISTS(SELECT 1 FROM node WHERE {LEGACY_KEYS})"),
        [],
        |r| r.get(0),
    )?;
    ensure!(!unsafe_keys,"navigation withheld: legacy unverified configuration keys exist in this database; reindex affected repositories with the current writer before serving graph results");
    Ok(())
}
