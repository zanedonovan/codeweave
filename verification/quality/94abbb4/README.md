# Phase 20 independent verification

**618 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **1310/1504 native invocations passed raw**. Of 194 nonpasses, 193 disagreed with a passing upstream assertion and 1 came from a preexisting conditional installer body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `94abbb49374b1f8b5442ea02f512cca80be43534`. **Three historical authored watcher controls remain red.** In the [unchanged notification control](../../watch_storage/control.py), an unrelated notified batch no longer refreshes an outside-hardlinked source. The [same-file comparison](p16-watch-legacy-comparison.json) shows that the old expectation passed on .57 and fails now; explicit full sync recovers the actual caller, not its decoy. [Two separate unchanged controls](p20-watch-input-comparison.json) passed again on .61 but now fail at watcher startup with an already-hardlinked `spannercg.json`. The current reader refuses that configuration; the old outside-only config repairs were not observed or credited. [A regular-config watcher](p20-watch-valid-controls.json) published the queued source change after the SQLite writer released its lock, with zero further checkout mutation events on the independent observer. When the single-link config was invalid, the prior graph remained readable; an explicitly observed in-checkout repair recovered the same process. The pinned reader stayed on its old revision. None of these authored cases adds an upstream-body pass.

**A different historical assertion encoded a now-fixed limitation:** [paired replay script](header_replay.py). The [unchanged header probe](p17-header-legacy-comparison.json) required refusing a valid C++ `.h`. It passed on .58 and failed at that exact assertion on this source; [the current compiler and graph checks](p17-declarations-control.json) verify the newly supported header and that absent declarations do not become known calls. No raw case was reclassified.

The [first workspace attempt and same-object replay](../1d7cc11/README.md) remain red. Only one crate test changed between the two trees; no production source or Cargo lockfile changed. The new selector test distinguishes absent settings from a linked file, and the [public control](p20-policy-selector.json) checks both failure modes, retention of the old graph and repair. This workspace and all external measurements were rebuilt from the corrected test snapshot, without old profiles. [Prior independent snapshot](../5322e00/README.md).

| New original cohort | Native raw pass / attempted | Separate controls |
|---|---:|---|
| [CFML declarations and navigation](p20-cfml.json) | 31/40 | [Real CLI controls](p20-cfml-controls.json), separately from the syntax API. No CFML program was executed. |
| [C-family include resolution](p20-headers.json) | 9/13 | Eight original predicates, one extraction, three filesystem cases, one actual graph case. [Compiler dependency checks](p20-headers-controls.json) are separate. |
| [React Native, Expo and Fabric](p20-mobile.json) | 13/22 | [Covered imports and producer readback](p20-mobile-controls.json). Syntax is not a mobile deployment. |
| [Checkout include, exclude and extension policy](p20-policy.json) | 14/24 | [Real config and warm-index controls](p20-policy-controls.json) distinguish failed reads from a successful empty policy. |
| [Identifier segments and natural-language retrieval](p20-search.json) | 18/21 | Native mode is default retention; explicit retention had 18/21 and is not counted twice. [Public queries](p20-search-controls.json) run separately from the lexer. |

Two counterexamples matter beyond the pass counts. With retention off, the [earlier CLI](p20-cfml-baseline.json) attributed a chained CFML call to an unrelated local member; the [same input on this candidate](p20-cfml-controls.json) no longer does. A [development regression](../../identifier_retrieval/search-provisional.json) lost a real class when its matching search term was after twelve name segments. The [independent same-input replay](p20-search-compat.json) finds it with both the previous frozen CLI and this candidate, without dropping the twelve decoys or ignoring the query’s kind filter. [Archive upgrade](p20-search-upgrade.json) verifies stored postings separately.

The five new panels have 120 distinct source declarations and 220 static expectation sites, not 220 unconditional runtime assertions. [Historical SCIP adapter, sync and persistence rows](p19-scip.json), including source line 275, are in the previous denominator. The [17-case task-context panel](p19-context.json) records 1/0/1 runtime assertions on its original/default/retained conditional instead of counting a vacuous pass.

