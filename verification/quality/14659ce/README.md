# Phase 16 independent verification

**538 Rust workspace tests passed, 0 failed, 0 ignored.** On pinned upstream source, **982/1094 native invocations passed raw**. Of 112 nonpasses, 111 disagreed with a passing upstream assertion and 1 came from a preexisting conditional installer body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local subject and artifact hashes](manifest.json): `14659ce3999ff220598faefe8cf6c478f54721bf`. **One historical authored watcher control regressed:** the identical [notification assertion](../../watch_storage/control.py) passed on .57 and failed on .58. After an outside-hardlink edit, an unrelated notified batch no longer refreshes the edited source. [Same-file comparison and separate recovery control](p16-watch-legacy-comparison.json): an explicit full sync does refresh it and recovers the correct caller, not its decoy. In a [separate live watcher](p16-watch-controls.json), a directory removal forced full reconciliation and picked up the previously unobserved edit without restarting. The old expectation remains red; neither authored control is counted as a passing upstream body.

The [previous independently measured subject](../57dc010/README.md) is not combined into its coverage.

| New original cohort | Native raw pass / attempted | Evidence level |
|---|---:|---|
| [Local and field receivers](p16-receivers.json) | 6/29 | Nine original declarations, expanded to 29 invocations. [Actual Go and C# source controls](p16-receivers-compiler.json) are separate, not replacement results. |
| [Native dialects and navigation](p16-native.json) | 25/31 | SDK source extraction and persisted relationships. [Comparison of all 260 pinned raw tuples](p16-native-raw.json) is separate. No GPU runtime is implied. |
| [REST framework syntax](p16-routes.json) | 20/20 | Fragment candidates; [actual Java annotation metadata and Go route counterfactual](p16-routes-controls.json) exercise distinct interfaces. |
| [Watcher lifecycle, filtering and batches](p16-watch.json) | 13/15 | Original injected events and callback outcomes; [real publication controls](p16-watch-controls.json) separately exercise native behavior. |
| [MCP input, allowlists and annotations](p16-mcp.json) | 10/23 | Of 25 original declarations, one injects a JS-only fake graph and one is Windows-only. [Actual bounded stdio reads](p16-mcp-controls.json) and [isolated Pi resources](p16-pi.json) are authored controls, not additional original bodies. |
| **New native attempts** | **74/118** | 120 possible runtime rows at 100 distinct source declarations. |

The [complete selected case ledger](whole-parity-summary.json) includes 31 upstream-only invocations and 2 platform-unexecuted rows in addition to the stated pairs. The [site-level attribution](phase16-inventory.json) now finds **1,056** unique original declarations with whole-body pairs and **1,202/2,920** with any directly linked evidence. **1,718** have none; five explicitly identified platform aliases are included in this universe.

On the [same 976 earlier pairs](existing-profile-delta.json), the native raw count moved from 908 to 908: 0 prior miss(es) recovered, 0 prior pass(es) lost. The [full release census diagnostic](p15-release-diagnostic.json) is not hosted release certification and remains closed.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,021 shared, 8 original-only and 7 Rust-only. Including edge-site and kind, 15,870 shared, 9,274 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,291 shared declarations and 1,569 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 37,832 / 41,250 | 38,388 / 41,250 |
| First-party branch outcomes, same scope | 11,361 / 15,340 | 11,693 / 15,340 |
| Upstream-derived kernel lines | 15,335 / 17,283 | 15,403 / 17,283 |
| Upstream-derived kernel branch outcomes | 4,332 / 6,162 | 4,407 / 6,162 |

**100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). The mixed .57/.58 Spring/Gin comparison ran successfully with its profiles excluded. [Local verifier checks](p16-local-verifier-checks.json) exercised the release-attempt validators and case ledger; no hosted release run is implied. Both comparable aggregates use 88 executable LLVM objects and 330 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 73/73 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase13, phase14, phase15 and [phase16](../phase16_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
