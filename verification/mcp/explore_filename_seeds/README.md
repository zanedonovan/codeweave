# Explore literal filename seed qualification

Base: Codeweave `af9192163a45db5e053fffd18b7cbf944aaeac83`. Original: SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Tested native Linux candidate SHA256: `fa710c8eef65c49195713ffa1d33782061340a228a54dfcb4c4cc45117e90de3`. These are scoped tests of ordinary Explore, not overall parity.

For the disconnected `widget.ts` fixture, the original and corrected native output contain only that file; the previous native result included the unrelated checkout and payment files. When exploring `checkout.test.ts`, retain the actual test/checkout/payment files, not the unrelated widget. For `payment.ts`, the native graph's connected checkout remains eligible. The duplicate corpus preserves repeated basenames, meaningful widgetAdapter, an actual declaration named `ts`, explicit path priority, and graph callers. An extension token in a file path alone is not declaration evidence. Structured, nonliteral, missing/foreign paths, general search, task-context, and repo/source authority remain outside the change.

## Reproduce

Use the already-built original at the pinned revision and an already-built native CLI. Each script uses fresh temporary indexes with only authored synthetic source and does not compile software or use a remote graph service.

```sh
git -C /path/to/SpannerCG rev-parse HEAD
python3 verification/mcp/explore_filename_seeds/replay.py /path/to/SpannerCG/dist/bin/codegraph.js /path/to/codeweave isolated
python3 verification/mcp/explore_filename_seeds/replay.py /path/to/SpannerCG/dist/bin/codegraph.js /path/to/codeweave duplicates
python3 verification/mcp/explore_filename_seeds/check_contract.py <isolated-receipt-dir> <duplicates-receipt-dir>
python3 verification/mcp/explore_filename_seeds/scope_controls.py /path/to/codeweave /path/to/SpannerCG/dist/bin/codegraph.js scope-receipt.json
cargo test --locked -p cg-core --test explore_budget
```

[observed.json](observed.json) records the current actual original/candidate ordered file-group projections and raw response hashes. The native/Markdown/JSON probes executed 18 paired queries (54 MCP responses); 27/27 bounded contract checks and 59/59 additional scope and CLI/MCP checks passed. The main202 baseline was actually exercised before the fix (21 passed, 6 failed), but its raw replies and binary were lost in an execution-environment rollback. Accordingly the scope script checks current responses and historical ordered projections, not fabricated full before/after JSON equality. A genuine fresh baseline can optionally be supplied to the scope script for complete unchanged-JSON comparisons.

In a compiled mutation, disabling the literal-filename qualifier reproduced false lexical seed admission and failed the crowded test. Restored pristine source rebuilt and passed all 15 Explore budget tests; candidate binary hash was unchanged. Strict OpenSpec 2.4.2 passed all 334 items. No measured global coverage, token savings, or release claim.
