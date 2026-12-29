# Explicit local affected custom-filter compatibility

The pinned SpannerCG option (0be8aa41994daa80a3f2262bed4c6ff12dc4494b, src/bin/codegraph.ts:3417) documents the filter e2e/*.spec.ts. The actual original matcher at lines 3476–3489 applies an unanchored regex: one star excludes slashes, double star spans at least one character, literal punctuation is escaped, and question mark remains a regex quantifier.

Codeweave selects this bounded ordinary compatibility matcher only for explicit affected -p <bound-root>. Native/archive/API glob matching, default test names, BFS, checkout guards, revision envelope and source authority are unchanged. The original sometimes matches embedded directory substrings and partial filename endings; these are filter results, not proof of test classification. Invalid repeated quantifiers and astral-literal quantification are refused; arbitrary JavaScript regex-engine parity is not promised.

## Actual paired results

[actual-pair.json](actual-pair.json) records 58 completed CLI invocations, including 12 identical-filter pairs between the pinned original and the compiled candidate, on byte-identical authored sources (10 reachable consumers, one indexed but unreachable orphan, and a source). Every explicit local result array equals the original. Every new native count equals the actual earlier main201 native count; the focused Rust suite checks exact native arrays and library query equivalence for the selected patterns. The original's two substring/suffix near-matches remain visible only under the explicit compatibility profile, while a deeper subdirectory is excluded by a single star.

| Filter | Original | main201 local (historical) | Candidate local | Candidate native |
|---|---:|---:|---:|---:|
| omitted | 10 | 10 | 10 | 10 |
| explicit empty | 10 | 0 | 10 | 0 |
| e2e/*.spec.ts | 7 | 1 | 7 | 1 |
| cart.spec.ts | 3 | 0 | 3 | 0 |
| e2e/root.spec.ts | 1 | 1 | 1 | 1 |
| packages/web/unit/cart.spec.ts | 1 | 1 | 1 | 1 |
| **/e2e/*.spec.ts | 5 | 6 | 5 | 6 |
| e2e/x?.spec.ts | 1 | 0 | 1 | 0 |
| e2e/a+b.spec.ts | 1 | 0 | 1 | 0 |
| missingDir/*.spec.ts | 0 | 0 | 0 | 0 |
| e2e/ | 9 | 0 | 9 | 0 |
| *.spec.ts | 9 | 8 | 9 | 8 |

All traversed ten dependents. Matching indexed orphan was absent unless explicitly supplied as a changed identifier. Actual stdin/quiet output, seven invalid-filter refusals, three foreign-scope refusals and deleted-identifier snapshot stability pass. The separate transitive CLI test proves depth two reaches the matching test, that traversal stops there at greater depth, and that the downstream test exists and is discoverable when the intermediate test does not match.

The earlier 36 original/main201 observations were real but the old executor reset and its raw receipt and frozen main201 binary were lost. Prior main201 counts are labeled historical, not claimed as a fresh artifact-bound baseline. The new original and candidate binaries, fixture hashes and result arrays are recorded in the fresh receipt. The candidate artifact SHA-256 is d4424257477921e2ef332949ffe1b93d5afdb0b3d9d0efcc90888ef887eeca0f.

## Focused tests and mutation

[test-receipt.json](test-receipt.json) records the focused checkout_profile suite (14/14), a compiled mutation that routes the local affected query back through the default native matcher, and the actual failure at the nested depth assertion (left empty, expected packages/web/e2e/flow.spec.ts). A first restore retained the old mtime and Cargo reused the mutant executable; that failed run is explicitly not counted. A forced fresh source timestamp rebuilt the restored CLI, all 14 tests passed, and the binary was byte-identical to the frozen pre-mutation candidate. Independent final read-only code/evidence review approved. Strict OpenSpec validation passed 333/333. No new graph derivation, database schema, hosted CI, complete parity or global coverage measure is claimed.

## Reproduce

Run the focused suite and build the candidate on the selected platform. Supply a freshly built original dist at the pinned upstream commit, and optionally a frozen true main201 binary for a fresh three-way comparison.

    cargo test --locked -p spannercg --test checkout_profile
    python3 verification/local_affected_filter/replay.py /path/to/upstream /path/to/main201/codeweave /path/to/candidate/codeweave

If the historical main201 binary is unavailable, obtain a real original/candidate pair and separately labeled historical counts with:

    python3 verification/local_affected_filter/replay.py /path/to/upstream --historical-baseline /path/to/candidate/codeweave

The replay never substitutes fabricated baseline output for a current CLI or treats counts as complete original API parity.
