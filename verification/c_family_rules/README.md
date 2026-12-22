# C-family normalization and C++ source extraction

Product `8a0708797a3e90d338dd806034543d8d497ae521`; pinned original `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. This is a local parser and Rust SDK, not a C/C++ preprocessor or typechecker. No source macro or program is executed by indexing.

**46 previously unreplayed whole tests.** The 12 groups are identified by original file, complete describe/title, source line and static assertion sites. Of these 46, 13 had previously been compared at the raw-tuple level only, 33 had no paired evidence. These are not the earlier 38 boundary bodies or six explicitly selected inline-prefix bodies. The independently frozen baseline Rust probe returned 18/46 passes: 25 required an isolated SDK operation it didn't expose, 2 encountered real parse errors and 1 reached an assertion but disagreed. Original 46/46, final Rust **46/46**, with the same TypeScript test bodies. Source-library graph facts and normalization functions are not interchangeable with compiler or end-to-end proofs. See [baseline](baseline.json) and [candidate](bodies.json).

**Compiler truth is separate.** A prior, distinct mixed vendor-macro test (#3979) still fails raw: the ten previous cases remain [9/10](prior-ten.json); they are not added to the 46. GCC/G++ 14.2 syntax-only, no includes, linking or execution: six of the seven individual literal free-function definitions compile with explicit synthetic definitions for missing macros/types. `_FORCE_INLINE_ String get_name() const` cannot be a cv-qualified free function; it compiles as a real class member. Rust finds five of seven literal free-function names and all seven explicitly scoped class-member controls. `_ALWAYS_INLINE_ Vector2 get_pos()` is a genuine remaining free-function miss, not a wrong original expectation. Compiler results refer to the documented definitions, not an actual vendor build. Also covered: a C pointer return with and without a macro definition, genuine C++ classes called FOO/BAR with final, and intentionally malformed input. [Compiler evidence](compiler.json)

**API.** Select `cg_extract::CFamilyRule` and call `normalize(&str)` for that rule alone. Indexing uses the same token walk with additional language/dialect rules. The SDK is nonexecuting; unknown or unsafe shapes retain source. Exact UTF-8/UTF-16 offsets cannot both be preserved by replacing non-ASCII with ordinary spaces, so the individual SDK rule leaves non-ASCII candidate spans alone. In contrast, the aggregate parser preserves line breaks and UTF-16 columns of later source: a masked span can change the internal buffer’s UTF-8 byte length. Source spelling or parser success does not prove a macro definition or ABI. The kernel's existing declaration-spelling helpers `strip_cpp_template_args` and `recover_mangled_cpp_name` are exposed without adding global graph links.

**Authored controls.** Actual cold / cache-hit / one-file rename / rejected malformed edit with unchanged revision through CLI, read-only SQLite checks, default source retention off: [receipt](cli.json). Two new tests share an existing Rust integration binary, 12/12 passed. [Three selected mutations](mutants.json) were independently compiled in temporary targets and killed by the expected assertions. Neither 46/46 nor these three mutations establish workspace-wide coverage.

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-extract --example c_family_probe --example swift_objc_probe
cargo test --offline --locked -p cg-extract --test member_syntax
python3 verification/c_family_rules/run.py ../upstream target/debug/examples/c_family_probe /tmp/c-family.json
python3 verification/c_family_rules/compile.py ../upstream target/debug/examples/c_family_probe /tmp/c-compiler.json
python3 verification/c_family_rules/cli.py target/debug/codeweave /tmp/c-cli.json
python3 verification/c_family_rules/mutate.py /tmp/c-mutants.json
python3 verification/swift_objc/extraction.py ../upstream target/debug/examples/swift_objc_probe /tmp/old-ten.json
```
For the baseline use the same runner with `--baseline` and the unmodified prior `portable_body_probe` executable. Its unavailable-operation error is reported as unavailable, never as success.

## Correction after the full workspace check

At `107b9ad` the new 46-body cohort passed, but the wider workspace found two aggregate Unicode regressions and one stale 260-case expected refusal. They are **not** erased from that checkpoint. [Corrected source](../../crates/extract/src/preparse.rs) `d814196` restores CRLF and supplementary-character masks in aggregate mode only; the narrower single-rule SDK still protects byte offsets. The input, expected raw JSON and original source were not edited. A fresh replay of the pinned WASM produced byte-identical shards. [Three actual executable comparisons](raw-recovery.json) show that the sole newly exact decision since the old 244/260 was the pointer-return attribute fixture `attrs.c`, already recovered before the Unicode correction. All three raw comparisons preserve multiplicities and all canonical fields. Fifteen other inputs remain refusals. [Corrected 70 package tests and complete 46+10 cohorts](correction.json): 46/46 in the new group and 9/10 in the separate older one. No whole-workspace or coverage claim from these runs.

To reproduce the three-build raw comparison, regenerate the original corpus with the command in [the fixture guide](../../crates/extract/tests/VITEST-ORACLE.md), then run:

```sh
python3 verification/c_family_rules/verify_recovery.py "$fresh_corpus" "$frozen_582ad98_probe" "$frozen_107b9ad_probe" target/debug/examples/portable_body_probe /tmp/recovery.json
```
