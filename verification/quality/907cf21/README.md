# Phase 22 independent verification

**659 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **1539/1799 native invocations passed raw**. Of 260 nonpasses, 259 disagreed with a passing upstream assertion and 1 came from a preexisting conditional installer body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `907cf21d8d668fb076bad9a60ded605792638caf`. **Three historical authored watcher controls remain red.** In the [unchanged notification control](../../watch_storage/control.py), an unrelated notified batch no longer refreshes an outside-hardlinked source. The [same-file comparison](p16-watch-legacy-comparison.json) shows that the old expectation passed on .57 and fails now; explicit full sync recovers the actual caller, not its decoy. [Two separate unchanged controls](p20-watch-input-comparison.json) passed again on .61 but now fail at watcher startup with an already-hardlinked `spannercg.json`. The current reader refuses that configuration; the old outside-only config repairs were not observed or credited. [A regular-config watcher](p20-watch-valid-controls.json) published the queued source change after the SQLite writer released its lock, with zero further checkout mutation events on the independent observer. When the single-link config was invalid, the prior graph remained readable; an explicitly observed in-checkout repair recovered the same process. The pinned reader stayed on its old revision. None of these authored cases adds an upstream-body pass.

**A different historical assertion encoded a now-fixed limitation:** [paired replay script](header_replay.py). The [unchanged header probe](p17-header-legacy-comparison.json) required refusing a valid C++ `.h`. It passed on .58 and failed at that exact assertion on this source; [the current compiler and graph checks](p17-declarations-control.json) verify the newly supported header and that absent declarations do not become known calls. No raw case was reclassified.

The [original .64 clean-space workspace run](../238c6e6-rejected/README.md) genuinely failed one unchanged assertion (657/658); a separate earlier attempt ran out of disk and was discarded. This new subject restores the exact terminal Go generated suffix; [the .64 CLI](p22-go-role-baseline.json) and [this CLI](p22-go-role-current.json) show the role and SQL ranking contrast with both files still indexed. [On the same five-file archive](p22-go-role-upgrade.json), the new reader already ranks the handwritten declaration first before reindexing; the new epoch republishes once, a second sync is a no-op, and fresh equals warm. The test expectation was not changed. Neither .64 run supplied any profile or raw outcome here.

The [original .62 workspace failure](../1d7cc11/README.md) remains recorded (617/618 after its separate out-of-space attempt). Only its test contract and documentation changed before [the final .62 verification](../94abbb4/README.md). Neither the old failed assertion nor its correction adds an upstream-body pass here.

| Newly replayed original cohorts | Native raw pass / attempted | Independent observations |
|---|---:|---|
| [Comment masks and Liquid](p22-extract.json) | 69/69 | 27 declarations; 44 literal fixture invocations across two of them. |
| [Import lookup](p22-index.json) | 20/22 | Separate actual project navigation from logical catalog/source observations. |
| [Frameworks and mobile](p22-framework.json) | 11/23 | Native metadata and possible source links are not runtime delivery. |
| [Corpus census](p22-store.json) | 24/31 | The eight literal environment inputs on one declaration count as eight actual case invocations, not eight distinct declarations. |
| [MCP scope and limits](p22-mcp.json) | 5/23 | Actual protocol and tool results, no mock success or implicit indexing. |

The five panels select 119 distinct declarations/336 static expect sites. Eighteen of those declarations previously had weaker links. The [17-case task-context panel](p19-context.json) still checks literal positive assertion counts for the conditional on line 365.

The [complete selected case ledger](whole-parity-summary.json) includes 39 upstream-only invocations and 3 platform-unexecuted rows and 1 separate Linux early return (zero assertions, not a pass) in addition to the stated pairs. The [site-level attribution](phase22-inventory.json) now finds **1,712** unique original declarations with whole-body pairs and **1,790/2,920** with any directly linked evidence. **1,130** have none; five explicitly identified platform aliases are included in this universe.

