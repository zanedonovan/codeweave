# Frozen c84f566: behavioral acceptance

[Exact binary, test names and receipt checksums](manifest.json). On Linux x86_64, all **297 workspace tests** passed with none ignored. The result is **not parity, production certification, or 100% coverage**.

| Exact same executable | Result |
|---|---|
| [45 reference synthesis projects](synthesis-all-static.json) | 45 indexed; 72/75 original labelled endpoint pairs. All three omissions have [source-reviewed original/repaired controls](adjudicated.json). |
| [22 framework integrations](framework-integrations.json) | 21 indexed; 31/42 cross-file, 4/4 outgoing route, 3/9 original labelled pairs. The Kotlin same-class-name-across-packages fixture still fails to index. Previous release had 15/42 and 0/9. |
| [14 app/native fixtures](native-and-app.json) | 14 indexed; 15/25 cross-file, 1/1 route, 4/14 original labelled pairs. Previous snapshot had 8/25, 0/1 and 0/14. Android/iOS applications were not launched. |
| [81 before/after scenarios](witness-delta.json) | 31 newly retained reference witness/domain combinations, **zero previously matched combinations lost**; exact same-case inputs and reference pairs. Domains overlap: not 31 distinct program relations. |
| [Source decision](source-truth.json) | Raw reference gate fails. Removing only the three pinned, separately tested omissions still leaves **25 case/domain failure conditions**. |
| [48 files in 20-language independent corpus](polyglot.json) | All 1,293 natural declaration spans match. 1,582 edge sites in both, 235 original-only, 25 Rust-only; 74/162 call sites match, one Rust-only. No observed change on this corpus. Neither engine is the ground truth. |
| [Whole public-code indexing and queries](public-graph.json) | Both index the full 1,055 tracked-file tree and unchanged core subtree. On the full tree they share 8,023 declaration spans and 368 exact cross-file call sites out of 6,619 in the original. Match count is not recall. Rust misses explicit imported calls to `graph::walk` and an actually dependent `graph_store.rs` integration test; original falsely associates string replacement with `Store::replace`. Strict semantic gate **fails**. |
| [Real CLI/MCP and incremental-vs-fresh](public-sync.json) | On complete public project: queries through CLI and real stdio MCP before and after a source edit; both engines retract the old symbol, find the new definition and agree with their own independent fresh rebuild. No cross-engine equivalence implied. |
| [Whole upstream CLI assertions](cli-assertions.json) | All eight cases in three original test files replayed: original 8/8, Rust 2/8, same as previous baseline. Default source retention, rendering, JSON shape and absolute-path semantics differ. See [case-linked Vitest inventory](vitest-inventory.json) for the broader scope. |

## Coverage

| Instrumented Rust scope | Workspace only: lines; branch outcomes | Workspace + external exercises: lines; branch outcomes |
|---|---|---|
| First-party, excluding five separate test-only modules | 20,383/22,000; 6,014/7,948 | **20,568/22,000; 6,181/7,948** |
| First-party historical grouping including those modules | 21,708/23,333; 6,028/7,962 | 21,893/23,333; 6,195/7,962 |
| Reference-derived Rust kernel | 15,250/17,263; 4,281/6,152 | 15,304/17,263; 4,340/6,152 |

[Workspace-only](coverage-workspace.json) · [combined coverage](coverage-workspace-and-external.json) · [external CLI only, production binary, its own denominator](coverage-runtime-binary.json) · [per-file uncovered outcomes](uncovered.json). The 100% gate is **red**. Do not equate exact E2E graph assertions with exercised Rust branches; also do not count source code text as executable. The combined denominator includes embedded test blocks; single-runtime coverage does not quietly replace it.

Next targets with observable consequences: Rust nested imports and crate re-exports (known missed direct calls and test impact); complete original CLI text/JSON/absolute-path predicates; Kotlin input refusal independently from package-name disambiguation; remaining Go gRPC and mobile/event controls. Treat upstream behavior and source truth separately; do not make a green gate by adding undocumented exceptions.

[19 selected workspace faults](mutations.json) and [three transport faults](adapter-mutations.json): 22 compiled and were killed by named tests; zero survivors, timeouts, unviable or missing anchors. Independent clean targets and green controls. This does not imply a whole-program mutation score of 100%.
