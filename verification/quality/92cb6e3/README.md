# Phase 25 independent verification

**702 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **1665/1996 native invocations passed raw**. Of 331 nonpasses, 330 disagreed with a passing upstream assertion and 1 had no corresponding passing assertion from the original; no unasserted outcome is credited. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `92cb6e3f60ccd3f5a3e9ec2e7ee0f3ff440a0703`. **Three historical authored watcher controls remain red.** In the [unchanged notification control](../../watch_storage/control.py), an unrelated notified batch no longer refreshes an outside-hardlinked source. The [same-file comparison](p16-watch-legacy-comparison.json) shows that the old expectation passed on .57 and fails now; explicit full sync recovers the actual caller, not its decoy. [Two separate unchanged controls](p20-watch-input-comparison.json) passed again on .61 but now fail at watcher startup with an already-hardlinked `spannercg.json`. The current reader refuses that configuration; the old outside-only config repairs were not observed or credited. [A regular-config watcher](p20-watch-valid-controls.json) published the queued source change after the SQLite writer released its lock, with zero further checkout mutation events on the independent observer. When the single-link config was invalid, the prior graph remained readable; an explicitly observed in-checkout repair recovered the same process. The pinned reader stayed on its old revision. None of these authored cases adds an upstream-body pass.

**A different historical assertion encoded a now-fixed limitation:** [paired replay script](header_replay.py). The [unchanged header probe](p17-header-legacy-comparison.json) required refusing a valid C++ `.h`. It passed on .58 and failed at that exact assertion on this source; [the current compiler and graph checks](p17-declarations-control.json) verify the newly supported header and that absent declarations do not become known calls. No raw case was reclassified.

The [rejected .64 clean-space workspace run](../238c6e6-rejected/README.md) genuinely failed one unchanged assertion (657/658); a separate earlier attempt ran out of disk and was discarded. The .65 correction is still present; [the .64 CLI](p22-go-role-baseline.json) and [this CLI](p22-go-role-current.json) show the role and SQL ranking contrast with both files still indexed. [On the same five-file archive](p22-go-role-upgrade.json), the new reader already ranks the handwritten declaration first before reindexing; the new epoch republishes once, a second sync is a no-op, and fresh equals warm. The test expectation was not changed. Neither .64 run supplied any profile or raw outcome here.

The [original .62 workspace failure](../1d7cc11/README.md) remains recorded (617/618 after its separate out-of-space attempt). Only its test contract and documentation changed before [the final .62 verification](../94abbb4/README.md). Neither the old failed assertion nor its correction adds an upstream-body pass here.

| Phase 24 historical cohort replay | Paired raw pass / actual paired attempts | Separately observed but not paired |
|---|---:|---|
| [Optional native-kernel suites](p24-extract.json) | 0/0 | 31 original invocations skipped with zero assertions; patched diagnostic remains separate |
| [SCIP artifact inputs and diagnostic identities](p24-index.json) | 7/9 | 11 original-only/API cases, including remote and JS SharedArrayBuffer |
| [Archive source provider and streamed IDs](p24-store.json) | 12/17 | Two raw native failures on unsupported cache/prefetch API, preserved but not attribution |
| [Framework integration and MyBatis variants](p24-framework.json) | 13/19 | Actual native graph and separate official MyBatis control |
| [Explore budgets and displayed counts](p24-mcp.json) | 4/9 | Ten original-only renderer/helper cases; explicit-retention result is separate |

The 98 declarations selected in the previous phase contain 317 in-body static expect sites and 15 unique shared-helper expect sites. There are 77 eligible original invocations, including 54 genuinely paired attempts and 23 reference-only cases. The 31 additional native-addon conditional invocations were not asserted by the original. Twenty-three selected source declarations had weaker prior evidence. No static count is a count of assertions actually reached.

The [complete selected case ledger](whole-parity-summary.json) includes 110 upstream-only invocations and 3 platform-unexecuted rows and 1 separate Linux early return (zero assertions, not a pass), plus 31 unavailable original-addon rows in addition to the stated pairs. The [site-level attribution](phase25-inventory.json) now finds **1,893** unique original declarations with whole-body pairs and **1,917/2,920** with any directly linked evidence. **1,003** have none; five explicitly identified platform aliases are included in this universe.

