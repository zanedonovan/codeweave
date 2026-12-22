# Cargo example navigation

This is bounded static navigation. A source-witnessed inherent associated function is not a recorded execution. Rustc is used only in QA; neither Cargo nor user code is run by the indexer.

The target must be an unambiguous supported Cargo 2018+ target. Support ordinary auto-discovered `examples/name.rs`, `examples/name/main.rs`, and explicit `[[example]]` declarations inside the source package; do not activate unverified required features or accept a sibling workspace package as an implicit dependency. Known path dev-dependencies may be available to examples/integration tests. Naked local module names aren't Cargo packages. Competition between same-named automatic sources and between duplicate explicit declarations abstains. Declarations with explicit `crate-type` are outside the current example profile.

For `T::f(args)`, first follow an explicit accessible type binding, including a named re-export; separately find a unique, visible inherent function on that concrete struct or enum under the same crate root. Use declaration and raw call coordinates, source-declared arity and no self parameter. Withhold on unknown or competing bindings, a local type shadow, attributed parameter counts, generic/turbofish forms, restricted visibility across crate roots, trait-only methods, and compiler-owned source, definition or re-export. This does not type-check the actual argument expressions, expand macros, resolve all cfgs or support generalized UFCS, associated types or trait selection. File dependencies and imports are not calls.

Reproduce with the pinned original source checkout and offline Rust dependencies:

```sh
cargo test --locked --offline -p cg-indexer --test rust_modules
cargo build --locked --offline -p spannercg --bin codeweave
cargo build --locked --offline -p cg-core --features verification-probes --example graph_query_probe
python3 verification/rust_examples/compiler.py . target/debug/codeweave /tmp/cargo-example-source.json
python3 verification/rust_examples/reverse_bodies.py --upstream ../upstream --binary target/debug/codeweave --probe target/debug/examples/graph_query_probe --out /tmp/unchanged-reverse-files.json --strict
```

Compiler checks the exact public `f8a0bbf` source including its original lockfile (no benchmark execution). Independent synthetic Cargo cases check positive and invalid programs. Four unchanged original Vitest reverse-file assertions (five static expect sites) have a separate denominator: they cannot prove either exact method call site.

[Owner compiler/CLI replay](compiler-owner.json) and [the independent original-body profile](reverse-owner.json) record the same development binary's digest; this is not a claim that the entire workspace had frozen. Public callee/caller queries and exact database sites show `main → Store::open` at 38:16 and `main → Store::open_read_only` at 47:12. The reference's unrelated `Drop::drop` at 46:4 is not reproduced. All nine compiler-backed control cases and the four complete reference bodies passed. Existing [phase-12 baseline and raw observations](../quality/1703654/public-rust-associated-call.json) remain separate.

For the three targeted isolated mutation controls use `python3 verification/rust_examples/mutate.py . <integrated-source-sha> target /tmp/rust-example-mutants.json` after the compiled `rust_modules` test is present with its exact compatible dependencies. No mutating the normal Cargo target and no treating a compilation failure as a kill.
