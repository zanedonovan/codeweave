# Public-repository acceptance

Use the original and Rust CLIs on identical *real* files, not a reconstruction of a few functions. Input: [Codeweave f8a0bbf](https://github.com/zanedonovan/codeweave/tree/f8a0bbff584dd5c055d02b44dff6852efa7d3f27). The two databases and writable worktrees are separate. No input project build is executed. All 1,055 tracked regular files are supplied; supported-file census is determined by each indexer. A second run uses every tracked file under `crates/core/` at the same paths. Each input has a path→size+content digest and immutable Git tree ID.

```sh
python3 verification/quality/public_graph.py /path/to/built-reference . /path/to/codeweave \
  /tmp/fresh-graph-run --out /tmp/graph.json --strict
python3 verification/quality/public_sync.py --upstream /path/to/built-reference --source . \
  --binary /path/to/codeweave --out /tmp/sync.json
```

[Baseline observation](f8a0bbf.json). Both CLIs indexed both corpora; search finds `looks_generated`, explore returns its definition, and callees finds `Store::init → source_text::migrate`. Their graphs are not interchangeable. On the full tree they share 8,023 natural declaration spans; exact cross-file call sites match 368 out of the original's 6,619. That is **overlap, not recall**: e.g. the original connects string replacement in `affected.rs` to an unrelated `Store::replace`. Rust correctly declines. Conversely Rust misses the real imported `graph::walk` invocation in `query.rs`, and does not report `graph_store.rs` as affected by changing `store.rs` on the isolated core subtree. The strict gate deliberately fails. `--strict` accepts none of these implementation bugs as waivers. The source-sync/MCP probe checks a different contract: edited source, successful incremental invalidation and equality with a fresh index **within each engine**.

[Exact witnesses for the 81 original literal projects](f8a0bbf-scenarios.json) identify regressions even when net counts do not change. Generate another set with `python3 verification/quality/scenario_witnesses.py --out /tmp/new.json collect /path/to/reference /path/to/codeweave`, then `python3 verification/quality/scenario_witnesses.py --out /tmp/delta.json compare verification/quality/public-repo/f8a0bbf-scenarios.json /tmp/new.json`. Overlapping domains must not be added as distinct links. A matched reference witness can itself be unsupported by source; never convert this to an accuracy score.