On the [same 1976 earlier pairs](existing-profile-delta.json), the native raw count moved from 1643 to 1646: 3 prior miss(es) recovered, 0 prior pass(es) lost. The [local release-census diagnostic](p15-release-diagnostic.json) separately re-executed [47 sync cases](p18-release-sync.json), already in the whole-body ledger, on the same CLI. It also reran [19 navigation invocations from 13 disjoint declarations](p19-release-navigation.json). Its 395 distinct bounded declarations do not authorize a release.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,002 shared, 27 original-only and 7 Rust-only. Including edge-site and kind, 15,852 shared, 9,292 original-only and 742 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) **failed** its unchanged source-qualified check, with 1 unadmitted differences, 3 pinned omissions and 17 further relationships checked. [Spring compiler evidence](p23-framework-compiler.json) and [the matched four-edge source fixture](p23-framework-matrix.json) are separate, not a waiver. Raw reference inclusion still failed. This does not invalidate the measured public checkout above. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,272 shared declarations and 1,548 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 50,680 / 55,889 | 51,992 / 55,889 |
| First-party branch outcomes, same scope | 15,132 / 20,908 | 15,852 / 20,908 |
| Upstream-derived kernel lines | 15,419 / 17,355 | 15,486 / 17,355 |
| Upstream-derived kernel branch outcomes | 4,371 / 6,200 | 4,453 / 6,200 |

