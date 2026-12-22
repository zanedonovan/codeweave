# C callback and language guard bodies

Pinned upstream: `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Native SDK source `9b88472`, public export `cd888ba`.

| Entire original bodies | Upstream | Frozen Rust e340f45 | Candidate Rust |
|---|---:|---:|---:|
| C function-pointer dispatch (published SQL edges and actual progress) | 15/15 | 14/15 | 15/15 |
| TypeScript/JavaScript import 9, Java import 5, C++ templated receiver 2 | 16/16 | 16/16 | 16/16 |

All tests run as their **unmodified** Vitest declarations and assertions. `baseline.json` and `candidate.json` identify every source title/line and every selector, lane, protocol adapter and executable by digest. The baseline C failure was a missing operation, not an incorrect edge. Fourteen C bodies query the Rust CLI's local published SQLite graph; the adapter translates storage names through read-only TEMP views. The edge metadata comes from each serialized per-file record; it is not reconstructed from function names or fixture expectations. The 16 extractor bodies call the raw Rust library probe. No result here is a general C/C++/Java/TS parity or token-usage claim.

## What the fifteenth test measures

Upstream explicitly calls its dispatch pass a second time on 33 indexed files and checks real monotone progress. The Rust lane invokes `cg_indexer::observe_c_dispatch` separately. It reads a single transaction of one explicitly named repo's retained C/C++ sources, verifies their hashes, then invokes the same native scan and static candidate synthesis again. The test binary streams per-file counts as the pass runs. The adapter passes the fraction to the original callback; it never consults filename patterns or emits invented ticks. Rust reports first, every 16th and last completed source scan (33 files: 1,16,32,33); this is not the original's internal scheduling or overall indexing progress. One-input success yields one event. No C input yields no events.

An ordinary index stays source-free by default. Observation requires opt-in retained sources (`index --store-source`), fails rather than consulting the worktree, and declines unavailable auxiliary `.def` files, compiler overlays, partial source inputs or a failed macro scan. Partial ticks can precede a failure; the absence of a terminal success report matters. The method is read-only and not a default MCP action. Returned edges are possible static dispatch candidates, not an exhaustive runtime target set. The API does not expose source text through progress messages.

The regression erases the genuinely published graph edges and deletes the source directory before replay; the recomputed **full multiset** matches the previous edges including endpoints, provenance, source site and metadata. Other controls cover no source, no C, other repos/languages, UTF-8 byte budget, canceled callback, partial scan failure and missing external evidence. Three selected independently compiled implementation faults were caught by the expected assertions (`mutants.json`); this is not a full mutation score.

## Additional authored controls and reproduction

`guard-inputs.json` contains three authored AST cases (not upstream tests): quoted fake imports vs real bindings, Java static/nested import and call, and nested C++ qualified methods vs a comment. `source_guards.cjs` regenerates full node/edge/ref goldens through original pinned WASM. The C++ control additionally passes `c++ -std=c++17 -fsyntax-only` including an explicit `lib::Box<int>` instantiation. The previously documented invalid top-level friend and unbound macro SDK original fixtures remain raw refusals, **not** waived by these controls; see `../cpp_boundaries/controls.json`.

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-extract --example portable_body_probe
cargo build --offline --locked -p cg-indexer --example observe_c_dispatch
python3 verification/native_dispatch_bodies/run.py ../upstream target/debug/codeweave \
  target/debug/examples/portable_body_probe results.json \
  --observer target/debug/examples/observe_c_dispatch --strict
node verification/native_dispatch_bodies/source_guards.cjs ../upstream regenerated.json
cmp regenerated.json verification/native_dispatch_bodies/source-guards.json
cargo test --locked --offline -p cg-indexer --test erlang_c_links
cargo test --locked --offline -p cg-extract --test vitest_source_oracle
python3 verification/native_dispatch_bodies/mutate.py mutation-results.json
```

Actual branch/line gains require release-level merged instrumentation of the exact production source. Do not equate any test tally above with LLVM code coverage.
