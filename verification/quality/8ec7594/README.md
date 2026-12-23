# Phase 21 independent verification

**637 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **1410/1631 native invocations passed raw**. Of 221 nonpasses, 220 disagreed with a passing upstream assertion and 1 came from a preexisting conditional installer body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `8ec75944abf05fcb382c9fa89c34471a7f5f1b89`. **Three historical authored watcher controls remain red.** In the [unchanged notification control](../../watch_storage/control.py), an unrelated notified batch no longer refreshes an outside-hardlinked source. The [same-file comparison](p16-watch-legacy-comparison.json) shows that the old expectation passed on .57 and fails now; explicit full sync recovers the actual caller, not its decoy. [Two separate unchanged controls](p20-watch-input-comparison.json) passed again on .61 but now fail at watcher startup with an already-hardlinked `spannercg.json`. The current reader refuses that configuration; the old outside-only config repairs were not observed or credited. [A regular-config watcher](p20-watch-valid-controls.json) published the queued source change after the SQLite writer released its lock, with zero further checkout mutation events on the independent observer. When the single-link config was invalid, the prior graph remained readable; an explicitly observed in-checkout repair recovered the same process. The pinned reader stayed on its old revision. None of these authored cases adds an upstream-body pass.

**A different historical assertion encoded a now-fixed limitation:** [paired replay script](header_replay.py). The [unchanged header probe](p17-header-legacy-comparison.json) required refusing a valid C++ `.h`. It passed on .58 and failed at that exact assertion on this source; [the current compiler and graph checks](p17-declarations-control.json) verify the newly supported header and that absent declarations do not become known calls. No raw case was reclassified.

The [original .62 workspace failure](../1d7cc11/README.md) remains recorded (617/618 after its separate out-of-space attempt). Only its test contract and documentation changed before [the final .62 verification](../94abbb4/README.md). Neither the old failed assertion nor its correction adds an upstream-body pass here.

| Newly replayed original cohorts | Native raw pass / attempted | Independent observations |
|---|---:|---|
| [Lua, Luau, R and Solidity](p21-script.json) | 32/33 | [CLI import evidence](p21-script-controls.json) vs [prior product](p21-script-baseline.json); source navigation is not a loader runtime. |
| [PHP members and includes](p21-php.json) | 17/19 | One additional upstream mock-only confidence case was unpaired, not passed. [PHP runtime and CLI](p21-php-controls.json) distinguish the declared candidate from actual dispatch; [unchanged-source .62 migration](p21-php-upgrade.json) compares fresh and warm graphs. |
| [Frameworks and Swift](p21-framework.json) | 13/24 | [Runtime metadata](p21-framework-runtime.json) and [public archive](p21-framework-controls.json) separately; no server or Apple device qualification. |
| [Store foundation and pipeline](p21-foundation.json) | 11/24 | [Real CLI/Git and archive observations](p21-foundation-controls.json). |
| [Prompt intent and segment vocabulary](p21-prompt.json) | 27/27 | [Local stdin and read-only database](p21-prompt-controls.json); no unrequested install or default tool grant. |

The five panels select 128 distinct declarations/380 static expectation sites; only 127 had paired runtime observations. Sixteen previously had weaker links. The [17-case task-context panel](p19-context.json) still checks literal positive assertion counts for the conditional on line 365.

The [complete selected case ledger](whole-parity-summary.json) includes 39 upstream-only invocations and 3 platform-unexecuted rows and 1 separate Linux early return (zero assertions, not a pass) in addition to the stated pairs. The [site-level attribution](phase21-inventory.json) now finds **1,593** unique original declarations with whole-body pairs and **1,689/2,920** with any directly linked evidence. **1,231** have none; five explicitly identified platform aliases are included in this universe.

On the [same 1504 earlier pairs](existing-profile-delta.json), the native raw count moved from 1310 to 1310: 0 prior miss(es) recovered, 0 prior pass(es) lost. The [local release-census diagnostic](p15-release-diagnostic.json) separately re-executed [47 sync cases](p18-release-sync.json), already in the whole-body ledger, on the same CLI. It also reran [19 navigation invocations from 13 disjoint declarations](p19-release-navigation.json). Its 395 distinct bounded declarations do not authorize a release.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,002 shared, 27 original-only and 7 Rust-only. Including edge-site and kind, 15,866 shared, 9,278 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,272 shared declarations and 1,548 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 46,092 / 50,925 | 47,275 / 50,925 |
| First-party branch outcomes, same scope | 13,801 / 19,096 | 14,446 / 19,096 |
| Upstream-derived kernel lines | 15,393 / 17,339 | 15,464 / 17,339 |
| Upstream-derived kernel branch outcomes | 4,362 / 6,196 | 4,448 / 6,196 |

[Coverage compared by Git blob and unchanged denominator](source-stable-coverage.json): exact first-party line and branch hit counts on source held constant are reported separately from newly measured, edited or differently instrumented files. **100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Mixed-version checks that run old binaries use isolated profiles; their success does not count as extra current-branch coverage. [Local verifier checks](p20-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 97 executable LLVM objects and 396 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 102/102 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

The [reference-lane retry](clean-external-restart.json) records an initial driver exit after public-sync. The preliminary external profile was isolated, and all early external groups ran again with a fresh profile before the remaining lanes; no preliminary profile or extra invocation was credited. The [telemetry observer restart](storage-witness.json) also preserves the initial sample and explicitly identifies the gap during helper compilation.

The [per-filesystem watermarks](p21-volumes.json) distinguish space available to this process from capacity, and retain inodes and target devices. The [small two-location pilot](p21-profile-location-pilot.json) is separate from the full coverage export.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase 13, phase 14, phase 15, [phase 16](../phase16_cohorts.py), [phase 17](../phase17_cohorts.py), [phase 18](../phase18_cohorts.py) and [phase 19](../phase19_cohorts.py) and [phase 20](../phase20_cohorts.py) and [phase 21](../phase21_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

## What improved on existing code?

First-party files with identical Git contents and an unchanged LLVM denominator: **lines 41,162 → 41,172 of 44,365 (+10)**, **branch outcomes 12,743 → 12,750 of 16,862 (+7)**. This compares counts, not branch identities. [Per-file before/after and separate changed/new-file partitions](source-stable-coverage.json).

Existing source families with outstanding LLVM branches (counts are per file; suggested tests are not claims of new evidence):
- `crates/indexer/src/route_candidates/rest/dsl.rs`: 29/76 branch outcomes unhit. Review remaining literal and namespace validation branches; these do not all disappear when the newly measured PHP/Rails variants pass.
- `crates/indexer/src/gin/syntax.rs`: 73/200 branch outcomes unhit. Compare a grouped formal accepted as more than one argument with a single parameter and an imported-type alias that must not publish the same route.
- `crates/indexer/src/rust_modules/manifest.rs`: 38/152 branch outcomes unhit. Pair an explicit Cargo target path with an out-of-root or ambiguous target; verify the compiler-selected source and the actual public graph.

The [additional matched span/side comparison](matched-branch-spans.json) found **7 newly hit and 0 no longer hit** first-party outcomes among 12,816 exactly matched branch sides in 187 byte-identical files. Its comparison domain is smaller than the full raw export; metrics from changed files or unmatched spans are not added to it.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
