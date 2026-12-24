//! Shared strict stdin/stdout boundary for explicitly selected local published views.
use anyhow::{ensure, Context, Result};
use cg_core::ReadView;
use serde::de::{value::MapAccessDeserializer, DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    fmt,
    io::{self, Read, Write},
    marker::PhantomData,
    path::Path,
};

pub(super) const REQUEST_BYTES: usize = 2 * 1024 * 1024;

pub(super) fn require_explicit_selection(matches: &clap::ArgMatches, command: &str) -> Result<()> {
    let selected = |id| {
        matches!(
            matches.value_source(id),
            Some(clap::parser::ValueSource::CommandLine | clap::parser::ValueSource::EnvVariable)
        )
    };
    ensure!(
        selected("db") && selected("repo"),
        "{command} requires explicit --db and --repo (or SPANNERCG_DB and SPANNERCG_REPO)"
    );
    Ok(())
}

// Require objects, not serde's alternative sequence representations of structs.
// Deserialize the map directly so duplicate (including escaped) keys survive.
pub(super) fn object<'de, D, T>(d: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Object<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> std::result::Result<T, A::Error> {
            T::deserialize(MapAccessDeserializer::new(map))
        }
    }
    d.deserialize_map(Object(PhantomData))
}

pub(super) fn read<T: DeserializeOwned>(input: impl Read, command: &str) -> Result<T> {
    let mut bytes = Vec::new();
    input
        .take((REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= REQUEST_BYTES,
        "{command} request exceeds 2 MiB"
    );
    let mut decoder = serde_json::Deserializer::from_slice(&bytes);
    let wire = object(&mut decoder)?;
    decoder.end()?;
    Ok(wire)
}

struct ReplyBuffer<'a> {
    bytes: Vec<u8>,
    limit: usize,
    command: &'a str,
}
impl Write for ReplyBuffer<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.len() > self.limit - self.bytes.len() {
            return Err(io::Error::other(format!(
                "encoded {} reply exceeds budget",
                self.command
            )));
        }
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
pub(super) fn encode(value: &impl Serialize, limit: usize, command: &str) -> Result<Vec<u8>> {
    let mut reply = ReplyBuffer {
        bytes: Vec::new(),
        limit,
        command,
    };
    serde_json::to_writer(&mut reply, value)
        .with_context(|| format!("cannot encode a complete bounded {command} reply"))?;
    reply.bytes.push(b'\n');
    Ok(reply.bytes)
}
pub(super) fn valid_identity(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 4096 && !value.chars().any(char::is_control)
}
fn authority_text(value: &str) -> Result<()> {
    ensure!(valid_identity(value), "invalid repository or revision");
    Ok(())
}
fn publication_revision(view: &ReadView<'_>, repo: &str, expected: Option<&str>) -> Result<String> {
    let revision = view.snapshot_revision(repo)?;
    ensure!(!view.unindexed(repo)?, "repository is not published");
    authority_text(&revision)?;
    ensure!(
        expected.is_none_or(|value| value == revision),
        "expected revision does not match the current published view"
    );
    Ok(revision)
}

pub(super) fn run<R>(
    db: &Path,
    repo: &str,
    expected: Option<&str>,
    command: &str,
    read_request: impl FnOnce(&mut dyn Read) -> Result<R>,
    reply: impl FnOnce(&ReadView<'_>, &str, &str, R) -> Result<Vec<u8>>,
) -> Result<()> {
    ensure!(
        db != Path::new(":memory:") && db.is_file(),
        "{command} requires an existing regular archive file"
    );
    authority_text(repo)?;
    if let Some(revision) = expected {
        authority_text(revision)?;
    }
    let request = read_request(&mut io::stdin().lock())?;
    let output = {
        let store = super::archive_access::published(db)?;
        let view = store.read_view()?;
        let revision = publication_revision(&view, repo, expected)?;
        reply(&view, repo, &revision, request)?
    };
    // No bytes reach stdout until the exact held result is fully encoded.
    let mut stdout = io::stdout().lock();
    stdout.write_all(&output)?;
    stdout.flush()?;
    Ok(())
}
