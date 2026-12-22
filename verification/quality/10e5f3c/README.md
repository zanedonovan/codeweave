# Phase 14 corrected-source independent verification

**503 passed, 0 failed, 0 ignored** in the locked Rust workspace. **815/883** unchanged paired test invocations passed on the port. The other 68 include 67 where upstream passed and 1 pre-existing conditional installer case where upstream made no assertion. This measures a selected subset, not full parity, 100% Rust coverage or release readiness. No token benchmark was run.

The [manifest](manifest.json) identifies the complete Linux test subject, `10e5f3cdc4be782de10f8afd70a0b8ab820bccfc`, and all native artifact hashes. It was built from a new clean checkout after [the red .55 snapshot](../107b9ad/README.md); the complete changed crate paths are recorded in the manifest. The 13 independent release-profile helpers are not counted as instrumented CLI executions.

| New unchanged cohort | Pinned upstream | Rust | Scope |
|---|---:|---:|---|
| [C/C++ extraction and normalization](p14-c-rules.json) | 46/46 | 46/46 | Individual native SDK calls; not execution of indexed programs. |
| [Go routes and dependency snippets](p14-go.json) | 14/14 | 14/14 | Fragment/dependency recognition, distinct from project handler registration. |
| [Watcher debounce, pending files and callbacks](p14-pending.json) | 8/8 | 8/8 | Native scheduler called through a persistent test process. |
| [Managed TOML editor](p14-refresh.json) | 13/13 | 13/13 | Eleven source declarations (two parameterized), using the actual Rust editor. Four global workflow bodies ran on upstream only. |
| **New paired executions** | **81/81** | **81/81** | **79 unique additional whole-body declarations.** |

[All observed dispositions by profile](whole-parity-summary.json). [Original declaration inventory](phase14-inventory.json): **865** distinct declarations now have an unchanged whole-body pair; **1,066/2,920** have any attributed pair (including weaker project/projection coverage), **1,854** do not. This counts the previous five statically identified platform aliases once. One Windows-specific case was not run and is not in the denominator. The 30 source-only invocations get no native credit. Helper results, CLI/MCP behavior and compiler controls are separate kinds of evidence.

On the [same 883 older pairs](existing-profile-delta.json), the port went from **815 to 815**. There were 0 gained and 0 lost raw passes. The previously selected [14 project integration bodies](p13-routes.json) now pass **12/14**; this is remeasurement, not 14 new declarations. [Comparison script](compare_profiles.py) binds every source report by digest and checks case IDs and measurement domains.

The largest remaining raw gaps are installation (24 nonpasses including the unasserted original), file/symbol views (8) and legacy configuration reads (6). The [ledger](whole-parity-summary.json) names every raw nonpass. Differences in unsupported source, intended policy and output format are visible separately from a missing relationship; these counts do not label them all as product defects.

## Recheck of the four .55 failures
[The four Rust failures on the preceding build](../107b9ad/workspace-failures.json) were not waived. The combined normalizer and the opt-in rule now have separate tests for non-ASCII masking, CRLF and offsets. Scoped sync is checked against a dirty unselected caller and an independently indexed equivalent snapshot; publication must abstain on a real imported static call. The native extraction oracle still checks the full original record multiset for each of 260 inputs. The [three-probe replay](p14-raw-correction.json) compares the 260 cases with freshly produced upstream WASM shards. The [real .55 → current database upgrade](p14-scope-correction.json) verifies the new admission and refusal paths. See [the corrected workspace disposition](correction-recheck.json) for each formerly failing assertion and the new counterexamples. The prior [46-case baseline](../107b9ad/p14-c-before.json) is historical, not re-counted here.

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
| First-party lines, excluding separately compiled test modules under src | 34,722 / 37,702 | 35,185 / 37,702 |
| First-party branch outcomes, same scope | 10,521 / 14,106 | 10,814 / 14,106 |
| Upstream-derived kernel lines | 15,334 / 17,283 | 15,402 / 17,283 |
| Upstream-derived kernel branch outcomes | 4,330 / 6,162 | 4,404 / 6,162 |

**100% gate failed.** [Workspace-only coverage](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [runtime CLI](coverage-runtime-binary.json), [denominator integrity](coverage-integrity.json), [uncovered lines](merged-line-gaps.json), [LLVM region/branch detail](uncovered.json). Both comparable aggregates use 88 executable LLVM objects and 311 measured source paths. Unreported tracked files, test-only groups and all measured per-file raw counts are listed; no prior-product or auxiliary native-helper profiles are merged. [OpenSpec strict](openspec.json): 61/61 valid, not a product test. These are local Linux diagnostic runs, not verified public release archives or other operating systems.

Reproduce with the [input manifest](manifest.json) and the commands in each cohort's verification directory. Run `cargo test --locked --offline --workspace --no-fail-fast`. After the base [behavior](vitest-inventory.json) and [phase 13](phase13-inventory.json) joins, run `python3 verification/quality/phase14_cohorts.py <pinned-upstream> <snapshot-dir> --out <new-output.json>`. Compare the previous and current raw outcomes with `python3 compare_profiles.py ../107b9ad . --out <new-output.json>`. [Prior red snapshot](../107b9ad/README.md).

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
