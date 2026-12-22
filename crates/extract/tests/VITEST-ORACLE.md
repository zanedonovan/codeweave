# Reference-source parser fixtures

This suite uses inert code samples from the MIT-licensed SpannerCG revision
`0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Neither the source examples nor the
upstream Vitest suites execute. Only the original parser processes the input.
No Node, WAN or original checkout is needed to run the committed Rust tests.

**Source facts:** 260 distinct direct calls with byte-recoverable source, path
and language (19 of the original 20 kernel modes; no JSX case). Filenames and
case-sensitive relative paths are preserved, not rebased. Static evaluation
allows literal strings, constant references, array joins, trimming and string
concatenation; it does not evaluate arbitrary JavaScript. Case ID, source test,
line, SHA-256, full source text and raw original outputs are recorded in shards.
The TS reference has no errors on these 260, but intentionally defers some
malformed and unsupported native cases to its WASM fallback. The full signed
record deltas and exact rejection strings are pinned separately. A case with a
documented mismatch is **not** counted as a parity success. A changed mismatch,
even a fix, needs a reviewed ledger update. The test compares multisets, not
just distinct node names or counts.

**C function-pointer sweep:** 31 static inputs from the two pinned original
function-pointer suites, including raw non-indexed include bodies. Compares all
ordered Stage-A fact fields, positions and types of struct members, raw quoted
include tokens, casts, array registrations, field forwarding, macros, CRLF,
Unicode spacing and textual decoys. This does **not** imply parity at dispatch
linking stages. The test-only recorder observes the pinned JS implementation just
before consumption by later linking logic; both original TypeScript and compiled
JS hashes are checked, and no upstream file is modified.

```sh
cargo test --locked --offline -p cg-extract --test vitest_source_oracle -- --nocapture
# Optional regeneration: local pinned reference with npm ci and npm run build.
# Use an empty output directory; diff all files against the committed evidence.
node crates/extract/tools/vitest-extraction-corpus.cjs "$UPSTREAM" "$SCRATCH/corpus"
node crates/extract/tools/vitest-cfnptr-sweep.cjs "$UPSTREAM" "$SCRATCH/cfnptr.json"
```

[Measured coverage on unchanged b9ab135](vitest-coverage-b9ab135.json) is separate
from normal integration pass counts. It only compares on that frozen build:
kernel lines +244, branch outcomes +118; first-party lines +13, branch outcomes
+17. It does not award coverage for executing the original engine.

## Original declaration-macro checkpoint

On these exact 260 parser inputs, **242 produce the original complete fact
multisets; the other 18 explicitly reject the file**. Of the original 33
differences, six resolved through certified Kotlin fun interfaces, five
through C/C++ EOF includes or pure-virtual declarations, and four through
declaration-argument macros/mocks. The prepared sources of all four original
C++ macro cases were also compared byte-for-byte against the pinned JS
preprocessor. This is a fixed fixture corpus, not an estimate of correctness
on arbitrary code. Fixture results are not a C/C++ type checker.

The 18 nonmatches are not all invalid input: some deliberately malformed
programs exercise the original's WASM fallback; other examples involve Metal,
C attributes, C++ spaced operator syntax, Kotlin phantom error trees, a Dart
object pattern, Scala 3, JavaScript/TypeScript recovery and Swift conditionals.
The full input and exact rejection reason are available by matching each key in
the discrepancy ledger to the shard. Rust does not silently manufacture a
complete graph for any of them. The 31 intermediate C filter fixtures still
match; final C dispatch uses a different, narrower pass.

## Subsequent exact recoveries

Two certified Kotlin/C++ repairs brought the raw corpus to 244/260
([per-case evidence](../../../verification/cpp_boundaries/raw-oracle-recoveries.json)).
The repaired C pointer-return declaration in `extraction.test.ts:4145`
(`attrs.c`) produces the same 9 nodes, 8 edges and 0 references as the
original. The current ledger records **245/260 exact and 15 refusals**.
This is raw parser evidence, not proof of complete C type or dispatch resolution.
