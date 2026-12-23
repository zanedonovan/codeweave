# Phase 19 independent verification

**597 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **1224/1384 native invocations passed raw**. Of 160 nonpasses, 159 disagreed with a passing upstream assertion and 1 came from a preexisting conditional installer body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `5322e00c007f032464a4f9f633b98ff9dd9f481c`. **One historical authored watcher control regressed:** the identical [notification assertion](../../watch_storage/control.py) passed on .57, failed on .58 and still fails on this candidate. After an outside-hardlink edit, an unrelated notified batch no longer refreshes the edited source. [Same-file comparison and separate recovery control](p16-watch-legacy-comparison.json): an explicit full sync does refresh it and recovers the correct caller, not its decoy. In a [separate live watcher](p16-watch-controls.json), a directory removal forced full reconciliation and picked up the previously unobserved edit without restarting. The old expectation remains red; neither authored control is counted as a passing upstream body.

**A different historical assertion encoded a now-fixed limitation:** [paired replay script](header_replay.py). The [unchanged header probe](p17-header-legacy-comparison.json) required refusing a valid C++ `.h`. It passed on .58 and failed at that exact assertion on this source; [the current compiler and graph checks](p17-declarations-control.json) verify the newly supported header and that absent declarations do not become known calls. No raw case was reclassified.

All completed workspace and external profiles below belong to this exact candidate. [Prior independent snapshot](../3ca6d50/README.md).

| New original cohort | Native raw pass / attempted | Separate controls |
|---|---:|---|
| [Terraform declarations and project linking](p19-terraform.json) | 27/27 | [Current](p19-terraform-controls.json) vs [previous](p19-terraform-baseline.json) on dynamic module sources, adapter identity and same-line block collisions. No providers, state or infrastructure were executed. |
| [SCIP adapter, sync, persistence and derived links](p19-scip.json) | 12/24 | [Real compiler-produced TypeScript and JavaScript](p19-scip-producer.json), [old/new CLI, same-file revision upgrade and fresh readback](p19-scip-upgrade.json). Incorrect original offsets, metadata and unsupported callbacks remain raw differences. |
| [Include-ignored config and CLI index](p19-scope.json) | 14/20 | [Actual CLI](p19-scope-controls.json), [pinned-reader rollback and retry](p19-scope-atomic.json) and [previous graph/metadata divergence](p19-scope-atomic-baseline.json). Unknown database formats are not overwritten. |
| [Task context](p19-context.json) | 14/17 | Default retention is the only mode in this total. With explicit retention, 17/17 passed on the same declarations. The conditional at line 365 made 1 assertion in the original, 0 by default and 1 with retention; the default run did not get credit. [Actual CLI and stdio](p19-context-controls.json) checked positive and withheld source, response bounds and repository scope. |

[The existing 32 receiver invocations](p17-es-full.json) had 20/32 native passes. They are historical rows and are counted once, not as 32 new declarations. [PHP and both Scala compilers](p19-receiver-controls.json) and [C++ per-translation-unit declarations](p19-cpp-units.json) are separate evidence; the latter does not prove a linked program chose an inline definition across translation units.

The [complete selected case ledger](whole-parity-summary.json) includes 38 upstream-only invocations and 3 platform-unexecuted rows and 1 separate Linux early return (zero assertions, not a pass) in addition to the stated pairs. The [site-level attribution](phase19-inventory.json) now finds **1,346** unique original declarations with whole-body pairs and **1,458/2,920** with any directly linked evidence. **1,462** have none; five explicitly identified platform aliases are included in this universe.

On the [same 1296 earlier pairs](existing-profile-delta.json), the native raw count moved from 1152 to 1157: 5 prior miss(es) recovered, 0 prior pass(es) lost. The [local release-census diagnostic](p15-release-diagnostic.json) separately re-executed [47 sync cases](p18-release-sync.json), already in the whole-body ledger, on the same CLI. It also reran [19 navigation invocations from 13 disjoint declarations](p19-release-navigation.json). Its 395 distinct bounded declarations do not authorize a release.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,020 shared, 9 original-only and 7 Rust-only. Including edge-site and kind, 15,870 shared, 9,274 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,290 shared declarations and 1,568 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 42,284 / 46,639 | 43,397 / 46,639 |
| First-party branch outcomes, same scope | 12,618 / 17,356 | 13,184 / 17,356 |
| Upstream-derived kernel lines | 15,371 / 17,319 | 15,442 / 17,319 |
| Upstream-derived kernel branch outcomes | 4,353 / 6,188 | 4,438 / 6,188 |

[Coverage compared by Git blob and unchanged denominator](source-stable-coverage.json): exact first-party line and branch hit counts on source held constant are reported separately from newly measured, edited or differently instrumented files. **100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Mixed-version checks that run old binaries use isolated profiles; their success does not count as extra current-branch coverage. [Local verifier checks](p19-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 92 executable LLVM objects and 369 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 92/92 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase 13, phase 14, phase 15, [phase 16](../phase16_cohorts.py), [phase 17](../phase17_cohorts.py), [phase 18](../phase18_cohorts.py) and [phase 19](../phase19_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

## What improved on existing code?

First-party files with identical Git contents and an unchanged LLVM denominator: **lines 36,640 → 36,665 of 39,479 (+25)**, **branch outcomes 11,394 → 11,409 of 15,130 (+15)**. This compares counts, not branch identities. [Per-file before/after and separate changed/new-file partitions](source-stable-coverage.json).

Existing source families with outstanding LLVM branches (counts are per file; suggested tests are not claims of new evidence):
- `crates/indexer/src/route_candidates/rest/dsl.rs`: 29/76 branch outcomes unhit. Review remaining literal and namespace validation branches; these do not all disappear when the newly measured PHP/Rails variants pass.
- `crates/indexer/src/gin/syntax.rs`: 73/200 branch outcomes unhit. Compare a grouped formal accepted as more than one argument with a single parameter and an imported-type alias that must not publish the same route.
- `crates/indexer/src/rust_modules/manifest.rs`: 38/152 branch outcomes unhit. Pair an explicit Cargo target path with an out-of-root or ambiguous target; verify the compiler-selected source and the actual public graph.

REST DSL branch outcomes on the full mapper file: 28/76 previously, 47/76 now. Only counts meeting the exact source-and-denominator requirements above belong to the unchanged-file comparison.
On the [unchanged production prefix, matched by exact branch span and side](p19-rest-production-branches.json), coverage was **28 → 47 of 76 outcomes** (19 gained; 0 lost). The appended test module is excluded from that comparison.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
