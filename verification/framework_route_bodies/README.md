# Route evidence and resolution integration bodies

- **Fragments (28 of 113 frameworks.test.ts declarations):** 19 Python, 3 Play and 6 Astro. Unmodified assertions invoke the original API in the TypeScript lane; the second lane calls compiled `cg_indexer::route_candidates::inspect` and `cg_extract` path detection. No synthetic source imports, test-specific branches, or fake framework registrations. `GET` on an isolated `@router.get` is a syntax candidate **even when `router` is not bound**. The coordinates and unresolved reference spelling do not identify a runtime endpoint. 65 static expectation call sites are not 65 programs or runtime verifications.
- **Published project:** actual default CLI index + query and read-only persisted metadata/edge checks. Ordinary Python still needs source-proven package/instance, not a decorator spelling. Astro default file convention requires its own direct package.json, no alternate config, collision-free path pattern, and for JS/TS a named local exported function for an HTTP method. Version scope is ordinary unprefixed/tilde/caret three-part numeric registry versions or a lone wildcard, not aliases/workspaces/custom config. File-only page nodes are source navigation, not observed deployment. Stable regular-file identities are checked on Unix; other targets abstain from Astro publication. Play declares unresolved controller spellings, not calls. The tests never launch a web server or execute user configuration.
- **Resolution integration (separate 14 bodies):** the complete `Resolution Module > Integration Tests` group in pinned `resolution.test.ts`; the native lane uses real CLI index/status/callers plus persisted symbol/edge facts. Package-only framework detection, same-name resolution and type-occurrence gaps appear as raw red assertions; do not silently substitute correction controls or claim a full resolver port.

From the Rust repository, with the original's pinned Node dependencies installed:
```sh
cargo build --offline --locked -p cg-indexer --example inspect_routes
cargo build --offline --locked -p spannercg --bin codeweave
cargo test --offline --locked -p cg-indexer --test python_frameworks
python3 verification/framework_route_bodies/run.py ../upstream target/debug/examples/inspect_routes /tmp/fragments.json
python3 verification/framework_route_bodies/source_controls.py target/debug/codeweave /tmp/published.json
python3 verification/framework_route_bodies/resolution.py ../upstream target/debug/codeweave /tmp/resolution.json --strict
python3 verification/framework_route_bodies/mutate.py --root . --target target --output /tmp/route-mutants.json
```
`resolution.py --strict` intentionally exits nonzero while any literal body differs. Receipt files include source or binary identity. No performance, deployment, full-platform, or all-framework claims.

The compiled fault run reuses normal Cargo test-profile libraries as **read-only** inputs and compiles the baseline and each single fault into its own temporary directory, removed at completion. Run it against an immutable checkout/target for reproducibility. All six baseline tests passed, and the four named faults each failed their designated test. This is not a whole-program mutation percentage.
