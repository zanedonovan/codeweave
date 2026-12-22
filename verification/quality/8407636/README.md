# Phase 8: original test bodies, source fidelity and Rust coverage

**360/360 locked workspace tests passed. The source-checked gate for 81 selected projects passes. Exact reference reproduction, the 70-case resolver suite and 100% Rust coverage do not.** No token or speed benchmark ran.

[Manifest](manifest.json): clean Linux product `840763626cffa5c3699b6ec2b7af7439c247293c`; executable SHA-256 `301eb91c86c621bbbc7e556c31792f517a7713ac6da6fd0c35dab72a94371720`; evidence runners `e8bb51f14dd778cbc86a5be6f5a2e4c37dce3b02` with identical runtime source and lockfile. Reference [SpannerCG at 0be8aa4](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b), using local SQLite. The cloud backend/IAM and an import-compatible TypeScript API are excluded; unknown end-user behavior is not exempt.

## How many actual upstream tests ran?

| Boundary | Original | Rust |
|---|---:|---:|
| [Corpus/config, actual CLI](portable-bodies.json) | 14/14 | 14/14 |
| [Extraction and detection](extraction-bodies.json), direct Rust library | 130/130 | 130/130 |
| [More extraction](extended-extract.json), direct Rust library | 116/116 | 116/116 |
| [Graph read API](extended-graph.json), CLI-backed adapter | 5/5 | 5/5 |
| [Resolution, CLI index and resulting SQLite facts](resolution-bodies.json) | 70/70 | **40/70** |

**305/335 distinct, unchanged Vitest bodies** passed on Rust. The 246 library tests are not CLI E2E. Two graph tests check array shape, not edge completeness. The [6 Java factory tests](java-factory.json) are a subset of the 70. [Case linkage](vitest-inventory.json): 600/2,915 static declaration sites in 50/227 files have a paired body, fact projection or graph observation; 2,315 lack direct evidence. Linked sites are **not** tests passed. Dynamic parameter expansions are not counted as separate static sites. The independent extractor projection was 242/260 exact, not 260 entire tests.

[All 30 remaining resolver cases](resolution-open.json) have exact original title, line and phase: 26 executed with differing assertions, 4 stopped before assertions at indexing. Newly passing since phase 7: lines 3616, 3635, 3881, 3900, 4092, 4885; previously passing now failing: 0. No refusal counted as a pass.

[Go compiler counterexample, L4043](go-multivalue.json): the literal asks for a call on an unbound two-result `(*Foo, error)` expression. Literal rejected by the official compiler; assigning both results and testing the error compiled. Observed original/Rust static `caller→Build` pairs on the literal: 1/0; on the corrected form: 1/0. The raw unchanged test stays red; this does not exempt any other case.

## Same sources, separate gates

All 81 [synthesis](synthesis-all-static.json), [framework](framework-integrations.json) and [application](native-and-app.json) inputs index on both engines. Matched original relationships: synthesis 72/75; framework cross-file 35/42, tagged 5/9, route 4/4; application cross-file 15/25, tagged 5/14, route 1/1. The domains overlap. [Phase 7→8](witness-delta.json): 0 gained and 0 lost original witness-domain pairs.

[Source-checked result](source-truth.json): 3 legacy omissions + 17 separately controlled semantics ([previous policy](additional-source-controls.json), [new 12 graph and public-navigation controls](source-navigation.json)); no other failing conditions on those 81. This is not a census of Rust-only false positives. [Native registration sites](native-sites.json) in SDK-incomplete inputs are ranges of syntax, not callable implementations. For [Go gRPC](grpc-registration.json), real local RPCs distinguish a registered implementation from a fictitious direct call; removing registration or mutating the descriptor yielded Unimplemented for both tested operations. [Vuex](vuex.json), [RN events](rn-events.json), and [JSX render](jsx.json) test other kinds of possible navigation, not observed rendering or device delivery.

[Exact public Git source](public-graph.json), `f8a0bbf`, passed all named source-grounded caller/callee, affected-test and wrong-receiver checks:
- Full: 1055 files supplied; 493 indexed; 8,021 shared declarations; 663/6,619 shared reference cross-file call sites; 43/32 affected tests (original/Rust).
- Scoped: 25 files supplied; 20 indexed; 279 shared declarations; 14/209 shared reference cross-file call sites; 7/7 affected tests (original/Rust).

[Actual MCP and incremental edit](public-sync.json): paired CLI/MCP checks pass; each engine's entire normalized post-sync graph equals its own clean rebuild. Comparing shared call counts is **not** ground-truth recall. [48-file polyglot input](polyglot.json): 1291/1293 reference declaration identities; 1581 shared edge sites, 236 original-only, 28 Rust-only. See the [earlier isolated HOC declaration controls](../1d543ae/public-declaration-delta.json). Eight *transcribed*, separate CLI scenarios still pass [2/8 by default](cli-assertions.json) and [8/8 with explicit secure local checkout](cli-explicit.json); original 8/8. No remote local-file fallback.

## Coverage: target not met

| Rust source group | Workspace: covered lines; branches | Workspace + external exercises |
|---|---|---|
| First-party, excluding separately listed test-only modules | 24,699/26,604; 7,470/9,882 | **24,880/26,604; 7,634/9,882** |
| Original-derived kernel | 15,290/17,277; 4,307/6,158 | 15,342/17,277; 4,361/6,158 |

First-party still misses 1,724 lines and 2,248 branch outcomes. [Workspace](coverage-workspace.json) · [Combined](coverage-workspace-and-external.json) · [External production CLI only](coverage-runtime-binary.json) · [Uncovered paths](uncovered.json). Generated grammar C, dependencies and ancillary non-Rust utilities are outside these denominators. Uninstrumentable files are listed in the manifest. The separate library probe is not part of CLI LLVM coverage. [OpenSpec strict](openspec.json): 19/19; this validates specification structure, not production readiness.

### Reproduce

Use the product and verifier revisions in the manifest. Run `verification/quality/run_reference.py`, followed by `run_source_truth.py` with that real raw exit code and its output. Run `public_graph.py --strict` and `public_sync.py` against the pinned public snapshot using separate local SQLite stores. Run the independent original-body tools in `verification/portable_bodies`, `extraction_bodies`, `extended_bodies` (both profiles) and `resolution_bodies`; give the library profiles the separately compiled Rust `portable_body_probe` example. The strict resolver test is expected to **fail** at this revision. The adjacent `go_multivalue.py` takes the original checkout, exact Rust binary and output path; Go must be on PATH.

**Independent mutation replay:** [workspace](mutations.json) 19/19 named faults killed; [MCP adapter](adapter-mutations.json) 3/3. Each suite used the frozen product, a separate target and clean baselines. This is not exhaustive mutation coverage. The failed initial workspace link (disk capacity) was not counted: 15 already linked, byte-verified instrumented executables were relocated, then the whole locked workspace command completed; all 74 coverage objects were retained for export.
