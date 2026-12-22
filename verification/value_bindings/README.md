# Callback values and constant reads

Pinned reference: `cloudspannerecosystem/spannercg@0be8aa41994daa80a3f2262bed4c6ff12dc4494b`. Native baseline: `d8374bd`. Product: `d5a5401`, integrated and published by the local CLI at derivation/raw-cache epoch 53, `1703654`.

| Complete, unchanged original suite | Original | Rust baseline | Rust epoch 53 |
|---|---:|---:|---:|
| function-ref | 20/20 | 4/20 | 18/20 |
| value-reference-edges | 29/29 | 26/29 | 29/29 |

The numerator counts entire test bodies, not individual positive edges. The recorded two remaining assertion failures are intentional differences, not passes or waivers of missing runtime proof. The lane uses pinned source hashes, selectors, native CLI query/traversal, published snapshot facts with edge metadata, and the real unresolved queue. It rejects infrastructure/transport errors rather than calling them parity misses. No analyzed fixture is executed as an application.

* **C, original line 630:** in `server.c` the table initializer names `getCommand` without any visible declaration. GCC's C17 syntax check rejects the actual literal. The original creates a cross-file edge by repo-wide name; Codeweave does not. Colocate the definition above the table: the translation unit passes C17 syntax checking and Codeweave emits the source-backed callback. Two unrelated `dupCmd` definitions remain unbound.
* **PHP, line 674:** `sorter` passes the literal `'cmp_items'` to `usort`. There is a function of that name in another file, but no include or loading evidence in either literal. The raw body fails on that assertion. Codeweave does emit the two same-file method registrations from the **original** source. Colocating the third declaration makes the string resolvable in the corrected control. We do not infer a PHP deployment's runtime loading policy.
* A resolved callback is a `references` edge with `fnRef:true`; it does not assert invocation. `refKey` identifies the complete raw observation; only that exact resolved row is removed from the **published** pending observations. The raw cache retains the original candidates for edits/rebinding. Equal coordinates are not equal evidence.
* Constant reads use `valueRef:true`. The finite Pascal visitor reports the first evidenced scalar-read coordinate per (reader, unit constant), not every occurrence. It accepts actual simple read positions, ignores `with`, member expressions and shadowed names, and does not resolve other units/SDK state. The Kotlin fix certifies the byte-preserving whole-file grammar control for an exact, single companion decimal `const val`, not arbitrary malformed Kotlin.
* Disable value edges per project with `"valueReferences":false` in the supported project configuration (`spannercg.json`) or per process with `CODEWEAVE_VALUE_REFS=0`. The latter supersedes the legacy `SPANNERCG_VALUE_REFS` spelling when both are set; a project's explicit false still wins. Default is enabled. No Google account, daemon or cloud service is needed. The option affects **published edges**, not deletion from raw local extraction caches. Scoped sync refuses unsafe policy transitions; a full index computes an effective-policy revision while reusing unfiltered source-derived facts.

## Reproduce

From the repository root, with the original build and Node/Vitest installed in `../upstream` and the repository's Rust toolchain:

```sh
cargo build --locked --offline --bin codeweave
python3 verification/value_bindings/run.py ../upstream target/debug/codeweave /tmp/paired.json
python3 verification/value_bindings/cache_policy.py target/debug/codeweave /tmp/cache-policy.json
python3 verification/value_bindings/boundaries.py ../upstream target/debug/codeweave /tmp/boundaries.json
cargo test --locked -p cg-extract --test member_syntax
cargo test --locked -p cg-indexer --test semantic_parity
cargo test --locked -p cg-indexer --lib same_site_callback_and_ordinary
python3 verification/value_bindings/mutations.py /tmp/mutants.json
```

`run.py --strict` additionally requires **all** 49 native bodies to pass; it intentionally fails on these two exact unbound references. See `candidate.json` for line/title/failure, both inputs and adapters' SHA256s; `cache-policy.json` covers six isolated process/revision transitions, `boundaries.json` identifies all original/corrected inputs by hash, and `mutations.json` records three selected production mutations killed by the expected assertions. These are not test-suite coverage percentages, whole-repo mutation scores or proof of arbitrary dispatch under real runtimes.
