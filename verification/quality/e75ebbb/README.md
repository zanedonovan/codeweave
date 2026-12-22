# Frozen e75ebbb: what passed and what did not

The Linux x86_64 workspace passed **322/322 tests** (none ignored). The [manifest](manifest.json) identifies the detached source commit, executable digest and exact test names. **The bounded public-repository acceptance now passes. Full reference parity and 100% Rust coverage do not.** No token or speed comparison was run.

| Independent check | Result |
|---|---|
| [Public Git project with both actual CLIs](public-graph.json) | Same unmodified Codeweave `f8a0bbf`: full 1,055 tracked files (493 indexed by each) and a 25-file core subtree (20 indexed). Both real imported `graph::walk` call sites are found in both scopes. Rust no longer misses the integration test importing `Store` at line 1 and calling `Store::memory` at line 52; the false string→`Store::replace` call stays absent. Full candidate test lists: original 43, port 32; scoped, both seven. |
| [Graph overlap on that project](public-graph.json) | 8,023 matching full-tree declaration spans. Exact cross-file call sites: full 663/6,619 reference sites (previously 368); core 14/209 (previously five). The reference has false edges: these fractions describe agreement, **not ground-truth recall**. The stricter impact-receipt runner is from `14659f6`; the [in-snapshot runner](public-graph-frozen-runner.json) also passed. |
| [Real CLI/MCP plus incremental edit](public-sync.json) | Before/after public CLI and real stdio MCP. Two private copies per engine; renaming a real definition and its use retracts the old identity. Each engine's complete normalized post-sync file/symbol/edge multiset matches its own fresh rebuild. Cross-engine multiset equality is not claimed. |
| [Raw original predicates](cli-assertions.json) and [explicit local checkout](cli-explicit.json) | Eight literal original CLI cases (three suites): reference **8/8**, native default Rust **2/8**, opted-in local Rust with `-p` **8/8**. Default source retention and remote reader authority have not been weakened. [Three checkout-authority faults](checkout-authority.json) were independently injected and killed on this snapshot. |
| [81 before/after witness projects](witness-delta.json) | Against `c84f566`, six newly matched reference/domain pairs and zero lost. [Synthesis](synthesis-all-static.json): all 45 indexed; 72/75 original labelled relations. [Frameworks](framework-integrations.json): all 22 indexed; 35/42 cross-file, 5/9 labelled, 4/4 outgoing routes (previously 31/42, 3/9, 4/4). [Native/app](native-and-app.json): all 14 indexed; 15/25 cross-file, 4/14 labelled, 1/1 routes. Domains overlap. |
| [Source decision](source-truth.json) | After the three predeclared, separately [controlled](public-cli-controls.json) source exceptions, **23 domain failure conditions** remain. [Source review of all 18 distinct missing reference pairs across 13 cases](RESIDUALS.md) separates wrong package, wrong edge kind, unproved runtime binding and true navigation gaps. No new release exceptions are granted here. |
| [Kotlin package identity](package-identity.json) | Original four-file source, no newline edits: the port indexes all four and matches six source-grounded pairs; upstream selects Alpha twice despite CallerB importing Beta. The port flags two conservatively recovered files. This is not Kotlin classpath coverage. |
| [48-source polyglot corpus](polyglot.json) | All 1,293 natural declaration spans match. 1,582 edge sites in both, 235 original-only, 25 Rust-only; 74/162 call sites overlap, one port-only. All ten hand-labelled positive and none of five negative symbol pairs in port. No coverage extrapolation. |

[Original test inventory](vitest-inventory.json): 2,915 pinned static Vitest declaration sites in 227 files; 381 sites in 43 files linked to a paired observation, 2,534 without one. A projected graph or parser result is not all assertions in the original case. The two CLI modes replay the same eight cases, not 16 different tests.

## Coverage, not parity

| Instrumented Rust | Workspace only: lines; branch outcomes | Workspace plus external CLI exercises: lines; branch outcomes |
|---|---|---|
| First-party without five separate test-only modules | 21,993/23,768; 6,511/8,628 | **22,170/23,768; 6,670/8,628** |
| First-party historical grouping including separate test modules | 23,318/25,101; 6,525/8,642 | 23,495/25,101; 6,684/8,642 |
| Reference-derived Rust kernel | 15,257/17,266; 4,289/6,154 | 15,308/17,266; 4,344/6,154 |

[Workspace-only](coverage-workspace.json) · [combined coverage](coverage-workspace-and-external.json) · [production executable, external runs only](coverage-runtime-binary.json) · [per-file gaps](uncovered.json).
First-party combined still has **1,598 unhit lines and 1,958 unhit branch outcomes**. Generated C grammars, dependencies and non-Rust utilities are outside these denominators. Five tracked Rust files have no instrumentable export (two declaration-only modules and three source fixtures). Embedded test blocks remain in the workspace grouping; the separate external production-binary report does not replace it.

[19 selected workspace faults](mutations.json) and [three SDK adapter faults](adapter-mutations.json) were independently injected into the frozen source: all 22 compiled and triggered named test failures, zero survivors, timeouts or unviable faults. The [three additional checkout-authority faults](checkout-authority.json) were run separately. These are selected tests, not whole-code mutation adequacy.

In the **separate [Rust resolver fault family](rust-module-mutations.json)**, six of seven were killed by the original e75ebbb tests. The “choose the first ambiguous module” fault **survived**: both declarations were private, so declining them did not actually exercise the ambiguity guard. With both declarations public and a positive control after deleting one file, the [isolated follow-up](rust-module-test-followup.json) killed that exact mutation. Production source was unchanged. Do not retroactively label the original result 7/7.
