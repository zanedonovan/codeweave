# SCIP compiler binding and raw compatibility

The default path is offline. The small public project in `fixture/` has two TypeScript owners with a method called `read`, a Unicode identifier, a direct exported arrow, an ordinary JavaScript expression receiver, and TSX. Both the project and its one-line-shifted variant type-check with `tsc --noEmit` (TypeScript 6.0.3). `@sourcegraph/scip-typescript@0.6.2` emitted `compiler.scip` and `moved.scip`. The two are genuine index files; `altered.scip` is deliberately **not**: an official protobuf decoder/encoder moves only the definition of `Store.read` onto a later recursive use of the same word. See `artifacts/compiler.json` for hashes and offsets. All files and indexes are local and explicitly selected. There is no upload or editor/runtime claim.

## Repeat

With the locked Rust workspace, native compiler toolchain and a built checkout of original revision `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`:

```sh
cargo test --locked --offline -p cg-indexer --lib
cargo build --locked --offline -p cg-indexer --example scip_inspect
cargo build --locked --offline --bin codeweave
python3 verification/scip19/run.py ../upstream target/debug/examples/scip_inspect target/debug/codeweave raw.json
python3 verification/scip19/public.py /path/to/previous-dot60-codeweave target/debug/codeweave public.json
python3 verification/scip19/mutate.py . target mutations.json
```

The two named executables in the raw replay must remain unchanged for the duration. `run.py` executes every complete test at its original source location using Vitest on both sides, requires at least one assertion in **each executed body**, and binds source, worker, transport and executable hashes. It reports ordinary product mismatches instead of treating them as transport failures. The decoded-document API exposes only selected wire fields, not source text. It refuses incompatible duplicate documents and excessive input/items/escaped JSON output. The Rust API is synchronous; it does not pretend to invoke JavaScript workers, callback spies or log statements. The native aggregate uses the complete snapshot revision: it is not the reference's independently computed corpus hash.

`public.py` reads actual public CLI callees and archive rows. It reopens a previous-version archive on identical inputs, checks the new result against an independent fresh index, and checks no-op, conflicting paths/invalid input and a genuinely regenerated source shift where applicable. A read of a method as a value and JSX tag are not labeled a direct method invocation. Syntax support is limited to direct declaration identifiers and static call positions; a malformed or unsupported TypeScript/JS parse is not used to invent one.

Regeneration of the checked-in reference indexes is optional. Populate the supplied npm lock in its own directory (typically `npm ci --prefix verification/scip19/tools --ignore-scripts`), then run `python3 verification/scip19/produce.py verification/scip19/tools /path/to/output`. The generator verifies the pinned npm package integrity/version and compiler version before invoking the installed indexer locally; it uses a disposable, non-user-specific project path in generated URIs. The negative artifact is changed only in the separate `produce.mjs` step.

## Interpreting raw outcomes

The old suite's hand-written byte ranges are not compiler truth. Four raw project bodies (sync 138, 180, 205 and persistence 51) place declarations at columns 0–5 regardless of the actual source: a red result there must not be made green through same-line or same-name guesses. The remaining observed differences concern duplicate conflicting documents, edge metadata/import ownership, the reference's progress or parallel-worker observability, and three Java bridge mesh/provenance checks. Actual compiler controls are separate, not free passes for any of the 24 raw cases. The scope is neither all SCIP producers nor general functional parity.
