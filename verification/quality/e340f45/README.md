# Phase 10: local graph, watcher and client behavior

Product [`e340f45da54f`](https://github.com/zanedonovan/codeweave/commit/e340f45da54f9c1c6636118b89df9e516c64ce91) against [the pinned original](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b). [Exact subjects and commands](manifest.json). **Full functional equivalence and 100% Rust coverage remain unproven.** No model or token-efficiency benchmark and no release qualification.

## Original tests, executed on both sides

| Operation / observer | Attempted runtime rows | Reference passed | Native direct passed |
|---|---:|---:|---:|
| [Previous five original-body groups](whole-body-raw.json) | 335 | 335 | 331 |
| [local-cpp](local-cpp.json) | 38 | 38 | 36 |
| [local-query](local-query.json) | 26 | 26 | 26 |
| [local-sync](local-sync.json) | 47 | 47 | 47 |
| [local-storage](local-storage.json) | 20 | 20 | 19 |
| [local-install](local-install.json) | 28 | 27 | 4 |
| **Total** | **494** | **493** | **463** |

[All newly failing assertions, refusals and original assertionless rows](local-parity-summary.json). The search primitive passed its 26 selected bodies; 17 other assertions about the reference renderer were **not** run on Rust. Separate [dual-server presentation observation](local-render.json) does not promote them. The 28 installer rows use 23 declaration sites, including five shared contracts under two parameter values and one unasserted original execution; [explicit preparation+install](local-install.json) passed 11/28 and is not added to the direct total. See [Pi/three real stdio configs](local-pi.json) and [OS notification vs suppressed notification](local-notifications.json). No real user configuration was changed.

The C++ library group still refuses original global friend/out-of-scope macro fixtures; the native SQLite backend reports its genuine driver instead of pretending to be node:sqlite. Four historical resolver raw failures have separately exercised [real C#/Go and dialect-sensitive Scala controls](whole-body-decision.json); never counted as four raw passes. The source-adjusted historical 335 decision is **True**; it is not an adjudication of all new installer/grammar differences. [Local workspace discovery](local-sync.json) covers 22/34 original sync cases plus all 25 workspace cases; scoped publication, unimported global-name fallback and other untested conditions remain open.

Across all scopes, **489 distinct original declaration sites** now have a whole-body pair. 737/2,915 static original declarations have *any attributable pair*, including much weaker fixture projections; these are not all passes or exhaustive semantic tests. 2,178 sites have none in this [census](vitest-inventory.json).

## Separate original-source comparisons

The [81 fixture comparison](source-truth.json) raw exact inclusion passes: **False**; grounded comparison with separately exercised, predefined source evidence: **True**. [Lost/new paired witnesses](witness-delta.json) compare against 92e0783. [Same public repository](public-graph.json): 1055 identically hashed input files, 493 indexed in Rust; exact caller, affected-test and decoy controls for full and scoped inputs: **True**. Both real [CLI and stdio MCP/sync](public-sync.json) compared on the same public source and edit: **True**. The wider graph does not match by counting all edges; consult the natural-identity diffs. [48-file polyglot corpus](polyglot.json) is separate. [Transcribed CLI assertions](cli-assertions.json) versus [explicit secure checkout](cli-explicit.json) represent two distinct modes.

## Rust test/coverage gates

416 passed and **one failed** on the unmodified product SHA: the expected-error list still included two recoveries. A separate [complete workspace run](corrected-workspace.json) of **417/417** passed on test-only correction `e5d7798`. All 260 raw golden data cases were retained: 244 exact, 16 known differences. The original source SHA and original-run profiles including the failed assertion are used for coverage below; corrected-run profiles are not mixed in. First-party workspace-only: 28,683/30,854 lines and 8,814/11,700 branch outcomes. Workspace with instrumented external CLI runs: **28,899/30,854 lines and 9,009/11,700 branch outcomes**. The original-derived kernel is separate: 15,379/17,283 and 4,379/6,162. [Per-file combined report](coverage-workspace-and-external.json), [confirmed line gaps](merged-line-gaps.json), [branch/region gaps](uncovered.json), [OpenSpec validation](openspec.json). No exemption for untested first-party production files; generated grammar C/registry dependencies and non-Rust support utilities are not in Rust coverage. The three release-profile probes do not inflate production CLI coverage.

Reproduce on Linux with the product and verifier SHAs in the manifest. Run `run_reference.py`, `run_source_truth.py`, `public_graph.py --strict`, `public_sync.py` and `run_whole_bodies.py --diagnostic`. Build the `cg-extract` example `portable_body_probe` and `cg-core` examples `query_syntax`, `watch_storage_probe` (last: `--features verification-probes`) from the product commit. Use those examples or the actual CLI with `verification/{cpp_boundaries,query_explore,watch_storage,sync_workspace,installer_bodies}` on the same pinned upstream. Raw nonzero strict exits on known disagreements are expected and reported; an adapter/compile failure is not a successful behavioral observation.

**Independent mutation replay:** [workspace](mutations.json) 19/19 named faults killed; [MCP adapter](adapter-mutations.json) 3/3. Each suite used the frozen product, a separate target and clean baselines. This is not exhaustive mutation coverage.