[Coverage compared by Git blob and unchanged denominator](source-stable-coverage.json): exact first-party line and branch hit counts on source held constant are reported separately from newly measured, edited or differently instrumented files. **100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Mixed-version checks that run old binaries use isolated profiles; their success does not count as extra current-branch coverage. [Local verifier checks](p20-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 100 executable LLVM objects and 427 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 124/124 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

The previous [.63 driver interruption](../8ec7594/clean-external-restart.json) and its uncredited preliminary profile belong to the previous run only. The [current storage witness](storage-witness.json) binds the continuous sampler and actual scoped linker-driver start and exit readings to this report.

The [per-filesystem watermarks](p22-volumes.json) distinguish space available to this process from capacity, and retain inodes and target devices. The [small two-location pilot](p22-profile-location-pilot.json) is separate from the full coverage export.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase 13, phase 14, phase 15, [phase 16](../phase16_cohorts.py), [phase 17](../phase17_cohorts.py), [phase 18](../phase18_cohorts.py) and [phase 19](../phase19_cohorts.py) and [phase 20](../phase20_cohorts.py) and [phase 21](../phase21_cohorts.py) and [phase 22](../phase22_cohorts.py) and [phase 23](../phase23_cohorts.py) and [phase 24](../phase24_cohorts.py) and [phase 25](../phase25_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

## What improved on existing code?

First-party files with identical Git contents and an unchanged LLVM denominator: **lines 45,000 → 45,002 of 48,503 (+2)**, **branch outcomes 14,038 → 14,043 of 18,598 (+5)**. This compares counts, not branch identities. [Per-file before/after and separate changed/new-file partitions](source-stable-coverage.json).

Existing source families with outstanding LLVM branches (counts are per file; suggested tests are not claims of new evidence):
- `crates/indexer/src/route_candidates/rest/dsl.rs`: 29/76 branch outcomes unhit. Review remaining literal and namespace validation branches; these do not all disappear when the newly measured PHP/Rails variants pass.
- `crates/indexer/src/gin/syntax.rs`: 72/200 branch outcomes unhit. Compare a grouped formal accepted as more than one argument with a single parameter and an imported-type alias that must not publish the same route.
- `crates/indexer/src/rust_modules/manifest.rs`: 37/152 branch outcomes unhit. Pair an explicit Cargo target path with an out-of-root or ambiguous target; verify the compiler-selected source and the actual public graph.

The [additional matched span/side comparison](matched-branch-spans.json) found **6 newly hit and 1 no longer hit** first-party outcomes among 14,200 exactly matched branch sides in 206 byte-identical files. Its comparison domain is smaller than the full raw export; metrics from changed files or unmatched spans are not added to it.

The [separate same-function check](config-read-error-sides.json) for the read-error `NotFound` guard found true/false sides unhit/unhit on .62, unhit/unhit on .63 and hit/hit on this subject. Unlike the same-file comparison, this narrow check matches the identical function bytes and guard columns even though the file changed. The pre-existing temporary-file test separately asserts ENOTDIR rather than a missing file.

The [exact original native addon compilation failure](kernel24-build-issues.json) is attested separately: locked upstream compile failed with fourteen unresolved `env` diagnostics. [A quarantined import-only patch attested here](kernel24-attestation.json) permits diagnostic comparisons without altering the real reference or its original skip guard. [The independent earlier and current diagnostic runs](p24-extract-baseline.json) and [current outcomes](p24-extract.json) compared independently extracted WASM and Rust facts; no original skipped test became a paired pass. The diagnostic body results were 4→4/31, and the separately specified two-storage-default projection was 24→28/31. A [full signed 260-case byte-bound WASM comparison](p24-raw260.json) improved 245→246; only the earlier explicit C++ dereference refusal disappeared, other 14 signed multiset discrepancies were identical. The older phase16 raw comparison retains the former .66 endpoint to preserve its historical result. Current [Ruby/PHP origin and valid C++ controls](p24-extract-controls.json) use actual public source inspection, separate from the N-API diagnostics.

[Actual SCIP mixed artifact and exact package-version control](p24-index-controls.json), [MyBatis vendor parsing on a pinned jar](p24-framework-compiler.json) and [real warm/fresh graph controls](p24-framework-public.json), [local source/stream read transaction checks](p24-store-controls.json), and [ordinary Explore/MCP compact bound and typed qualifier controls](p24-mcp-controls.json) are independent authored controls, not additional original passes.

The Spring mismatch is specifically `OrderService.cancel → LegacyListener.onApplicationEvent`. The unmodified original asks for four edges. Both natural and labelled matching find four on .65 but only three on the current subject. With Spring 6.2.8, javac rejects the literal `ApplicationListener<OrderCancelledEvent>` because the event does not extend `ApplicationEvent`. The subtype-corrected fixture compiles and both versions find four edges; the separate annotation-based listener also accepts a plain event. The unchanged 81-project check still fails, and this compiler result is not a release waiver.

## Newly selected Phase 25 original bodies

The 68 new literal declarations have 195 static expect sites, including three prior weaker site observations. The mock JavaScript scorers, collectors, renderers and Promise hooks remain explicitly reference-only, not raw native credit.

| Original cohort | Raw native pass / genuine paired attempts | Explicit original-only |
|---|---:|---:|
| [Lexical binding helpers](p25-extract.json) | 0/0 | 23 |
| [Portal code search and dashboard](p25-mcp.json) | 0/0 | 20 |
| [WAL and watcher policy](p25-store.json) | 16/17 | 5 |
| [GoFrame and Gin](p25-framework.json) | 3/3 | 0 |

The [fixed historical receiver comparison](p25-receiver-repeat.json) found 12→15/24 (broader 20→23/32); neither these invocations nor the [14 earlier Go extraction bodies](p14-go.json) are new denominator credit. [Actual source/compilers](p25-extract-controls.json), [bounded lexical cases](p25-extract-limits.json), [receiver controls](p25-receiver-controls.json), [WAL/index maintenance](p25-store-controls.json), [watch timing](p25-store-history.json), [portal graph controls](p25-mcp-controls.json), [genuine historical archive qualification](p25-mcp-legacy.json), [GoFrame/Gin migration](p25-framework-controls.json) and [pinned Go SDK reflection](p25-framework-compiler.json) remain separate authored proofs, not extra original passes.

The [exact old archive qualifier-side comparison](qualifier-branch-sides.json) measures the same unchanged source span: the previously unhit false side is now hit. This is actual merged LLVM evidence, not inferred from the number of authored controls.

Eight of the 48 explicit original-only Phase 25 rows are [reobservations of the same earlier original-only source identities](reference-only-overlap.json): seven portal-code-search bodies and one PHP mocked receiver scorer. The remaining forty are first original-only observations in this selected ledger. All forty-eight remain outside the paired, whole and any-pair denominators; the aggregate original-only total describes observation rows rather than unique source declarations.

The [separate orchestration recovery](p25-orchestration-resume.json) records an actual driver exit 2 after all five reference commands had terminated. The completed workspace/reference inputs were hashed unchanged, and only the unfinished lanes resumed with the same current executable and external profile signature. The initial watcher copy failure is [preserved separately](p25-watch-retry-infrastructure.json), not treated as an application assertion. The [collector path correction](p25-report-recovery.json) records the first digest guard refusal: a .66 report was erroneously supplied with the .67 full export; only the previous report directory was corrected. All three actual sampler intervals and two unmeasured gaps are retained.

## Installation integrity summaries

The [installation integrity summary](p25-installation-summary.json) records digest commitments, verified aggregate entry counts and sizes for three privately retained installation inventories and the dependency packing reports. Detailed local installation inventories and per-dependency provenance are not published. All exact original receipts remain retained in the local verification history; the published evidence has no private installation files. This is a reporting-only change; the source, run and coverage totals are unchanged.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
The [dependency restoration commitment](p25-export-dependency-restored.json) records the verified exact Cargo registry source inventory restoration before these selected compiling mutations.
