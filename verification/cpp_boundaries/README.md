# C++ boundary bodies and one Kotlin cross-language control

Pinned source: Google SpannerCG `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This small matrix runs 38 **complete original Vitest bodies** across eight predeclared groups, not a reconstruction of selected expectations. Two groups are in `cpp-preparse-defusal.test.ts`; six are in `extraction.test.ts` (one body checks Kotlin **and** Scala). Each row includes original title, line, upstream outcome and native outcome. The TypeScript/WASM lane runs the original library. The native lane retains the test bodies and expectations and substitutes the real Rust extraction API through `portable_body_probe` with adapters for the published wire type. No mocked handwritten extraction output. This is not a CLI, database, resolver or application runtime test.

| Frozen extractor | Original engine | Native |
|---|---:|---:|
| `92e0783` | 38/38 | 31/38 |
| `59db721` | 38/38 | 36/38 |

Four repaired bodies involve explicit C++ operators. The receiver can be an identifier, `this->`, or a bounded zero-argument member call. A returned receiver preserves the supported inner call (`w.obj`); no global operator target is inferred. A fifth repaired body contains `class Full { val x = 1 }`. Only a clean immutable integer property with the verified complete, same-coordinate Kotlin control is admitted. Errors elsewhere still reject the file.

Two native rows remain **red**; neither is waived or removed. The compiler rejects the unmodified namespace-scope `friend` in the forward-declaration test; a separately labeled class-scoped correction compiles and a native regression preserves only the real declaration. The other test mixes SDK macro invocations with no macro definitions: the upstream walker emits facts from its erroneous tree, while current native extraction refuses that translation unit. Standalone compiler rejection with no definitions does not establish how a real configured translation unit would expand. These are differences, not proof that the original tests are wrong. See `controls.json`.

`mutants.json` records a green baseline and five individually compiled, deliberately changed production source modules killed by the expected behavioral assertion. This thin probe uses frozen compiled grammars and production helpers; it does not represent a full-workspace or full-CLI mutation score. Reproduction from repository root with installed Cargo dependencies, pinned built upstream and GNU C++:

```sh
cargo build --offline --locked -p cg-extract --example portable_body_probe
python3 verification/cpp_boundaries/run.py ../upstream target/debug/examples/portable_body_probe after.json
python3 verification/cpp_boundaries/check_fixtures.py ../upstream controls.json
python3 verification/cpp_boundaries/mutate.py target/debug mutants.json
cargo test --locked --offline -p cg-extract --lib --test member_syntax --test kotlin_member_recovery
```

Use `--strict` to make the comparator fail on either red native body (the default diagnostic run still returns every row). Validate file hashes in the JSON artifacts. For independent coverage use the release's combined profile and per-file LLVM denominator; these counts and selected mutants do **not** show 100% line or branch coverage.