On the [same 1631 earlier pairs](existing-profile-delta.json), the native raw count moved from 1410 to 1410: 0 prior miss(es) recovered, 0 prior pass(es) lost. The [local release-census diagnostic](p15-release-diagnostic.json) separately re-executed [47 sync cases](p18-release-sync.json), already in the whole-body ledger, on the same CLI. It also reran [19 navigation invocations from 13 disjoint declarations](p19-release-navigation.json). Its 395 distinct bounded declarations do not authorize a release.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,002 shared, 27 original-only and 7 Rust-only. Including edge-site and kind, 15,866 shared, 9,278 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,272 shared declarations and 1,548 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 47,683 / 52,668 | 48,912 / 52,668 |
| First-party branch outcomes, same scope | 14,334 / 19,844 | 14,996 / 19,844 |
| Upstream-derived kernel lines | 15,413 / 17,355 | 15,480 / 17,355 |
| Upstream-derived kernel branch outcomes | 4,367 / 6,200 | 4,449 / 6,200 |

[Coverage compared by Git blob and unchanged denominator](source-stable-coverage.json): exact first-party line and branch hit counts on source held constant are reported separately from newly measured, edited or differently instrumented files. **100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Mixed-version checks that run old binaries use isolated profiles; their success does not count as extra current-branch coverage. [Local verifier checks](p20-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 100 executable LLVM objects and 410 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 109/109 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

The previous [.63 driver interruption](../8ec7594/clean-external-restart.json) and its uncredited preliminary profile belong to the previous run only. The [current storage witness](storage-witness.json) binds the two measured storage intervals (with an explicit gap during report recovery) and actual scoped linker-driver start and exit readings to this report.

The [per-filesystem watermarks](p22-volumes.json) distinguish space available to this process from capacity, and retain inodes and target devices. The [small two-location pilot](p22-profile-location-pilot.json) is separate from the full coverage export.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase 13, phase 14, phase 15, [phase 16](../phase16_cohorts.py), [phase 17](../phase17_cohorts.py), [phase 18](../phase18_cohorts.py) and [phase 19](../phase19_cohorts.py) and [phase 20](../phase20_cohorts.py) and [phase 21](../phase21_cohorts.py) and [phase 22](../phase22_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

## What improved on existing code?

First-party files with identical Git contents and an unchanged LLVM denominator: **lines 39,607 → 39,615 of 42,739 (+8)**, **branch outcomes 12,185 → 12,192 of 16,306 (+7)**. This compares counts, not branch identities. [Per-file before/after and separate changed/new-file partitions](source-stable-coverage.json).

Existing source families with outstanding LLVM branches (counts are per file; suggested tests are not claims of new evidence):
- `crates/indexer/src/route_candidates/rest/dsl.rs`: 29/76 branch outcomes unhit. Review remaining literal and namespace validation branches; these do not all disappear when the newly measured PHP/Rails variants pass.
- `crates/indexer/src/gin/syntax.rs`: 73/200 branch outcomes unhit. Compare a grouped formal accepted as more than one argument with a single parameter and an imported-type alias that must not publish the same route.
- `crates/indexer/src/rust_modules/manifest.rs`: 37/152 branch outcomes unhit. Pair an explicit Cargo target path with an out-of-root or ambiguous target; verify the compiler-selected source and the actual public graph.

The [additional matched span/side comparison](matched-branch-spans.json) found **6 newly hit and 0 no longer hit** first-party outcomes among 12,434 exactly matched branch sides in 181 byte-identical files. Its comparison domain is smaller than the full raw export; metrics from changed files or unmatched spans are not added to it.

The [separate same-function check](config-read-error-sides.json) for the read-error `NotFound` guard found true/false sides unhit/unhit on .62, unhit/unhit on .63 and hit/hit on this subject. Unlike the same-file comparison, this narrow check matches the identical function bytes and guard columns even though the file changed. The new authored temporary-file test separately asserts ENOTDIR rather than a missing file.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
