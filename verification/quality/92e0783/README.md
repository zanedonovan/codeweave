# Phase 9: original test bodies, source fidelity and Rust coverage

**394/394 locked workspace tests passed. The source-checked gate for 81 selected projects passes. Exact reference reproduction, the 70-case resolver suite and 100% Rust coverage do not.** No token or speed benchmark ran.

[Manifest](manifest.json): clean Linux product `92e07832e93bfc24fff3c62bf2ad00bc728688f0`; executable SHA-256 `e66e24f102107637d6993967232c6e63c915e984c1207e7f5b2997ece6402231`; evidence runners `4d19558253ca03f3dfd2dc29b501fe95aa1b224f` with identical runtime source and lockfile. Reference [SpannerCG at 0be8aa4](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b), using local SQLite. The cloud backend/IAM and an import-compatible TypeScript API are excluded; unknown end-user behavior is not exempt.

## How many actual upstream tests ran?

| Boundary | Original | Rust |
|---|---:|---:|
| [Corpus/config, actual CLI](portable-bodies.json) | 14/14 | 14/14 |
| [Extraction and detection](extraction-bodies.json), direct Rust library | 130/130 | 130/130 |
| [More extraction](extended-extract.json), direct Rust library | 116/116 | 116/116 |
| [Graph read API](extended-graph.json), CLI-backed adapter | 5/5 | 5/5 |
| [Resolution, CLI index and resulting SQLite facts](resolution-bodies.json) | 70/70 | **66/70** |

**331/335 distinct, unchanged Vitest bodies** passed on Rust. The 246 library tests are not CLI E2E. Two graph tests check array shape, not edge completeness. The [6 Java factory tests](java-factory.json) are a subset of the 70. [Case linkage](vitest-inventory.json): 600/2,915 static declaration sites in 50/227 files have a paired body, fact projection or graph observation; 2,315 lack direct evidence. Linked sites are **not** tests passed. Dynamic parameter expansions are not counted as separate static sites. The independent extractor projection was 242/260 exact, not 260 entire tests.

[All 4 remaining resolver cases](resolution-open.json) have exact original title, line and phase: 4 executed with differing assertions, 0 stopped before assertions at indexing. Newly passing since phase 8: lines 3414, 3440, 3526, 3554, 3581, 3682, 3704, 3723, 3817, 3835, 4135, 4176, 4231, 4253, 4276, 4295, 4362, 4397, 4426, 4486, 4536, 4567, 4598, 4654, 4680, 4741; previously passing now failing: 0. No refusal counted as a pass.

[Go compiler counterexample, L4043](go-multivalue.json): the literal asks for a call on an unbound two-result `(*Foo, error)` expression. Literal rejected by the official compiler; assigning both results and testing the error compiled. Observed original/Rust static `caller→Build` pairs on the literal: 1/0; on the corrected form: 1/1. The raw unchanged test stays red; this does not exempt any other case.

[All 335 source-grounded decisions](whole-body-decision.json): 4 exact raw failures have separately exercised compiler/graph/caller/callee controls; 0 failures remain after those controls. Source-adjusted result for these selected cases: **True**. This replay used local independently built artifacts; it cannot attest a downloaded release. C# default access and Go multiple-return checks are backed by actual compilers. The unversioned plain-class fixture is legal on Scala 3, rejected on Scala 2. [Both actual compilers and warm public CLI controls](whole-body-dialect.json) test the same bytes under explicit build metadata and the genuinely portable case-class alternative, including a same-name decoy. [Nominal source controls](nominal-navigation.json) exercise Swift, C# and Dart; none of those language subsets proves arbitrary runtime dispatch. Passing corrected bodies does not turn the unchanged raw counterexample green.

## Same sources, separate gates

All 81 [synthesis](synthesis-all-static.json), [framework](framework-integrations.json) and [application](native-and-app.json) inputs index on both engines. Matched original relationships: synthesis 72/75; framework cross-file 35/42, tagged 5/9, route 4/4; application cross-file 15/25, tagged 5/14, route 1/1. The domains overlap. [Phase 8→9](witness-delta.json): 0 gained and 0 lost original witness-domain pairs.

