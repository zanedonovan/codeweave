# Real-source TypeScript extraction oracle

The six inputs are byte-identical to the files named by the pinned original's `__tests__/kernel-tsjs-parity.test.ts` (its five `REAL_SOURCES` entries and its separate `kernel/index.ts` case). They are copied under their original relative names, gzip-compressed for fixture storage, and supplied to the parser under the **original uncompressed relative path**. The upstream commit and source SHA-256 values are in `manifest.json`; the original test and MIT license are retained with the fixture. The input source is parsed, not executed.

## Independent reference

The manifest was produced with the original's built JS/WASM extractor, explicitly disabling the native addon (`SPANNERCG_KERNEL=0`), at the pinned checkout `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. The recorder pins the original test, license, built extraction entry points and actual source bytes; it records the Node binary digest. The reference does not use Codeweave or the candidate Rust output. It fails on extraction errors, unexpected source identity or non-JSON data.

Normalization uses the same raw facts as `vitest_source_oracle.rs`: discard `updatedAt`, apply the reference's missing optional defaults, preserve all other fields and preserve every duplicate. Recursively sort JSON object keys by UTF-8 bytes, serialize each record compactly, sort records by UTF-8 bytes and append LF to each record. The manifest contains the count and SHA-256 of each complete node, edge and unresolved-reference multiset. The recorder also writes the full unnormalized row arrays as transient evidence for debugging (not checked in).

The independently observed manifest has SHA-256 `4dc0a3504bf250e5adeb7dc271b785dfed4f17767d4e817a3a126779a397b52f`. The original's test file SHA-256 is `e637f15d6ba67ce731bf837a32a0f2a83f3dd9e8b17bc389aceeddbff9f920b5`. Neither native-addon parity nor general TypeScript/JavaScript extraction coverage follows from these six source observations.

## Reproduce from a held pinned checkout

From the Codeweave repository root, using the existing built original checkout and its installed pinned dependencies:

```sh
SPANNERCG_KERNEL=0 /path/to/pinned/node \
  crates/extract/tools/record-real-tsjs-oracle.cjs \
  /path/to/built/original /tmp/real-tsjs-wasm-reference
cmp crates/extract/tests/real-tsjs-oracle/manifest.json \
  /tmp/real-tsjs-wasm-reference/manifest.json
python3 crates/extract/tools/pack-real-tsjs-fixtures.py \
  /path/to/built/original /tmp/real-tsjs-fixtures
cargo test --locked -p cg-extract --test real_tsjs_oracle -- --nocapture
```

The output directories must not exist. Reproducing the manifest byte-for-byte requires the recorded Node binary; the fixture test validates decompressed bytes, independent of gzip encoder version. The six native tests report all three groups separately, fail honestly on a raw difference, and do not rewrite the expected oracle. A seventh test checks the digest's duplicate and UTF-8 key-order behavior. These are QA controls, not additional hosted literal declaration passes or a coverage gain before an actual measured run.
