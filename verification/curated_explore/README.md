# Curated explore output acceptance

From the repository root, use a locked native build and the clean, built upstream checkout at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`:

```sh
python3 verification/curated_explore/original.py "$UPSTREAM" "$CLI" raw.json
python3 verification/curated_explore/public.py "$CLI" public.json \
  --previous "$PREVIOUS_66_CLI" --adaptive "$RANKED_CASE/adaptive"
python3 verification/curated_explore/mutate.py "$PRODUCT_COMMIT" target/debug mutations.json
```

The optional adaptive path is the ten-file source fixture emitted by [the ranked-context producer](../ranked_context/original.py). Each input's SHA256 must match the pinned original fixture. The previous binary option creates a real historical archive, checks the unqualified read, then compares a changed-and-republished archive with a fresh index. Without those options the runner records only the smaller set of checks it actually executed. In CI, retain externally supplied `LLVM_PROFILE_FILE` for current subjects only.

* **Raw assertions:** 19/19 original, 57 executed expectations. Ten JavaScript response-budget helpers do not have a Rust ABI with equivalent units or presentation policy; their native rows are null. The other nine unmodified source bodies run against a real indexed database and negotiated native MCP stdio, once with default and once with explicit source retention. Four pass per native lane (13 assertions reached in each), on both .66 and the working candidate. They are **not the same four**: the no-source default stays below the upstream cap on that fixture; only the retained lane shows a matching method body. Negative checks about missing Markdown headings do not certify equivalent rendering. Missing heading, raw newline regex vs JSON escaping, and “Found …” summary syntax are retained failures. The typed dispatch edge is tested independently; no Markdown or upstream result is substituted for it. In #195 only the expected numerical bound uses the original JS policy.
* **Public evidence:** [before](public-prior.json), [after](public-observed.json). Compact CLI and the actual official `rmcp` HTTP client bridge/server select the same SQLite revision. With 149 / 150 / 499 / 500 published files, an overlapping class and 34 methods used 6,958 / 10,720 / 10,720 / 10,720 bytes from the same file before, then 4,799 / 6,397 / 6,397 / 8,000 UTF-8 bytes (allowances 4,800 / 6,400 / 6,400 / 8,000). Counts equal what is in the returned nodes even when only three of six previously sourced files still carry bodies after adaptive presentation. Wrong imports, direct calls, duplicate names, protected values, stale checkout and a removed dispatch site are negative controls. These are source-display bytes, not a token or cost benchmark.
* **Scope:** local, synthetic project fixtures, no hosted rollout. Public pre-freeze measurements are not a replacement for the independent combined-product replay or full-suite parity. Separate Rust store test `same_named_files_in_two_repositories_have_independent_display_allowances` exercises two repositories with the **same path**, reachable through a real exact SCIP reference. `fit_drops_optional_groups_and_lower_body_only_when_over_budget` checks recounting after optional metadata and source are removed.

Both Python producers hash their real binary, inputs or selectors, and adapter sources. Neither mutates a user checkout, project profile or running server.

Reviewed production slice: `436d9c8`. [The four isolated mutations](mutations-observed.json) collapsed distinct repo/path identities, counted empty/withheld source, omitted the final fit recount, or tagged an unrelated heuristic publisher. Each compiled and failed its specific test after the unmodified five tests passed. The larger working check ran 30/30 core unit tests and 9/9 explore integration tests.
