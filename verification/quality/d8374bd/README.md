# Phase 11: source navigation, guarded updates and SQLite persistence

Tested local freeze d8374bd779b46a1b0c28e1d5d7be94f850f8c5cb ([public product-source mirror](https://github.com/zanedonovan/codeweave/commit/005fa3a715700146c9ded7c9fd9336d6899115a9); same production Rust sources, with subsequent test and verifier changes, not identical whole trees), [original 0be8aa41994d](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b). Exact artifact hashes, raw exit codes and workspace results: [manifest](manifest.json). **This is not full upstream equivalence, 100% Rust coverage or release qualification. No token benchmark was run.**

## Unchanged original assertions

| Profile | Native attempts | Original asserted passes | Native raw passes |
|---|---:|---:|---:|
| portable-bodies | 14 | 14 | 14 |
| extraction-bodies | 130 | 130 | 130 |
| extended-extract | 116 | 116 | 116 |
| extended-graph | 5 | 5 | 5 |
| resolution-bodies | 70 | 70 | 66 |
| local-cpp | 38 | 38 | 36 |
| local-query | 26 | 26 | 26 |
| local-sync | 47 | 47 | 47 |
| local-storage | 20 | 20 | 19 |
| local-install | 28 | 27 | 4 |
| scoped-wal | 9 | 9 | 9 |
| scoped-edge | 6 | 6 | 4 |
| scoped-sync | 12 | 12 | 9 |
| scoped-file | 20 | 20 | 12 |
| scoped-config | 13 | 13 | 7 |
| scoped-dispatch/graph | 15 | 15 | 15 |
| scoped-dispatch/extract | 16 | 16 | 16 |
| **Total** | **585** | **584** | **535** |

[Scopes, raw failures and omitted transports](whole-parity-summary.json). The direct installer sequence is counted once; its optional prepared sequence is separate. Seventeen original renderer bodies and nine original provider-mock bodies never exercised the Rust operation and do not enter the 585. One installer row ran without an assertion in the original. The 15 C callback cases use real SQLite facts for fourteen and a second real, explicit read-only SDK scan for one; the sixteen source-language guards invoke the Rust extractor. The six edge tests take their own native probe; a WAL probe cannot stand in for that operation.

[File/symbol raw](scoped-file.json) versus [structured public observations](scoped-file-control.json). The latter cannot make a formatting mismatch pass. [Protected config and stale cases](scoped-config.json), [actual old-archive refusal, reindex repair and raw opt-in](scoped-config-control.json). [Scoped sync](scoped-sync.json) versus [corrected import controls](scoped-sync-control.json). Unbound identifiers may make the original assumption false. [Killed writer, independent reader and committed/uncommitted SQLite facts](scoped-wal-control.json). The two engines do not have the same edge metadata or named-index policy. All the above are independent of the four separately [compiler-qualified historical differences](whole-body-decision.json).

**580 distinct original declarations** have a whole-body pair. 798/2,915 have *any attributable pair*, which also includes much weaker fixture projections; 2,117 have none recorded. [Site-level census](vitest-inventory.json).

## Repository and code coverage

[81 paired fixture projects](source-truth.json): raw positive inclusion False, source-qualified True. [Changes versus e340f45](witness-delta.json): 0 lost, 0 gained. [Same public repository](public-graph.json): 1055 input files, Rust indexed 493; narrow grounded final gate True. [Real CLI/MCP plus sync/fresh](public-sync.json): True. Equal selected outcomes do not imply equal entire graphs.

Workspace: **439 passed, 0 failed, 0 ignored**. First-party workspace-only: 30,034/32,309 lines and 9,132/12,126 branches. Including real CLI observations: **30,267/32,309 lines, 9,343/12,126 branches**. Original-derived kernel shown separately: 15,379/17,283 lines and 4,379/6,162 branches. [Per-file counts](coverage-workspace-and-external.json), [verified line gaps](merged-line-gaps.json), [remaining region and branch gaps](uncovered.json). Generated grammar C, third-party libraries and non-Rust support utilities are not in the Rust measure. [Strict OpenSpec results](openspec.json).

To repeat, use the separate product and verifier revisions in the manifest, pinned upstream, and the per-profile commands in the verification directories. For scoped capture build cg-core examples query_syntax, watch_storage_probe, wal_recovery_probe and edge_identity_probe (`--features verification-probes`), cg-extract portable_body_probe, and cg-indexer observe_c_dispatch from the exact product. Use the actual prior e340f45 binary to seed the legacy configuration archive. Missing or unsupported operations are not successes. No hosted package was certified by this run.

**Integrity of execution:** The first overlapped Vitest run produced an incomplete 43/70 reporter and no report for sync. No outcome was inferred. The same candidate/verifier/input was replayed serially into new output, preserving the initial diagnostics. No incomplete reporter result was included as a successful body.

Three supplementary extraction-test functions at the later verifier revision also passed against the already built, unmodified product libraries. They include a mixed-syntax authored guard; this is not three more original behaviors or a change to the workspace total. [Separate source and log](supplemental-authored.json).

**Known real-project miss:** bench_text.rs:38 directly calls Store::open, but the port does not return this source-backed callee. The reference also makes an unrelated drop link at line 46 that the port correctly omits. [Same-file witnesses and both real CLI outputs](public-rust-associated-call.json). The green selected repository assertions do not clear this defect.

**Independent mutation replay:** [workspace](mutations.json) 19/19 named faults killed; [MCP adapter](adapter-mutations.json) 3/3. Each suite used the frozen product, a separate target and clean baselines. This is not exhaustive mutation coverage.
