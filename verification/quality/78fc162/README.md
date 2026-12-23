# Phase 17 independent verification

**552 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **1091/1215 native invocations passed raw**. Of 124 nonpasses, 123 disagreed with a passing upstream assertion and 1 came from a preexisting conditional installer body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `78fc1627bdc9aa6c3a4be1597c9ebc1cc5b8aa3a`. **One historical authored watcher control regressed:** the identical [notification assertion](../../watch_storage/control.py) passed on .57, failed on .58 and still fails on this candidate. After an outside-hardlink edit, an unrelated notified batch no longer refreshes the edited source. [Same-file comparison and separate recovery control](p16-watch-legacy-comparison.json): an explicit full sync does refresh it and recovers the correct caller, not its decoy. In a [separate live watcher](p16-watch-controls.json), a directory removal forced full reconciliation and picked up the previously unobserved edit without restarting. The old expectation remains red; neither authored control is counted as a passing upstream body.

**A different historical assertion encoded a now-fixed limitation:** [paired replay script](header_replay.py). The [unchanged header probe](p17-header-legacy-comparison.json) required refusing a valid C++ `.h`. It passed on .58 and failed at that exact assertion on this source; [the current compiler and graph checks](p17-declarations-control.json) verify the newly supported header and that absent declarations do not become known calls. No raw case was reclassified.

We kept the [previous snapshot](../14659ce/README.md) separate. Coverage below is for this exact source only.

| New original cohort | Native raw pass / attempted | Evidence level |
|---|---:|---|
| [Same-name receivers](p17-es.json) | 1/3 | [Full 32-row replay](p17-es-full.json) includes 29 prior runtime cases on nine prior declarations; they are checked against the separate historical-profile replay, not added a second time. [TypeScript checker, SDK and public CLI](p17-es-control.json). |
| [ArkTS, Scala and project indexing](p17-declarations.json) | 46/48 | 38 source extraction and 10 published project operations. [Real Scala and C++ source/compiler controls](p17-declarations-control.json) are separate from the unchanged suites. |
| [Drupal syntax and route lookup](p17-drupal.json) | 27/30 | Distinguishes syntax-only results from verified route-to-method references. [Actual PHP, YAML and public CLI](p17-drupal-control.json); not a deployed Drupal execution. |
| [Local checkout, archive and test paths](p17-corpus.json) | 19/19 | Two further declarations have no credited observations on Linux: Windows-only and early return. [Native controls](p17-corpus-control.json). |
| [Context ranking and adaptive explore](p17-context.json) | 12/21 | Native response is JSON, not upstream Markdown. [Actual retained path, call sites, confidence and presentation controls](p17-context-control.json) are separately measured. |

Across the five cohorts, 105/121 newly applicable unchanged invocations passed raw.

The [complete selected case ledger](whole-parity-summary.json) includes 31 upstream-only invocations and 3 platform-unexecuted rows and 1 separate Linux early return (zero assertions, not a pass) in addition to the stated pairs. The [site-level attribution](phase17-inventory.json) now finds **1,177** unique original declarations with whole-body pairs and **1,303/2,920** with any directly linked evidence. **1,617** have none; five explicitly identified platform aliases are included in this universe.

On the [same 1094 earlier pairs](existing-profile-delta.json), the native raw count moved from 982 to 986: four previous misses now passed, and no previous pass was lost. The [full release census diagnostic](p15-release-diagnostic.json) is not hosted release certification and remains closed.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,021 shared, 8 original-only and 7 Rust-only. Including edge-site and kind, 15,870 shared, 9,274 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,291 shared declarations and 1,569 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 39,197 / 43,049 | 40,026 / 43,049 |
| First-party branch outcomes, same scope | 11,819 / 16,146 | 12,264 / 16,146 |
| Upstream-derived kernel lines | 15,335 / 17,283 | 15,403 / 17,283 |
| Upstream-derived kernel branch outcomes | 4,333 / 6,162 | 4,407 / 6,162 |

**100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). The mixed-version Spring/Gin and Drupal controls ran successfully with their profiles excluded. [Local verifier checks](p17-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 89 executable LLVM objects and 341 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 78/78 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase13, phase14, phase15, [phase16](../phase16_cohorts.py) and [phase17](../phase17_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
