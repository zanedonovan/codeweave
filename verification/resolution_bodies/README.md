# Unchanged resolution bodies

Two real Vitest runs execute the same pinned upstream `resolution.test.ts`. Selection spans 17 complete static describe groups (70 bodies), not 70 hand-written projections. The original source includes distant-language factories and negatives; all are retained regardless of result. `sites.cjs` enumerates declarations from the TypeScript AST against an exact manifest. The subject adapter executes the Codeweave CLI for indexing, re-resolution (reindexing), and incoming navigation. Node/edge getters read its stored rows. It never names a fixture symbol or makes a resolution decision. A real missing graph remains missing. Bodies run under a per-test assertion requirement; failures before an assertion, including parser refusals, are separate from assertion failures and transport errors invalidate the measurement.

Run with a clean, built reference at `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, Node (with node:sqlite), and a Rust executable:

```sh
python3 verification/resolution_bodies/run.py ../upstream path/to/codeweave receipt.json
python3 verification/resolution_bodies/test_runner.py
cargo test --locked -p cg-indexer --test factories --test nix_lexical
python3 verification/resolution_bodies/mutate.py go --root . --target target --output go.json
python3 verification/resolution_bodies/mutate.py nix --root . --target target --output nix.json
```

`--strict` additionally fails unless **all** selected bodies pass on the port. Without it, native failures are recorded rather than hidden; incomplete or inconsistent upstream runs and adapter failures still abort. This is not a full provider implementation or an estimate of correctness outside these tests.

Baseline: all 70 upstream; 34 native passed, 32 native assertion failures, four index refusals. Rust factory chains 4/4, scoped TS aliases/reexports 10/10. Complete results include failures in other factory families. The scoped changes recover Go's typed function-valued variable (#4092 source line; no global-name fallback) and same-scope Nix `inherit (lib) mkOption` (#4885). Additional tests check pointer addressability, argument lists, compiler ownership, edited variables, local shadows and invalidations. Directly chaining Go's `With(c).Build()` when `With` returns `(*Foo, error)` is invalid Go; its original expectation stays visibly failed.

Phase-eight frozen product `840763626cffa5c3699b6ec2b7af7439c247293c` passes 40/70 on the measured CLI (`phase8.json`). Six previously failed original bodies now pass: resolution.test.ts:3616, 3635, 3881, 3900 (Java static factory / local supertypes), :4092 (Go) and :4885 (Nix). Of the remaining 30, four are refusals to index (before any fixture assertion) and 26 reach an unsuccessful assertion. No retained prior pass became a failure. The literal phase is reported, not waived or converted into semantic credit.

[Late phase-nine paired run](phase9.json): 66/70 original bodies passed on the port, 70/70 on the original. It uses the actual CLI with reviewed Go/Pascal, C++ scope vetoes and Objective-C support; the SHA-256 in the report identifies this particular working-tree executable, **not** a release binary. The four remaining original assertions are :3753 and :3772 (C# classes with a private default member), :4043 (invalid Go multi-value selector), and :4157 (Scala constructor semantics depend on dialect). The unchanged assertions are still failures even where a separate corrected/explicit environment supports a better source interpretation. Independent [compiler and provenance controls](../declared_receivers/README.md) are measured separately.
