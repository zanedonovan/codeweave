# Does an import reach the declaration it names?

The [check](package_identity.py) exercises the installed CLI, not an in-process substitute. It freezes the executable before use and does not run code or build scripts from either indexed project.

[Recorded result](package-identity.json): **6/6 Kotlin source-backed pairs** (4/6 also present in the reference), and the actual Cargo integration test was returned by `affected` with its exact `imports` edge. The reference sent CallerB's constructor and member call to AlphaBar despite the explicit beta-package import.

## Kotlin: two packages, two classes named Bar

The upstream `frameworks-integration.test.ts` project has `CallerA.kt` import `com.example.alpha.Bar`, while `CallerB.kt` imports `com.example.beta.Bar`. Both consumers call `Bar().who()`. Each should have exactly three cross-file facts: an import of its own class, instantiation of that class, and a call to its own method. The paired run records all six and any contrary upstream output. Literal reference agreement and source correctness are measured separately.

The source is valid Kotlin; two single-line class bodies expose an implicit-semicolon limitation of the bundled grammar. Cold and warm native tests verify reported recovery, original source preservation, no-source mode, ambiguous declarations, and rollback on a genuinely malformed edit. Neither a recovery diagnostic nor an edge proves that the project was compiled.

## Rust: which integration test is affected by changing Store?

The probe extracts the unchanged `crates/core` Git subtree at `f8a0bbff584dd5c055d02b44dff6852efa7d3f27` with its original directory prefixes. `tests/graph_store.rs:1` imports `Store` from its package library `cg_core` via a grouped use. The public re-export in `src/lib.rs` points into `src/store.rs`. The probe requires the actual import site to link to that declaration **and** requires the user-facing `affected` command to return the integration test. Merely returning it through another dependency is not enough. This check does not require attributing every associated method call.

The CLI regression in `crates/cli/tests/package_identity.rs` additionally changes the library name and re-export between indexed revisions. Same-named types in another crate, a missing dependency declaration, and a test-local module named `cg_core` must not produce a dependency on this `Store`.

## Reproduce

From the repository root with the pinned reference CLI already built:

```sh
cargo test --locked -p cg-indexer --test kotlin_package_collision
cargo test --locked -p spannercg --test package_identity
cargo build --locked --bin codeweave
python3 verification/declaration_links/package_identity.py --source . \
  --upstream ../upstream --binary target/debug/codeweave --output /tmp/package-identity.json
```
