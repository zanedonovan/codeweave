# Lua/Luau, R and Solidity: unchanged tests and published evidence

At upstream SpannerCG commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, five `extraction.test.ts` groups contain **33** test bodies and **103** static expectation sites. The receipts identify each source line and full test title. On the preceding .62 ledger, 16 declarations had weaker evidence and 17 had no link. None had previously been compared at whole-body level.

| Test surface | Original | .62 Rust | Rust with this change |
| --- | ---: | ---: | ---: |
| 32 raw source/API bodies (Lua 8, Luau 5, R 8, Solidity 11) | 32 | 32 | 32 |
| Project-level Lua/Luau resolution, line 6332 | 1 | 0 | 0 |

The original Lua project test has no checkout-local search pattern and does not establish a Roblox instance hierarchy. Rust does not manufacture these edges; the first failing assertion is the dotted-module link. Original bodies are replayed unchanged in both Vitest lanes. Raw Rust extraction in that adapter uses a subprocess per request. A separate Rust integration test invokes the API eight times in **one process**, alternating Lua, Luau and Lua, and checks each import. Solidity checks are about syntax, not EVM execution. No fixture, package loader or contract was run.

## Canonical graph

* A readable `require("pkg.name")` is an import observation only when the direct call and its one static argument pass the source policy. A string inside concatenation, `WaitForChild`, a computed expression or a shadowed loader is not such evidence. Unknown language constructs abstain. A conservative file-wide ambiguity veto can miss an otherwise valid unshadowed call in a different lexical scope.
* Lua file navigation requires an importer beginning with `package.path = "<absolute current checkout>/lib/?.lua"` (one literal) immediately followed by a direct literal require or a single local assignment of it. Exact admitted `lib/pkg/name.lua` must exist; neither end may be compiler-owned. A relative path depends on the runtime working directory; multiple templates, alternative loaders and Roblox instances are outside this certificate. The edge basis is `lua-explicit-checkout-search-pattern` and `runtimeVerified: false`. Nothing from program text is opened or executed. Moving the root removes stale navigation; no machine path is copied into graph metadata.
* R distinguishes literal package names from the value of a variable (`character.only=TRUE`), help queries, other packages' qualified calls and a shadowed loader. A literal local `source()` argument is an observation, not proof of cwd/version/install/load or link to a same-named local variable. This is a bounded syntax policy, not all of base R's argument matching.
* The authored CLI/SQLite controls are **not extra upstream passes**. They exercise cold, no-op, edited/removed, restored, malformed and checkout-move flows versus independently fresh indexes. They report the actual old false symbols and source-pinned file target after the change, plus its line and UTF-16 column. Three selected parser-policy mutations are compiled in an isolated offline target; these are neither exhaustive nor whole-project mutation coverage.

## Reproduce

From the repository root with the documented pinned upstream build available:

```sh
cargo build --offline --locked --bin codeweave
cargo build --offline --locked -p cg-extract --example c_family_probe
cargo build --offline --locked -p cg-core --example graph_query_probe
python3 verification/native_script_imports/run.py ../upstream target/debug/codeweave target/debug/examples/c_family_probe target/debug/examples/graph_query_probe /tmp/script-bodies.json
python3 verification/native_script_imports/controls.py target/debug/codeweave /tmp/script-controls.json
python3 verification/native_script_imports/mutate.py /tmp/script-mutants.json
cargo test --offline --locked -p cg-kernel --lib script_imports::
cargo test --offline --locked -p cg-indexer --lib lua_paths::
cargo test --offline --locked -p cg-extract --test extraction
cargo test --offline --locked -p cg-extract --test vitest_source_oracle actual_reference_vitest_sources -- --nocapture
```

For the old control, pass the independently built .62 CLI with `--legacy`; never treat historical expectations as current graph behavior. Receipts bind the CLI, API helper, runner and test sources by hash. Final merged coverage and platform claims belong to the separate immutable acceptance report.
