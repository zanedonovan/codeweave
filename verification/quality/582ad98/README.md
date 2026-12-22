# Phase 13 independent verification: archive identity, explore, language navigation

**478/478 Rust workspace tests passed** on immutable Linux product `582ad980cd4843be9537cf13792f1102eecaa77f`. **729 of 802 paired executions** of unchanged original Vitest bodies passed on their native counterparts. Of the 73 nonpassing pairs, the original completed assertions in 72; one conditional installer case made no assertion. This is not a full equivalence or 100% coverage claim. No token benchmark or release qualification was run. [Exact inputs, exits, executable SHA-256 and test names](manifest.json).

## What the paired tests establish

| New cohort | Reference | Native raw | Meaning |
|---|---:|---:|---|
| [Swift/ObjC spelling and mocked resolver](p13-swift.json) | 47/47 | 43/47 | 34 spelling/exposure bodies and 13 resolver-context bodies. Four upstream name-only positives were not treated as actual cross-language calls. |
| [Swift imports and C++ macro-prefixed extraction](p13-swift-raw.json) | 10/10 | 9/10 | Real native extract/preparse operations, not application executions. |
| [Route snippets](p13-forms.json) | 28/28 | 28/28 | 65 assertion sites in 28 bodies, not 65 projects. |
| [Framework project integration](p13-routes.json) | 14/14 | 7/14 | Public CLI/index observations and persisted facts. The seven literal misses remain visible. |
| [Rust reverse imports](p13-reverse.json) | 4/4 | 4/4 | Reverse file dependencies, not proof of a particular function call. |
| [Archive replacement](p13-reopen.json) | 5/5 | 5/5 | Linux/POSIX. One Windows-only original declaration was not run and is not included in the denominator. |
| [Explore blast radius and ranking](p13-explore.json) | 6/6 | 1/6 | Original text assertions; the one native pass is a negative presentation check, not evidence that the whole response matches. |
| **New executed total** | **114/114** | **97/114** | 17 new raw mismatches. |
| Previously selected profiles, rerun | 687/688 asserted | 632/688 | 26 separate reference-only bodies remain outside the paired denominator. |

[All 802 outcomes by cohort and every nonpass](whole-parity-summary.json). [Source declaration ledger](phase13-inventory.json): **786** distinct original declarations now have a whole-body pair; **1,000/2,920** have any attributed pair (including weaker projections); **1,920** have none recorded. The [historical declaration finder](vitest-inventory.json) recognized 2,915. Five additional declarations use two local aliases for Vitest's platform predicates in one pinned file. Four added POSIX sites ran; the Windows site did not. The 2,920 is the recognized set, not a proof all possible custom registrations were recognized. Counts neither multiply assertions nor credit helper-level tests as public service equivalence.

The independent [55 typed CLI/MCP explore checks](p13-explore-control.json) test actual stored call sites, qualified ancestry, truncation and the two ranking examples; they do not erase the raw formatting failures. The [real daemon control](p13-reopen-control.json) observed publication on the same archive, refused replacement via the old dashboard/MCP/lease, and required explicit new authority. The [Swift CLI control](p13-swift-controls.json) checks cold index, reuse and attribute removal; it does not demonstrate Apple build/link/runtime behavior. The [Astro controls](p13-routes-control.json) cover source ownership, same-revision reindex and manifest deletion, not a route served by a live web framework.

## Same public repository and original reference

[Full 1,055 tracked-file public checkout plus scoped subtree](public-graph.json): both engines indexed the full checkout and Rust reported 493 indexed files. Full-checkout declaration identities: 8,021 shared, eight only in the original, seven only in Rust. Including edge-site identity, 15,868 shared; 9,276 only in the original, 743 only in Rust. Raw differences are not automatically errors in either engine. [Actual edit, sync and fresh comparison](public-sync.json) passed independently in both engines, with real stdio MCP/CLI answers. [Compiled Rust example](p13-compiler.json) and [independent direct site check](public-rust-associated-call.json): the two previously missing public calls at bench_text.rs:38 and :47 resolved to Store::open and Store::open_read_only; the unrelated Reset::drop at line 46 was not added. The example was compiled, not executed.

The [81-project bounded reference](source-truth.json) still **fails raw positive inclusion** and **passes the separately adjudicated source gate** (three original omissions plus 17 additional relationships validated in context, zero other gate findings). [No matched witness lost or gained versus phase 12 in those 81 projects](witness-delta.json); this does not assert no regressions globally. [Original 335 raw](whole-body-raw.json): **331/335**, with [four individual C#/Go/Scala controls](whole-body-decision.json); the selected source-qualified gate passed, not the release gate. The [48-file polyglot comparison](polyglot.json) retains 1,291 shared natural declarations and 1,569 shared edge sites. [Prior archive producers](archive-seeds.json) are actual locked public-checkout builds, not invented historical private commits.

## Coverage, gaps and reproduction

| Measured Rust | Workspace only | Workspace plus external CLI scenarios |
|---|---|---|
| First-party lines, excluding separately compiled test modules under src | 32,919 / 35,581 | 33,273 / 35,581 |
| First-party branch outcomes, same scope | 9,953 / 13,304 | 10,221 / 13,304 |
| Original-derived kernel lines | 15,333 / 17,283 | 15,401 / 17,283 |
| Original-derived kernel branch outcomes | 4,329 / 6,162 | 4,404 / 6,162 |

**100% gate failed.** [Workspace-only](coverage-workspace.json), [combined](coverage-workspace-and-external.json), [CLI alone](coverage-runtime-binary.json), [matched denominators and touched files](coverage-integrity.json), [actual missing lines](merged-line-gaps.json), [region and branch locations](uncovered.json). Both workspace and combined include the same 85 LLVM objects and 297 tracked measured Rust source paths. Complete unmeasured paths and all counting groups are visible, including the broader first-party count. Native probe executables and original-engine binaries are not mixed into current CLI coverage. Two incomplete concurrent original reports were rejected and repeated in full before the final profile export. [OpenSpec strict](openspec.json): 54/54 items valid, not product proof.

Use the product and verifier revisions in the [manifest](manifest.json), pinned upstream `0be8aa41`, and the commands in each cohort's verification directory. Run `cargo test --locked --offline --workspace --no-fail-fast`. For scope validation run `python3 verification/quality/navigation_cohorts.py <pinned-upstream> <snapshot-dir> --out <new-output.json>` after the historical cohort inventory. This uses real CLI and **separately built** native examples as appropriate. Swift's verifier-only example was compiled from the named verifier checkout, which differed in crates/ only by that example. The [previous public checkpoint's 19+3 selected mutation replay](../1703654/public-c4ad7f0-replay/manifest.json) is not attributed to this product.

On this exact product, [19/19 selected workspace faults](workspace-mutations.json) and [3/3 selected adapter faults](adapter-mutations.json) compiled and were killed by named failing tests. No survivor, timeout, unbuildable or unmatched workspace fault was credited. [Scope and checksums](mutation-manifest.json); not a whole-program mutation score.