The [complete selected case ledger](whole-parity-summary.json) includes 38 upstream-only invocations and 3 platform-unexecuted rows and 1 separate Linux early return (zero assertions, not a pass) in addition to the stated pairs. The [site-level attribution](phase20-inventory.json) now finds **1,466** unique original declarations with whole-body pairs and **1,578/2,920** with any directly linked evidence. **1,342** have none; five explicitly identified platform aliases are included in this universe.

On the [same 1384 earlier pairs](existing-profile-delta.json), the native raw count moved from 1224 to 1225: 1 prior miss(es) recovered, 0 prior pass(es) lost. The [local release-census diagnostic](p15-release-diagnostic.json) separately re-executed [47 sync cases](p18-release-sync.json), already in the whole-body ledger, on the same CLI. It also reran [19 navigation invocations from 13 disjoint declarations](p19-release-navigation.json). Its 395 distinct bounded declarations do not authorize a release.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,020 shared, 9 original-only and 7 Rust-only. Including edge-site and kind, 15,886 shared, 9,258 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,290 shared declarations and 1,568 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 43,871 / 48,491 | 45,022 / 48,491 |
| First-party branch outcomes, same scope | 13,072 / 18,034 | 13,689 / 18,034 |
| Upstream-derived kernel lines | 15,373 / 17,319 | 15,444 / 17,319 |
| Upstream-derived kernel branch outcomes | 4,354 / 6,188 | 4,440 / 6,188 |

[Coverage compared by Git blob and unchanged denominator](source-stable-coverage.json): exact first-party line and branch hit counts on source held constant are reported separately from newly measured, edited or differently instrumented files. **100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Mixed-version checks that run old binaries use isolated profiles; their success does not count as extra current-branch coverage. [Local verifier checks](p20-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 95 executable LLVM objects and 383 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 97/97 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase 13, phase 14, phase 15, [phase 16](../phase16_cohorts.py), [phase 17](../phase17_cohorts.py), [phase 18](../phase18_cohorts.py) and [phase 19](../phase19_cohorts.py) and [phase 20](../phase20_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

## What improved on existing code?

First-party files with identical Git contents and an unchanged LLVM denominator: **lines 37,816 → 37,836 of 40,793 (+20)**, **branch outcomes 11,667 → 11,686 of 15,514 (+19)**. This compares counts, not branch identities. [Per-file before/after and separate changed/new-file partitions](source-stable-coverage.json).

Existing source families with outstanding LLVM branches (counts are per file; suggested tests are not claims of new evidence):
- `crates/indexer/src/route_candidates/rest/dsl.rs`: 29/76 branch outcomes unhit. Review remaining literal and namespace validation branches; these do not all disappear when the newly measured PHP/Rails variants pass.
- `crates/indexer/src/gin/syntax.rs`: 73/200 branch outcomes unhit. Compare a grouped formal accepted as more than one argument with a single parameter and an imported-type alias that must not publish the same route.
- `crates/indexer/src/rust_modules/manifest.rs`: 38/152 branch outcomes unhit. Pair an explicit Cargo target path with an out-of-root or ambiguous target; verify the compiler-selected source and the actual public graph.

The [additional matched span/side comparison](matched-branch-spans.json) found **15 newly hit and 1 no longer hit** first-party outcomes among 12,028 exactly matched branch sides in 176 byte-identical files. Its comparison domain is smaller than the full raw export; metrics from changed files or unmatched spans are not added to it.

Of those matched sides, 11 newly hit outcomes occur in unchanged Android event extraction; one side no longer hit occurs in unchanged client-config handling. Neither count proves all paths in that code are correct.

The [compiler-control input diagnostic](p20-mobile-tool-input.json) retains one rejected run with a mismatched installed TypeScript. The unchanged verifier was rerun with the locked 6.0.3 compiler; the earlier attempt was not credited.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
