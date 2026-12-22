# Pinia: what the graph can prove statically

On the original SpannerCG Pinia fixture, the [paired observation](observed.json) reproduces the same three edges, including caller and target symbol ranges, call line, action name and provenance. The source bytes are taken from the pinned upstream test rather than copied from our own examples. The extended Rust tests also cover an actual Vue script, renaming a factory import, ESM re-exports, two different stores with identically named actions, target deletion, type-only imports and local shadows.

* A factory must be a value import of `defineStore` from the exact `pinia` package (renamed and namespace imports accepted). The options form requires an explicitly named callable inside the direct `actions` object. A local setup helper becomes eligible only if it is in the directly returned literal object; an explicit returned alias preserves its actual definition identity.
* A consumer must bind a `const` to an imported factory in the same lexical block. The ESM graph then resolves the exact factory through exports/re-exports. Calls made via another receiver, before binding, after a detected direct reassignment, through a type-only import, or to an undeclared/dynamic action are not bridged. Setup callbacks with multiple or dynamic returns are skipped. The limit is 80 unique source/target pairs per source file.
* An alias such as `import {defineStore as ds}` can hide the action rows from a name-based parser. When a direct options method and unique enclosing factory are both proved, we materialize a UTF-16-located action definition with explicit heuristic metadata. Never synthesize a replacement for a SCIP-covered document. No source body or state value is retained by this adapter.
* `dispatchAt` identifies the observed invocation, **not** where the store was registered. The same value under `registeredAt` is upstream naming compatibility. TypeScript + JavaScript, TSX + JSX, and script sections of Vue are covered. This is not a full Pinia runtime or Vue template-expression evaluator: dynamic injection, imported action objects, plugin actions, complex control/data flow, same-file factories and callback-captured outer store bindings can be intentionally unresolved. Arbitrary JS may mutate a runtime object through an alias; no static guarantee against that is implied.

Reproduction (with the locked Rust dependencies and a separately built pinned original):

```sh
cargo test --locked --offline -p cg-indexer --test pinia_links
python3 verification/pinia/observe.py /path/to/built-original target/debug/codeweave --output /tmp/pinia.json
cmp verification/pinia/observed.json /tmp/pinia.json
python3 verification/pinia/mutate.py --root . --target target --output /tmp/pinia-mutants.json
```

[Targeted mutation probes](mutations.json) cover accepting a fake factory, accepting a reassigned receiver, ignoring a shadowed import, confusing a public returned action alias with a local name, and reversing declaration order. The first unrelated-package fixture never reached the factory matcher, so the exact-package mutation initially survived. The final control imports from `pinia-mock`, which passes the cheap prefilter; the real package check itself must now reject it. These experiments do not establish population-wide recall or 100% coverage.

The six public integration cases additionally exercise Pinia setup function declarations and exposed action aliases, 80-of-84 file limits and a **synthetic** SCIP document (once for the importing client, once for the target) showing compiler-owned files do not silently regain heuristic rows. This is a precedence control, not a real compiler run. Rust LLVM over the full production `pinia.rs` file reports [418/446 instrumented lines (93.72%) and 135/174 branches (77.59%)](coverage.json); malformed-tree and several fallback paths are still uncovered. Re-run `python3 verification/pinia/coverage.py --root . --target target --output /tmp/pinia-coverage.json` with rustup's matching LLVM tools installed. The report hashes the tested Rust source, tests and original fixture bytes.
