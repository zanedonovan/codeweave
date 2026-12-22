//! Reproduce with: cargo run --release --locked -p cg-core --example bench_text
//! Synthetic ASCII lookup, not a coding-agent/token benchmark.
use anyhow::{ensure, Result};
use cg_core::{GraphFile, Snapshot, Store};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::time::Instant;

fn main() -> Result<()> {
    const FILES: usize = 256;
    const LINES: usize = 96;
    const ROUNDS: usize = 21;
    const TERM: &str = "needle::RENDER_42";
    let mut files = Vec::new();
    let mut bytes = 0;
    for f in 0..FILES {
        let mut body = String::new();
        for l in 0..LINES {
            writeln!(
                &mut body,
                "fn call_{f:04}_{l:03}() {{ service_{f:04}(input_{l:03}); }}"
            )?;
            if (f, l) == (219, 70) {
                body.push_str("dispatch(NeEdLe::render_42);\n")
            }
        }
        bytes += body.len();
        files.push(GraphFile {
            path: format!("src/mod_{f:04}.rs"),
            language: "rust".into(),
            source: Some(body),
            ..Default::default()
        })
    }
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("bench.sqlite");
    let mut w = Store::open(&path)?;
    let begin = Instant::now();
    w.replace(&Snapshot {
        repo: "fixture".into(),
        revision: "one".into(),
        files,
    })?;
    let publish_ms = begin.elapsed().as_millis();
    drop(w);
    let r = Store::open_read_only(&path)?;
    let conn = Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let indexed =
        || -> Result<Value> { r.query(Some("fixture"), "text_search", &json!({"query":TERM})) };
    let scan = || -> Result<Vec<(String, usize)>> {
        let mut q =
            conn.prepare_cached("SELECT path,source FROM file WHERE repo='fixture' ORDER BY path")?;
        let mut rows = q.query([])?;
        let needle = TERM.to_ascii_lowercase();
        let mut hits = vec![];
        while let Some(row) = rows.next()? {
            let p = row.get_ref(0)?.as_str()?;
            let s = row.get_ref(1)?.as_str()?;
            for (i, line) in s.lines().enumerate() {
                if line.to_ascii_lowercase().contains(&needle) {
                    hits.push((p.to_string(), i + 1));
                }
            }
        }
        Ok(hits)
    };
    let check = || -> Result<()> {
        let expected = scan()?;
        let actual = indexed()?;
        ensure!(expected.len() == 1 && actual["matches"].as_array().is_some_and(|m| m.len() == 1));
        ensure!(
            actual["matches"][0]["file"] == expected[0].0
                && actual["matches"][0]["line"] == expected[0].1
        );
        Ok(())
    };
    check()?;
    let mut idx = Vec::new();
    let mut seq = Vec::new();
    for i in 0..ROUNDS {
        let mut one = || -> Result<()> {
            let t = Instant::now();
            std::hint::black_box(indexed()?);
            idx.push(t.elapsed().as_micros());
            Ok(())
        };
        let mut two = || -> Result<()> {
            let t = Instant::now();
            std::hint::black_box(scan()?);
            seq.push(t.elapsed().as_micros());
            Ok(())
        };
        if i % 2 == 0 {
            one()?;
            two()?
        } else {
            two()?;
            one()?
        }
    }
    check()?;
    idx.sort();
    seq.sort();
    let stats = indexed()?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"fixture":"synthetic ASCII, rare literal, local warm SQLite; not a token, recall, or enterprise-scale benchmark","profile":if cfg!(debug_assertions){"debug"}else{"release"},"architecture":std::env::consts::ARCH,"os":std::env::consts::OS,"files":FILES,"sourceLines":FILES*LINES+1,"sourceBytes":bytes,"snapshotDatabaseBytes":std::fs::metadata(path)?.len(),"publishMillis":publish_ms,"warmAlternatingRounds":ROUNDS,"medianFtsVerifiedMicros":idx[ROUNDS/2],"medianSequentialCaseInsensitiveLineScanMicros":seq[ROUNDS/2],"verifiedCandidateFiles":stats["verifiedCandidateFiles"],"verifiedSourceBytes":stats["verifiedSourceBytes"],"returnedLines":stats["matches"].as_array().map(Vec::len),"sameResult":true})
        )?
    );
    Ok(())
}
