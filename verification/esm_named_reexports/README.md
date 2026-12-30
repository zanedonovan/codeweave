# Named ESM re-export source dependency evidence

The original source pin is SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Actual held Codeweave main203 (0471049b), the rebuilt candidate, and the original were replayed on identical source. The direct original bare-directory barrel callers fixture (`__tests__/resolution.test.ts:2414`) already resolves its two consumers on main203; the missing relationship is the standalone named re-export's own dependency. Do not count this as an unchanged-original raw body gain.

## Results

The 14 authored paired fixture comparisons use TypeScript 5.9.3 strict noEmit compilation (12 valid, two invalid abstention controls). All raw native references are identical. The candidate adds ten exact static named import edges in eight fixtures and removes one wrong same-file import edge. Six cases keep the same edges. The original sometimes globally guesses a declaration for a missing or unexported module; the Rust candidate still refuses. Wildcard, namespace-star and source-default extraction are unchanged. Named alias forwarding uses the existing bounded ultimate declaration chase; it does not invent an additional intermediate graph hop or execution. In the two-provider case the original only reports one provider while the candidate correctly distinguishes both exact source occurrences.

The actual nine-file public test compares ordinary CLI and 13 full parsed MCP results, including the exact barrel import at 1:9, callers/callees/impact, unaffected decoy, provider affected depth 2 (barrel + call-consumer tests) and depth 3 (also passive test), and warm hidden/restored controls. The corrected independent checker passed 155 assertions. It enforces unchanged source retention: the initial index retains text, both ordinary sync paths without store-source withhold it. The initial checker erroneously expected new retained warm text; that checker assumption was corrected using the same actual baseline and candidate receipts, without changing production code, graph checks or replay.

All 23 focused ESM Rust tests passed before a compiled mutation that disables the new managed lookup; the exact two-provider, Unicode-coordinate assertion then failed. Restored source bytes, mtime and product diff agree exactly with the pre-mutation values, the candidate binary digest is unchanged, and the recompiled pristine 23 tests pass. Derivation .134 and selected/full/warm/fresh/no-op are covered; the exact old archived .133 migration was not requalified after the old environment was rolled back. No global parity, runtime execution or coverage claim.

The actual reduced receipt (`observed.json`) contains the exact fixture sources, original and native published dependencies, compiler statuses, raw-reference digests, exact edge deltas, public fixture and depth results, binary/receipt digests and mutation outcome.

## Reproduce

Run `cargo test --locked -p cg-indexer --test esm` and `cargo build --locked -p spannercg --bin codeweave`. Put the files for a case in an otherwise fresh temporary project and compile TS with the compiler flags in the receipt. On the pinned original, `CodeGraph.init(root,{silent:true})`, `indexAll()` and `getFileDependents(path)` observe the dependency. On native, index using explicit fresh DB/repo and query the held graph:

```sh
codeweave --db /tmp/reexport-example.db --repo example index /tmp/reexport-example --json
printf '%s
' '{"operation":"dependents","path":"src/util.ts"}' |
  codeweave --db /tmp/reexport-example.db --repo example navigate-index --json
```

Check the published edge source site, kind and target, not a guessed invocation. Keep invalid source controls, unexplained differences, provider-only scopes and the 2,920-source census separate.

Independent final read-only review accepted the exact candidate and actual measured receipts.
