# Phase 15 independent verification

**521 Rust workspace tests passed, 0 failed, 0 ignored.** On the same pinned upstream source, **908/976 native invocations passed raw**. The 68 nonpasses include 67 where upstream passed its assertions and 1 pre-existing conditional body where the original made none. This is not full local parity, cross-platform or release qualification. No token benchmark was run.

[Exact local test subject and binary/probe hashes](manifest.json): `57dc01075d01a281a5e4d0f02d9111820c91816e`. The following cohorts were independently replayed on immutable source. [Previous .56 milestone](../10e5f3c/README.md).

| Distinct new original bodies | Upstream | Rust raw | What was exercised |
|---|---:|---:|---|
| [Import/dependency evidence](p15-imports.json) | 53/53 | 51/53 | Raw import extraction and persisted dependency lookup, not execution of imported code. |
| [C# records](p15-records.json) | 2/2 | 2/2 | SDK extraction and public index/reverse-file navigation; separate [Roslyn semantic checks](p15-roslyn.json). |
| [Express / Nest / React routes](p15-routes.json) | 22/22 | 22/22 | Fragment recognition; [package/runtime and graph controls](p15-routes-control.json) separately test bound source. |
| [Git worktrees](p15-worktree.json) | 16/16 | 16/16 | Real temporary checkouts and selected local stdio. Reopening with a second explicit archive does not prove a live implicit archive switch. |
| **New pairs** | **93/93** | **91/93** | 93 distinct declaration identities. |

[Full selected case ledger](whole-parity-summary.json) and [pinned site attribution](phase15-inventory.json): **958** distinct original declarations now have whole-body pairs. **1,116/2,920** have some linked evidence; **1,804** have none. This universe includes five explicitly identified platform aliases. One Windows-specific case was not run and is not included in the paired denominator. The 30 upstream-only invocations get no native credit.

On the [same 883 earlier pairs](existing-profile-delta.json), the native raw count went from 815 to 817 (2 gained, 0 lost). The [14 previous project integration bodies](p13-routes.json), including C# signature sites, now pass **14/14**; they are not added a second time. [Client installer](local-install.json) still distinguishes direct from explicitly prepared Unix profiles, with the [independently authored normal editor/stdio controls](p15-client-control.json) separate. [Worktree-bound read and counterfactuals](p15-worktree-control.json) cannot authorize arbitrary paths or HTTP root selection. [Local replay of the release-wide census](p15-release-diagnostic.json) remains closed; neither a finite green cohort nor a selected graph policy waives its unmeasured cases.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,021 shared, 8 original-only and 7 Rust-only. Including edge-site and kind, 15,868 shared, 9,276 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,291 shared declarations and 1,569 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 36,360 / 39,587 | 36,897 / 39,587 |
| First-party branch outcomes, same scope | 10,937 / 14,714 | 11,247 / 14,714 |
| Upstream-derived kernel lines | 15,334 / 17,283 | 15,402 / 17,283 |
| Upstream-derived kernel branch outcomes | 4,330 / 6,162 | 4,404 / 6,162 |

**100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Both comparable aggregates use 88 executable LLVM objects and 322 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 67/67 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce from the [input manifest](manifest.json), `cargo test --locked --offline --workspace --no-fail-fast`, and the verification runners beside each source cohort. Rebuild the base behavior, phase13, phase14 and [phase15](../phase15_cohorts.py) joins in order, then run [the comparison script](compare_profiles.py) on the previous and current snapshot directories. All totals are local observations; no upload, remote workflow dispatch or release is implied.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
