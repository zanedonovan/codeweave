# Changelog

User-facing changes and source-parity work belong here. Verification-only changes are listed separately. A solved case or a working feature is not a declaration of full parity with the pinned SpannerCG reference.

## Unreleased — 2026-12-25

### Product changes

- **Grouped callers, callees, and impact (explicit Markdown)**: keep same-named definitions in separate sections with their own exact indexed roots, relationships, and static impact counts. CLI and opt-in MCP output agree; default typed JSON, source-retention policy and strict file selection stay unchanged. Three unchanged original scenarios now pass in this explicit profile (0/3 → 3/3, 10 actual assertions); 26 focused tests and a selected mutation/recovery pass. Other reference output and runtime-resolution gaps remain open; no default raw or whole-product score is claimed.
- **Antigravity profile migration** ([9b36dc0](https://github.com/zanedonovan/codeweave/commit/9b36dc0)): install or remove the exact managed MCP entry across legacy and unified configuration, using an explicit profile root. Dry-run is the default; unrelated configuration is preserved, and partial writes are reported. This closes the explicit profile reconciliation gap; a live Antigravity workspace's effective plugin/global/workspace registration still needs end-to-end verification.
- **Abseil flag declarations** ([5d0f7f7](https://github.com/zanedonovan/codeweave/commit/5d0f7f7)): recover bounded `ABSL_FLAG` boolean declarations without treating macro arguments as unrelated declarations. One previously failing original C++ case now passes; malformed source still fails closed.
- **File dependency navigation** ([1c686d0](https://github.com/zanedonovan/codeweave/commit/1c686d0)): explicit retained-source Markdown file views lead with directly indexed dependencies and exact counts. Typed JSON and source-retention boundaries are unchanged. Output compatibility across all original navigation cases remains incomplete.
- **Express route discovery** ([aacdc80](https://github.com/zanedonovan/codeweave/commit/aacdc80)): index bounded static root-level CommonJS and ESM route declarations without running the application. The original long-path route case now passes; dynamic registration and other framework contracts are not implied.
- **Graph navigation for local agents** ([36fb73e](https://github.com/zanedonovan/codeweave/commit/36fb73e), [837a05a](https://github.com/zanedonovan/codeweave/commit/837a05a)): expose explicit opt-in MCP graph navigation and local CLI traversal. Default MCP discovery and existing JSON contracts are unchanged; the full reference navigation corpus is not yet equivalent.
- **Local index inspection** ([0d268d4](https://github.com/zanedonovan/codeweave/commit/0d268d4)): inspect the local graph catalogue and repository-scoped indexed data with read-only queries.
- **Go variadic factory arity** ([05a8681](https://github.com/zanedonovan/codeweave/commit/05a8681)): preserve exact arity metadata through indexing, migration, and fresh/incremental graph reads.
- **Read-only SCIP inventory** ([40809b9](https://github.com/zanedonovan/codeweave/commit/40809b9)): inspect compiler index ownership and retained reference metadata without fabricating local source identities or retrieving unretained content.
- **Qualified C# references** ([bf22dd9](https://github.com/zanedonovan/codeweave/commit/bf22dd9)): recover exact type references with independently checked source coordinates; ambiguous bindings remain unresolved.
- **Dynamic syntax in Explore** ([0e96b07](https://github.com/zanedonovan/codeweave/commit/0e96b07)): display bounded lexical hints without inventing calls or changing graph relationships.
- **Rust receiver resolution** ([f57beeb](https://github.com/zanedonovan/codeweave/commit/f57beeb)): resolve verified calls in lifetime-only impls. Ten of eleven previously missing source-confirmed relationships recovered without dropping prior ones; the remaining explicit-path case needs stronger authority.
- **Explore dependency paths and Markdown** ([59aef3b](https://github.com/zanedonovan/codeweave/commit/59aef3b), [bab55a9](https://github.com/zanedonovan/codeweave/commit/bab55a9), [61f56c6](https://github.com/zanedonovan/codeweave/commit/61f56c6)): show static caller/test-like paths, consistent Markdown headings and precise selected-path errors. Graph edges remain source evidence, not proof of test execution.
- **TypeScript nominal receivers** ([d920dff](https://github.com/zanedonovan/codeweave/commit/d920dff)): resolve source-qualified typed receivers rather than matching method names alone. Ambiguous source authority remains a refusal.
- **MCP and SQLite local reads** ([afdec46](https://github.com/zanedonovan/codeweave/commit/afdec46), [b74aad0](https://github.com/zanedonovan/codeweave/commit/b74aad0)): expose inventory and typed local graph queries through the Rust SDK and the SQLite store.
- **Scoped indexing and Git deadlines** ([6ed2979](https://github.com/zanedonovan/codeweave/commit/6ed2979), [cd6c1fe](https://github.com/zanedonovan/codeweave/commit/cd6c1fe)): publish selected files without opening unselected files; bound Git operations and preserve prior graph state when a deadline is exceeded.

### Build and verification

- **Complete verification fixtures** ([a2f69dd](https://github.com/zanedonovan/codeweave/commit/a2f69dd)): restore six authored Kotlin/Java/JSON and Go SCIP fixture inputs omitted from the public source snapshot. Preflight checks tracked compile-time and bundled replay inputs before native/coverage compilation. The previously blocked `native_mobile` test builds and all 13 existing cases pass; this is a build/package fix, not new graph parity or a claim that the full workspace passes.
- **Coverage-only CI** ([2ba3fe8](https://github.com/zanedonovan/codeweave/commit/2ba3fe8)): use a dedicated `qa/coverage-*` branch to run the existing exact line/branch measurement without redundant native/Brew matrices. The read-only route leaves all strict release gates intact; a numeric report with uncovered code is evidence, not acceptance. [Coverage run](https://github.com/zanedonovan/codeweave/actions/runs/51768017168) and [native/Brew run](https://github.com/zanedonovan/codeweave/actions/runs/51768010481) are in progress.
- **Current-source comparison**: the scoped 358-case extraction/import/corpus replay passes 356 cases against 358 on the pinned original. No regression in that set, and one previously failing C++ case repaired. The remaining two failures are deliberately conservative refusals (malformed namespace-scope `friend` and an unqualified Python absolute import without search-path proof). They remain literal differences, not waived. This is not a new whole-product parity score.

### Remaining product scope

- Source-qualified resolution across language-specific import, receiver, callback and registration patterns.
- Explicit reference-compatible traversal output and remaining framework registration contracts, without dropping typed JSON or access controls.
- End-to-end client workflows, daemon/watcher recovery, multi-client concurrency and platform acceptance.
- Exact current complete reference replay, 100% measured workspace coverage, mutation and public E2E gates; stable release and token-saving benchmarks remain gated.
