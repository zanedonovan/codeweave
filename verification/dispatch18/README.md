# Dynamic diagnostics and qualified Rust compiler symbols

These are two independent checks. Only the first contributes to the unchanged upstream test inventory (pinned commit `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`).

## Dynamic source sites

The production scanner recognizes selected JavaScript/TypeScript computed calls and runtime-keyed event calls, Python immediately invoked or adjacent-call `getattr`, Ruby `send`, C# typed message sends and chained Java reflection. The Rust SDK accepts one complete callable; malformed or oversized input is not a negative runtime conclusion. It reports at most three distinct shape/key pairs, counts duplicate sites, and identifies literal prefixes separately from literal spellings. A same-name syntactic API need not be the runtime framework.

For a two-symbol query the native `explore` JSON can contain `dynamicSites` only for complete, already displayed retained bodies. It never opens a checkout. A suggestion identifies another uniquely named query symbol by lexical similarity, not by runtime dispatch: a dictionary can be reassigned, a factory can return another class, or the real handler can be outside the index. Known connected paths and exhausted path budgets suppress hints. Searching beyond the bounded graph is not a proof of disconnection. Diagnostics never write or synthesize graph edges.

- `run.py UPSTREAM SCANNER CLI OUTPUT [--strict]`: the 20 complete original Vitest bodies see either the actual Rust scanner or an actual stdio MCP reply. All 11 scanner bodies pass. Of nine original Markdown cases, one absence-of-heading check passes against JSON, and eight fail. The literal event registration→handler presentation and interface-implementation family/count are **not** certified, and the negative heading assertion is **not** semantic parity.
- `public.py CLI SCANNER OUTPUT`: positive literal source range, runtime-key and missing-peer hints, a connected two-hop example, cross-repository/ambiguous peer abstention, revoked source, byte clipping, snapshot vs modified checkout, and unchanged SQLite edge/reference multisets. Includes scoped Python rebinding and independent JavaScript behavior.
- Build the witness with `cargo build --locked -p cg-core --features syntax-hints --example dynamic_scan`. The shipped CLI enables syntax hints; standalone cg-core has no new default dependency on grammars.

## Post-pin Rust SCIP regression

`fixture/` has no external Cargo dependency. Actual official rust-analyzer 1.100.1 produced both `impl#[Store]put().` and `impl#[Ledger]put().`; escaped Unicode and raw-keyword members are controls. The SQLite rows and actual public callees show two disjoint receiver-specific endpoints. The untouched compiler artifact stores only the generated public fixture directory in its metadata. No deployment, network service, token benchmark or upstream test identity is involved.

- `produce.py OUTPUT.scip RECEIPT.json`: requires local pinned rust-analyzer, cargo, rustc and rust-src; offline. Compiles and executes the fixture test and generates real SCIP from an exclusive new temporary project. Compare endpoint evidence on regeneration; index bytes can vary across producer versions or runs.
- `scip_upgrade.py OLD_CLI NEW_CLI OUTPUT`: creates an old genuine archive; identical source/artifact upgrade, no-op second sync, independent fresh build. Compares every node identity/range/SCIP, reference and edge row and all four actual public callee projections. The previous binary must be the frozen .59 product, not simply the current CLI twice. Authored controls cover exact declaration ranges vs identical spelling in a recursive call or string; unsupported Rust declarations may remain unbound rather than guessed.
- `mutate.py ROOT DEBUG_TARGET OUTPUT`: four selected compiling faults, not whole-project mutation coverage. First build the core unit test target with `cargo test --locked -p cg-core --features syntax-hints --lib dynamic_sites::`.
