# Phase 12: graph traversal, scoped navigation and value references

Local immutable product `170365436dbbdbf2e9143792271c756013b5a3f3`, [original 0be8aa41994d](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b). Exact artifact hashes, raw exit codes and workspace results: [manifest](manifest.json). **This is not full upstream equivalence, 100% Rust coverage or release qualification. No token benchmark was run.**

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
| declared-graph | 32 | 32 | 32 |
| declared-java | 3 | 3 | 3 |
| declared-bindings | 49 | 49 | 47 |
| declared-navigation | 19 | 19 | 15 |
| **Total** | **688** | **687** | **632** |

[Scopes, raw failures and omitted transports](whole-parity-summary.json). The direct installer sequence is counted once; its optional prepared sequence is separate. Seventeen original renderer bodies and nine original provider-mock bodies never exercised the Rust operation and do not enter the 688. One installer row ran without an assertion in the original. The 15 C callback cases use real SQLite facts for fourteen and a second real, explicit read-only SDK scan for one; the sixteen source-language guards invoke the Rust extractor. The six edge tests take their own native probe; a WAL probe cannot stand in for that operation.

The 103 newly replayed cases yield 97 distinct declarations in these four profiles: seven path spellings are produced by one declaration, and five of the graph declarations had already been measured. Thus these runs add 92 distinct whole-body declarations rather than 103. [32 graph/SDK cases](declared-graph.json) include shape assertions, not a proof of all graph algorithms; see [additional directed and bounded controls](declared-graph-controls.json). [Java possible-virtual](declared-java-controls.json) is different from the one real implementation selected by the JVM. [Read-only upgrade and warm reindex](declared-java-upgrade.json) use a genuine d8374bd archive. [Callbacks and constant reads](declared-bindings.json), [C and PHP controls](declared-binding-controls.json), [cold/warm policy transitions](declared-bindings-policy.json), [scoped paths and same-name navigation](declared-navigation.json), [public SDK/CLI](declared-navigation-controls.json) and [TypeScript checker vs indexed sites](declared-ts-checker.json) preserve source truth separately from formatting differences or inferred runtime dispatch.

[File/symbol raw](scoped-file.json) versus [structured public observations](scoped-file-control.json). The latter cannot make a formatting mismatch pass. [Protected config and stale cases](scoped-config.json), [actual old-archive refusal, reindex repair and raw opt-in](scoped-config-control.json). [Scoped sync](scoped-sync.json) versus [corrected import controls](scoped-sync-control.json). Unbound identifiers may make the original assumption false. [Killed writer, independent reader and committed/uncommitted SQLite facts](scoped-wal-control.json). The two engines do not have the same edge metadata or named-index policy. All the above are independent of the four separately [compiler-qualified historical differences](whole-body-decision.json).

**672 distinct original declarations** have a whole-body pair. 890/2,915 have *any attributable pair*, which also includes much weaker fixture projections; 2,025 have none recorded. [Site-level census](vitest-inventory.json).

## Repository and code coverage

[81 paired fixture projects](source-truth.json): raw positive inclusion False, source-qualified True. [Changes versus d8374bd](witness-delta.json): 0 lost, 0 gained. [Same public repository](public-graph.json): 1055 input files, Rust indexed 493; narrow grounded final gate True. [Real CLI/MCP plus sync/fresh](public-sync.json): True. Equal selected outcomes do not imply equal entire graphs. [Independent pinned example using both public callees commands and stored natural site identity](public-rust-associated-call.json): the separately measured Store::open site and the unrelated Reset::drop decoy are not inferred from aggregate overlap.

Workspace: **461 passed, 0 failed, 0 ignored**. First-party workspace-only: 31,393/33,856 lines and 9,547/12,698 branches. Including real CLI observations: **31,742/33,856 lines, 9,810/12,698 branches**. Original-derived kernel shown separately: 15,401/17,283 lines and 4,404/6,162 branches. [Per-file counts](coverage-workspace-and-external.json), [matched denominators and ranked gaps in touched files](coverage-integrity.json), [proof that the historical migration binary was excluded from combined profiling](profile-identities.json), [verified line gaps](merged-line-gaps.json), [remaining region and branch gaps](uncovered.json). Generated grammar C, third-party libraries and non-Rust support utilities are not in the Rust measure. [Strict OpenSpec results](openspec.json).

To repeat, use the separate product and verifier revisions in the manifest, pinned upstream, and the per-profile commands in the verification directories. For scoped capture build cg-core examples query_syntax, watch_storage_probe, wal_recovery_probe edge_identity_probe and graph_query_probe (`--features verification-probes`), cg-extract portable_body_probe, and cg-indexer observe_c_dispatch from the exact product. Use the actual prior e340f45 binary to seed the legacy configuration archive and d8374bd for the Java dispatch schema upgrade. Missing or unsupported operations are not successes. No hosted package was certified by this run.