[Source-checked result](source-truth.json): 3 legacy omissions + 17 separately controlled semantics ([previous policy](additional-source-controls.json), [new 12 graph and public-navigation controls](source-navigation.json)); no other failing conditions on those 81. This is not a census of Rust-only false positives. [Native registration sites](native-sites.json) in SDK-incomplete inputs are ranges of syntax, not callable implementations. For [Go gRPC](grpc-registration.json), real local RPCs distinguish a registered implementation from a fictitious direct call; removing registration or mutating the descriptor yielded Unimplemented for both tested operations. [Vuex](vuex.json), [RN events](rn-events.json), and [JSX render](jsx.json) test other kinds of possible navigation, not observed rendering or device delivery.

[Exact public Git source](public-graph.json), `f8a0bbf`, passed all named source-grounded caller/callee, affected-test and wrong-receiver checks:
- Full: 1055 files supplied; 493 indexed; 8,021 shared declarations; 663/6,619 shared reference cross-file call sites; 43/32 affected tests (original/Rust).
- Scoped: 25 files supplied; 20 indexed; 279 shared declarations; 14/209 shared reference cross-file call sites; 7/7 affected tests (original/Rust).

[Actual MCP and incremental edit](public-sync.json): paired CLI/MCP checks pass; each engine's entire normalized post-sync graph equals its own clean rebuild. Comparing shared call counts is **not** ground-truth recall. [48-file polyglot input](polyglot.json): 1291/1293 reference declaration identities; 1581 shared edge sites, 236 original-only, 28 Rust-only. See the [earlier isolated HOC declaration controls](../1d543ae/public-declaration-delta.json). Eight *transcribed*, separate CLI scenarios still pass [2/8 by default](cli-assertions.json) and [8/8 with explicit secure local checkout](cli-explicit.json); original 8/8. No remote local-file fallback.

## Coverage: target not met

| Rust source group | Workspace: covered lines; branches | Workspace + external exercises |
|---|---|---|
| First-party, excluding separately listed test-only modules | 27,889/30,027; 8,561/11,394 | **28,095/30,027; 8,745/11,394** |
| Original-derived kernel | 15,328/17,283; 4,324/6,162 | 15,377/17,283; 4,376/6,162 |

[Precisely unhit line locations](merged-line-gaps.json) are derived from the exact same LLVM objects/profiles; only files whose LCOV DA counts match LLVM JSON summaries are listed. Files with discrepancies are enumerated, never silently reported as covered. First-party still misses 1,932 lines and 2,649 branch outcomes. [Workspace](coverage-workspace.json) · [Combined](coverage-workspace-and-external.json) · [External production CLI only](coverage-runtime-binary.json) · [Uncovered paths](uncovered.json). Generated grammar C, dependencies and ancillary non-Rust utilities are outside these denominators. Uninstrumentable files are listed in the manifest. The separate library probe is not part of CLI LLVM coverage. [OpenSpec strict](openspec.json): 28/28; this validates specification structure, not production readiness.

### Reproduce

Use the product and verifier revisions in the manifest. Run `verification/quality/run_reference.py`, followed by `run_source_truth.py` with that real raw exit code and its output. Run `public_graph.py --strict` and `public_sync.py` against the pinned public snapshot using separate local SQLite stores. Run the independent original-body tools in `verification/portable_bodies`, `extraction_bodies`, `extended_bodies` (both profiles) and `resolution_bodies`; give the library profiles the separately compiled Rust `portable_body_probe` example. The strict resolver test is expected to **fail** at this revision. The [pinned Go control](../8407636/go_multivalue.py) takes the original checkout, exact Rust binary and output path; Go must be on PATH.

**Independent mutation replay:** [workspace](mutations.json) 19/19 named faults killed; [MCP adapter](adapter-mutations.json) 3/3. Each suite used the frozen product, a separate target and clean baselines. This is not exhaustive mutation coverage.
