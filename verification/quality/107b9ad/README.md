# Phase 14 independent verification

**497 passed, 4 failed, 0 ignored** in the locked Rust workspace. **815/883** unchanged paired test invocations passed on the port. The other 68 include 67 where upstream passed and 1 pre-existing conditional installer case where upstream made no assertion. This measures a selected subset, not full parity, 100% Rust coverage or release readiness. No token benchmark was run.

The [manifest](manifest.json) identifies the complete Linux test subject, `107b9ad109f3eefac886d6dea199b70d382177b2`, and all native artifact hashes. Its crate tree differs from the runtime freeze `a118d57` only by a verification example; no runtime source, Cargo manifest, lock or test changed. The 13 independent release-profile helpers are not counted as instrumented CLI executions.

| New unchanged cohort | Pinned upstream | Rust | Scope |
|---|---:|---:|---|
| [C/C++ extraction and normalization](p14-c-rules.json) | 46/46 | 46/46 | Individual native SDK calls; not execution of indexed programs. |
| [Go routes and dependency snippets](p14-go.json) | 14/14 | 14/14 | Fragment/dependency recognition, distinct from project handler registration. |
| [Watcher debounce, pending files and callbacks](p14-pending.json) | 8/8 | 8/8 | Native scheduler called through a persistent test process. |
| [Managed TOML editor](p14-refresh.json) | 13/13 | 13/13 | Eleven source declarations (two parameterized), using the actual Rust editor. Four global workflow bodies ran on upstream only. |
| **New paired executions** | **81/81** | **81/81** | **79 unique additional whole-body declarations.** |

[All observed dispositions by profile](whole-parity-summary.json). [Original declaration inventory](phase14-inventory.json): **865** distinct declarations now have an unchanged whole-body pair; **1,066/2,920** have any attributed pair (including weaker project/projection coverage), **1,854** do not. This counts the previous five statically identified platform aliases once. One Windows-specific case was not run and is not in the denominator. The 30 source-only invocations get no native credit. Helper results, CLI/MCP behavior and compiler controls are separate kinds of evidence.

On the [same 802 older pairs](existing-profile-delta.json), the port went from **729 to 734**. There were 5 gained and 0 lost raw passes. The previously selected [14 project integration bodies](p13-routes.json) now pass **12/14**; this is remeasurement, not 14 new declarations. [Comparison script](compare_profiles.py) binds every source report by digest and checks case IDs and measurement domains.

## Blocking workspace regressions
[The four failing Rust assertions](workspace-failures.json) remain red on this exact subject. The combined normalizer stopped masking a Metal attribute and an extern-C guard containing a non-ASCII comment. Scoped sync declined a previously supported instance-member update in `provider.ts`. The 260-input extraction oracle observed 15 discrepancies where the checked-in ledger expected 16; the discrepancy itself was not silently marked a pass. A green report on a later repair would need its own exact commit and fresh run. The [same old extraction probe on the new 46](p14-c-before.json) achieved 18/46, including 25 unexposed SDK operations; the new 46 alone did not catch the workspace regressions.

## Actual behavior beyond the original body adapters

- [Public loopback daemon](p14-pending-controls.json): a failed config parse preserved the previous revision, a repair on the same inode from outside the watched tree was recovered before the long periodic reconcile, and the watcher lease released on normal shutdown.
- [Temporary user profiles](p14-refresh-controls.json): an explicitly selected moved launcher could be refreshed without replacing sibling data. This does not claim an all-client global workflow, macOS ACL certification, or access to a real user profile.
- [TypeScript checker and CLI](p14-ts-controls.json) and [Java compiler/bytecode and CLI](p14-java-controls.json) separate calls on a named static member, structural signature navigation and possible virtual dispatch. The Java bytecode was inspected, not run; a declared field does not prove a live object.
- [Framework and source controls](p14-go-controls.json) include actual Go HTTP handler behavior, package declaration rather than application inference, and constructor retraction. [C/C++ cold/warm/edit/rollback CLI](p14-c-public.json) and [compiler comparisons](p14-c-controls.json) distinguish literal from corrected source. A passing normalizer assertion is not evidence that every program compiles.

## Same public repository and reference

[Both indexers on the same immutable public Codeweave checkout](public-graph.json): 1,055 tracked inputs; Rust indexed 493. By natural declaration identity, 8,021 shared, 8 original-only and 7 Rust-only. Including edge-site and kind, 15,868 shared, 9,276 original-only and 743 Rust-only. Differences are not automatically defects in either direction. [Real edit → sync versus fresh index + CLI/stdio MCP](public-sync.json) passed separately on each engine. [Compiled example](p13-compiler.json) and [exact public call examples](public-rust-associated-call.json) cover the two Store factory calls and the unrelated drop decoy.

The [bounded 81-project gate](source-truth.json) passed its independently source-qualified check with 3 pinned omissions and 17 further relationships checked, but raw reference inclusion still failed. [Witnesses against the previous snapshot](witness-delta.json): 0 lost, 0 gained; this comparison is not global. For the [335 earlier bodies](whole-body-raw.json), **331/335** passed raw; [4 separate controls](whole-body-decision.json) supported the finite C#/Go/Scala adjudications, not a release qualification. [48-file polyglot comparison](polyglot.json): 1,291 shared declarations and 1,569 shared edge sites.

[Exact unlinked suite and source lines](unlinked-source-sites.json) are a work list, not automatic exclusions. File-level local/provider/host labels must not waive case-level checking.

## Measured Rust coverage

| Code and metric | Workspace only | Workspace plus external CLI scenarios |
|---|---:|---:|
| First-party lines, excluding separately compiled test modules under src | 34,663 / 37,648 | 35,128 / 37,648 |
| First-party branch outcomes, same scope | 10,516 / 14,106 | 10,811 / 14,106 |
| Upstream-derived kernel lines | 15,334 / 17,283 | 15,402 / 17,283 |
| Upstream-derived kernel branch outcomes | 4,330 / 6,162 | 4,404 / 6,162 |

**100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Both comparable aggregates use 88 executable LLVM objects and 311 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 60/60 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce with the [input manifest](manifest.json) and the commands in each cohort's verification directory. Run `cargo test --locked --offline --workspace --no-fail-fast`. After the base [behavior](vitest-inventory.json) and [phase 13](phase13-inventory.json) joins, run `python3 verification/quality/phase14_cohorts.py <pinned-upstream> <snapshot-dir> --out <new-output.json>`. Compare the previous and current raw outcomes with `python3 compare_profiles.py ../582ad98 . --out <new-output.json>`. [Prior snapshot](../582ad98/README.md).
