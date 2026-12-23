# Independent checks

The reference is SpannerCG [`0be8aa41`](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b). Test inputs are small public examples or authored fixtures. The product never invokes the reference implementation.

See [behavioral-test inventory and scope](BEHAVIOR-PARITY.md) for what has actually been compared with the reference, separately from Rust line coverage.

## Latest measured snapshot: `92cb6e3`

[Independent phase 25 report](92cb6e3/README.md): **702/702 Rust workspace tests passed** (0 failed, 0 ignored); 19/20 newly replayed paired invocations passed raw. The [full selected body ledger](92cb6e3/whole-parity-summary.json) records **1665/1996** raw native passes. Of 2,920 identified original declarations, 1,003 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `908999e`

[Independent phase 24 report](908999e/README.md): **686/686 Rust workspace tests passed** (0 failed, 0 ignored); 36/54 newly replayed paired invocations passed raw. The [full selected body ledger](908999e/whole-parity-summary.json) records **1643/1976** raw native passes. Of 2,920 identified original declarations, 1,020 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `7163ae0`

[Independent phase 23 report](7163ae0/README.md): **670/670 Rust workspace tests passed** (0 failed, 0 ignored); 68/123 newly replayed paired invocations passed raw. The [full selected body ledger](7163ae0/whole-parity-summary.json) records **1607/1922** raw native passes. Of 2,920 identified original declarations, 1,055 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `907cf21`

[Independent phase 22 report](907cf21/README.md): **659/659 Rust workspace tests passed** (0 failed, 0 ignored); 129/168 newly replayed paired invocations passed raw. The [full selected body ledger](907cf21/whole-parity-summary.json) records **1539/1799** raw native passes. Of 2,920 identified original declarations, 1,130 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `8ec7594`

[Independent phase 21 report](8ec7594/README.md): **637/637 Rust workspace tests passed** (0 failed, 0 ignored); 100/127 newly replayed paired invocations passed raw. The [full selected body ledger](8ec7594/whole-parity-summary.json) records **1410/1631** raw native passes. Of 2,920 identified original declarations, 1,231 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `94abbb4`

[Independent phase 20 report](94abbb4/README.md): **618/618 Rust workspace tests passed** (0 failed, 0 ignored); 85/120 newly replayed paired invocations passed raw. The [full selected body ledger](94abbb4/whole-parity-summary.json) records **1310/1504** raw native passes. Of 2,920 identified original declarations, 1,342 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `5322e00`

[Independent phase 19 report](5322e00/README.md): **597/597 Rust workspace tests passed** (0 failed, 0 ignored); 67/88 newly replayed paired invocations passed raw. The [full selected body ledger](5322e00/whole-parity-summary.json) records **1224/1384** raw native passes. Of 2,920 identified original declarations, 1,462 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `3ca6d50`

[Independent phase 18 report](3ca6d50/README.md): **574/574 Rust workspace tests passed** (0 failed, 0 ignored); 57/81 newly replayed paired invocations passed raw. The [full selected body ledger](3ca6d50/whole-parity-summary.json) records **1152/1296** raw native passes. Of 2,920 identified original declarations, 1,549 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `78fc162`

[Independent phase 17 report](78fc162/README.md): **552/552 Rust workspace tests passed** (0 failed, 0 ignored); 105/121 newly replayed paired invocations passed raw. The [full selected body ledger](78fc162/whole-parity-summary.json) records **1091/1215** raw native passes. Of 2,920 identified original declarations, 1,617 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `14659ce`

[Independent phase 16 report](14659ce/README.md): **538/538 Rust workspace tests passed** (0 failed, 0 ignored); 74/118 newly replayed paired invocations passed raw. The [full selected body ledger](14659ce/whole-parity-summary.json) records **982/1094** raw native passes. Of 2,920 identified original declarations, 1,718 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `57dc010`

[Corrected independent report](57dc010/README.md): **521/521 Rust workspace tests passed** (0 failed, 0 ignored); 91/93 newly replayed original bodies passed raw. The [full selected body ledger](57dc010/whole-parity-summary.json) records **908/976** raw native passes. Of 2,920 identified original declarations, 1,804 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `10e5f3c`

[Corrected independent report](10e5f3c/README.md): **503/503 Rust workspace tests passed** (0 failed, 0 ignored); 6/6 checks for the previous failures and their new counterexamples passed. The [full selected body ledger](10e5f3c/whole-parity-summary.json) records **815/883** raw native passes. Of 2,920 identified original declarations, 1,854 still lack case-linked paired evidence. Strict 100% Rust coverage and full local behavioral parity remain open. No stable release or token claim.

## Previous snapshot: `107b9ad` (workspace red)

[Phase 14 independent report](107b9ad/README.md). **497 passed, four failed** in the Rust workspace. **815/883** paired unchanged upstream invocations passed, including 81/81 in the four newly measured cohorts. The 81-project and 335-body source-qualified gates do not cover the whole product; 1,854 of the 2,920 identified original declarations still have no case-linked paired evidence and Rust coverage remains below 100%. The old failed assertions have not been removed.

## Previous snapshot: `582ad98`

[Full report and reproducible evidence](582ad98/README.md). **478/478** Rust workspace tests passed. **729/802** raw paired runs passed on the port: 72 substantive mismatches plus one unasserted original installer. The 81-case and 335-case source-qualified gates passed on their finite scopes; neither full parity nor 100% Rust coverage is established.

## Previous snapshot: `1703654`

[Full report and reproducible evidence](1703654/README.md). **461/461** Rust workspace tests passed. Of **688** paired runs of unchanged upstream test bodies, **632** passed on the port. The other 56 comprise **55** where the original passed an assertion and **one** installer case in which the original made no assertion. These are raw outcomes, not 55 proven product defects.

The 55 include 23 installer cases, eight file/symbol queries, six legacy configuration cases and four same-name navigation cases. The [profile breakdown](1703654/whole-parity-summary.json) separates presentation and policy differences from graph errors. [2,025 of 2,915 upstream test declarations](1703654/vitest-inventory.json) have no case-linked evidence. Full parity, 100% code coverage and release qualification remain open.

## Historical snapshot: `e75ebbb`

[322 workspace tests, full public-repository E2E, source-corrected and raw parity, coverage and exact remaining relationships](e75ebbb/README.md). The measured real-project gate and explicit local CLI pass. Raw reference, adjudicated-source and 100% coverage gates still fail.

## Frozen `c84f566`

[Independent workspace, source-level parity, real-repository E2E, actual CLI assertions and coverage](c84f566/README.md). **297/297** Rust workspace tests pass; the real-project semantic, original-reference, adjudicated-source and 100% coverage gates still fail.

## Frozen `20be570`: local execution works; full parity and coverage do not

The [locked Linux workspace](20be570/manifest.json) passed **272/272 tests**, with none skipped. On the [same executable](20be570/local-only.json), the CLI indexed a new Python project under a Linux socket-denying filter, with an empty home, no credentials and no usable programs on PATH. After removing the source checkout, two new CLI processes found the stored source line and the exact `total → cents` call. This establishes that these operations do not require Google, a server, or a daemon. The verifier, not the product, needs libseccomp.

| Check on the same instrumented executable | Result |
|---|---|
| [45 projects from 15 original synthesis suites](20be570/synthesis-all-static.json) | **45/45 indexed, 72/75 exact reference endpoint pairs** (was 43/45 and 44/75). All 23 C function-pointer pairs and six Laravel pairs matched. The first example of each of the 15 suites matched [44/47](20be570/synthesis-first.json). These are small fixtures, not a population-wide accuracy estimate. |
| [22 original framework integrations](20be570/framework-integrations.json) | **21/22 indexed**; Kotlin class-name collision across packages still fails to parse. **15/42** reference cross-file, **4/4** outgoing route, **0/9** tagged synthesis pairs. Categories overlap. |
| [14 additional app/native projects](20be570/native-and-app.json) | All indexed; **8/25** cross-file pairs, **0/14** tagged synthesis pairs, **0/1** route pair. Missing Expo/React Native bridges and Go Gin middleware remain distinct from the covered React Router JSX pattern. |
| [48 files with 1,293 natural declaration spans](20be570/polyglot.json) | All spans matched. 1,582 edge sites in both, 235 only in the reference, 25 only in Rust. Of 162 reference call sites, 74 matched; one Rust-only site. Of the 88 reference-only calls, [previous source triage](20be570/call-triage.json) found 59 contradicted, 18 supported but missing, five framework-level, six unverified. All ten hand-labelled positive symbol pairs and none of five prohibited pairs were emitted by the port. No cost or token benchmark. |
| [Read-only MCP](20be570/mcp.json), [service](20be570/http-and-stdio.json), [literal search](20be570/source-search.json) | Nine opt-in tools exercised; remote reader without checkout. During 24 publishes, 96 reads saw both revisions and no mixed snapshot. |

**Three source-based abstentions.** On the [six paired controls](20be570/adjudicated.json), all supported relationships were found and none forbidden or unestablished were emitted. In the original MediatR sample, `ThingsController.Notify → Handle` calling `Publish` on declared `ISender` is contradicted by that interface: 3/3 supported, the fourth declined. Changing the receiver to `IMediator` gives 4/4. The Vuex example lacks the imported store, so `bootstrap → login` is unestablished (1/1 supported elsewhere); supplying the module registration gives 2/2. Celery lacks the imported app used by the `crunch` task, so `handle_request → crunch` is unestablished (2/2 supported elsewhere); adding the actual local `Celery()` constructor gives 3/3. These explain the three omissions in the 45-project table **only**, not all missing relationships. Two additional nested Nix setting relationships are outside the original graph.

The raw [reference-inclusion](check_reference.py) and [coverage](check_coverage.py) gates both returned **1**. The stricter raw reference metric remains unmodified. A future source-correct acceptance policy could separately pre-register exact fixture bytes + endpoint identities for adjudicated differences and require positive/negative/counterfactual checks on every candidate. It should not silently waive unrelated omissions or replace the raw report.

| Rust lines / branch outcomes | [Workspace tests](20be570/coverage-workspace.json) | [Workspace + external fixture runs](20be570/coverage-workspace-and-external.json) |
|---|---|---|
| Port-owned source and build scripts | 18,543/19,848 · 5,085/6,614 | **18,674/19,848 (94.09%) · 5,195/6,614 (78.55%)** |
| Port-owned, minus five separate test-only source modules | 17,218/18,515 · 5,071/6,600 | **17,349/18,515 (93.70%) · 5,181/6,600 (78.50%)** |
| Upstream-derived Rust kernel | 15,247/17,263 · 4,276/6,152 | **15,250/17,263 (88.34%) · 4,284/6,152 (69.64%)** |

54 workspace objects; 282 workspace profiles, 604 with external verification. The [runtime-only linked CLI](20be570/coverage-runtime-binary.json) is a separate denominator; [per-file gaps](20be570/uncovered.json) include the Rust kernel. Test-only code, machine-generated C grammars, third-party packages and missing instrumentation are distinguished in the coverage reports. Native Mac/Linux matrix evidence, when available, belongs to its exact hosted runner/commit, not this Linux test count.

**Selected mutations.** The [19 workspace faults](20be570/mutations.json) and [three MCP adapter faults](20be570/adapter-mutations.json) were independently introduced into disposable copies of the exact source, using separate Cargo targets and green controls. All 22 caused their designated tests to fail; none survived, failed compilation, timed out or were inapplicable. These are selected faults, not a whole-program mutation score.

**Next work:** verify the unsupported Spring dependency injection/property binding and MyBatis interface-to-XML pairs; fix the remaining Kotlin parse refusal; evaluate source-backed native app bridges and C++/Objective-C receiver/override rules. Expand meaningful guard tests for the native C++, Java, TS, C#, Swift visitors, Vuex and general resolver rather than compiling out untested conditions. Do not equate any single fixture family, platform, or 100% threshold with functional equivalence.

## Previous: frozen `baf1569`: acceptance still fails

[242/242 Linux tests and immutable binary hash](baf1569/manifest.json) · [contracts](baf1569/contracts.json) · [uncovered source locations](baf1569/uncovered.json). No tests failed or were ignored. The counts below are measurements of this commit, not a feature-completeness percentage.

| Exact same-input check | Result |
|---|---|
| [45 original synthesis projects](baf1569/synthesis-all-static.json) | 43/45 indexed; 44/75 reference endpoint pairs recovered (previously 34/75). C function-pointer dispatch 4/23, Laravel 0/6, MediatR 0/4, Celery 2/3, Vuex 1/2. All ten remaining labelled families matched on these examples; two extra Nix pairs. Both C failures, the inline `#ifdef` command table (`cmds.h`) and Zend-style cast/typedef (`rc.c`), remain in the denominator. The smaller [15-suite first-file set](baf1569/synthesis-first.json) is 35/47, not additional evidence to sum. |
| [22 framework integrations](baf1569/framework-integrations.json) | 21/22 indexed. 7/42 cross-file, 3/4 outgoing route, 0/9 specially-labelled pairs. The Kotlin cross-package name collision aborted on `AlphaBar.kt`. [14 additional mobile/app projects](baf1569/native-and-app.json) all indexed: 8/25 cross-file, 0/1 route, 0/14 specially labelled. Categories overlap. |
| [48 files, 1,293 unique declaration spans](baf1569/polyglot.json) | All spans agree; 1,582 edges shared, 235 only upstream, 25 only here. Calls: 74/162 plus one port-only. Of the 88 missing calls, [source review](baf1569/call-triage.json) found 59 contradicted, 18 supported, 5 framework-level and 6 unverified. These are not 88 proven false negatives. The two graph implementations found 10/10 separate hand-labelled positive pairs; the port admitted 0/5 prohibited pairs versus 3/5 in the reference. |
| [Parser source oracle](../../crates/extract/tests/VITEST-ORACLE.md) | 242/260 direct original examples match complete raw graph records, 18 parse refusals. Some are intentionally malformed (`broken.php`, `broken.ts`), others expose real native grammar limits (C++ operators, Metal shader, Kotlin class). Separate C function-pointer sweep: 31/31 intermediate records, not final caller-graph parity. These 242 inputs are distinct from the 242 test functions in the workspace. |
| [HTTP/stdio and snapshots](baf1569/http-and-stdio.json) · [literal search](baf1569/source-search.json) · [MCP tool calls](baf1569/mcp.json) | The same executable exposed all nine opt-in tools, returned stored source to a reader without a checkout, and produced zero mixed-revision results during 24 publishes and 96 reads. 64 literal queries checked against a sequential scan. Not a matched-agent cost or latency benchmark. |

| Rust lines / branch outcomes | [Workspace tests](baf1569/coverage-workspace.json) | [Workspace + external fixture processes](baf1569/coverage-workspace-and-external.json) |
|---|---|---|
| All port-owned source/build files | 15,897/16,968 · 4,161/5,340 | 16,019/16,968 (94.41%) · 4,265/5,340 (79.87%) |
| Port-owned without five separate test-only source modules | 14,572/15,635 · 4,147/5,326 | 14,694/15,635 (93.98%) · 4,251/5,326 (79.82%) |
| Original-derived native Rust kernel | 15,224/17,258 · 4,262/6,146 | 15,227/17,258 (88.23%) · 4,270/6,146 (69.48%) |

49 executable objects, 277 workspace profiles; 593 profiles after public-CLI fixtures. Runtime-only coverage of [the exact linked CLI](baf1569/coverage-runtime-binary.json) has a different denominator: tests and unlinked library/build-script code are not represented. Missing instrumentation for two declaration-only src files and three raw test fixtures is reported, not assigned 100%. Compiler-generated C and third-party crates are not Rust workspace coverage. Both strict checks return nonzero:

```sh
python3 verification/quality/check_reference.py verification/quality/baf1569
python3 verification/quality/check_coverage.py verification/quality/baf1569/coverage-workspace-and-external.json
```

### Source-grounded controls (not the reference-inclusion gate)

An independent [six-workload adjudication](baf1569/adjudicated.json) checks exact reference relationships against source and package contracts. Each repaired fixture changes just the missing source evidence; it does not replace the original. For example, the original deliberately used `ISender.Publish`. In the [MediatR type contract](https://github.com/LuckyPennySoftware/MediatR/tree/v12.4.1/src/MediatR), `IPublisher` owns that method, `ISender` does not, and `IMediator` supports both. No extension method is present in the input.

| Fixture | Source-supported pairs found on `baf1569` | Unjustified/contradicted pairs emitted |
|---|---:|---:|
| Original MediatR / same controller after `ISender → IMediator` | 0/3 · 0/4 | 0/1 · 0/0 |
| Original Vuex with no `./store` / explicit real store registration | 1/1 · 2/2 | 0/1 · 0/0 |
| Original Celery with external unproved app / add actual imported `Celery()` construction | 2/2 · 2/3 | 0/1 · 0/0 |

No additional specially tagged pairs in these six runs. The repaired Celery fixture exposes a real static import/ownership gap even though abstention on the original was correct. The original implementation emits all three unsupported/contradicted reference pairs. These cases are reviewed positive and negative controls for bounded syntax, **not** a general precision score or executed framework runtime. Re-run: `python3 verification/quality/adjudicated.py /path/to/clean-built-reference /path/to/codeweave --out /tmp/observed.json`. Exits 1 for any missed supported, unexpected or unreviewed tagged pair. It does not weaken the independent exact-reference gate.

[The 19 predeclared workspace faults](baf1569/mutations.json) were independently re-run on the same frozen revision: all killed by named failing regression tests after a green control; zero survivors, timeouts, unviable or unmatched cases. [Three separately built MCP mutations](baf1569/adapter-mutations.json) also passed the candidate-bound checks (explicit tool allowlist, received bytes, returned bytes). They used an entirely separate disposable source and Cargo target. These are selected mutation sets, not whole-program adequacy.

## Previous: frozen `b9ab135`

[Manifest, binary hash and 198 test names](b9ab135/manifest.json) · [command, language and framework matrix](b9ab135/contracts.json). The locked Linux workspace passed **198/198 tests**. Separately, the [original](upstream-integration-results.json) passed **69/69** tests in 16 original test files. Passing either suite is not [full graph parity](b9ab135/framework-integrations.json).

| Same-input comparison | Result |
|---|---|
| [48 files, 1,293 natural symbol spans](b9ab135/polyglot.json) | All spans agree. 1,582 edge sites in both, 235 only in the reference, 23 only in Codeweave. Of 162 reference call sites, 74 agree; one port-only call site. Both find ten hand-labelled positive symbol pairs; zero of five prohibited pairs in the port. These labels are not a general recall estimate. |
| [15 synthesis suites, first static example](b9ab135/synthesis-first.json) | 25/47 reference-tagged endpoint pairs agree; 15/15 projects indexed, two additional Rust pairs. On the [broader 45-project set](b9ab135/synthesis-all-static.json), **34/75** agree; 43/45 projects indexed. The two C parse refusals are counted as misses. Both additional pairs link nested Nix settings. Comparison is by both natural declaration spans and relationship kind, not registration coordinates or runtime behavior. |
| [22 of 23 upstream framework integration fixtures with literal writes](b9ab135/framework-integrations.json) | Out of 42 reference cross-file pairs, **5** agree (5/36 restricting both sides to successful indexes). None of four outgoing route pairs or nine tagged synthesis pairs agree; these categories overlap, so do not sum them. Examples: Django URL → view, Flask stacked routes, React Router component, Java/Spring injection and Go gRPC. Both indexed 21; Rust rejected one Kotlin fixture with a tree-sitter parse error. |
| [Original extraction vs native](../../crates/extract/tests/extraction.rs) | 117 exact normalized raw fixture comparisons: 41 initial + 10 IaC + 56 specialist + 8 additional visitor boundaries + 2 narrow TS recovery. Separate [19-template oracle](../template/upstream.json) checks explicitly projected facts, **not** full graph equivalence. |
| [Bounded behavior demonstrated](b9ab135/independent-cross-file.json) | All three independently authored Celery/Sidekiq/Nix relationships now match. Smaller fixtures check GoFrame 2/2, OTP 4/4, typed C table 2/2, Pinia 3/3, Redux thunks 2/2. Counterexample: [17 C/OTP projects](../../crates/indexer/verification/erlang-c-dispatch.json): C reproduced 4/23 edges with two failed indexes; OTP 5/5, including an abstention test. [Nix/Terraform](b9ab135/iac.json): 26/26 selected edge sites; no deployment or evaluation. |
| [Shared MCP](b9ab135/mcp.json), [HTTP/stdio](b9ab135/http-and-stdio.json) and [code search](b9ab135/source-search.json) | All nine tools called, authenticated bridge exercised, both revisions observed across 96 reads during 24 publishes, zero mixed snapshots. 64 literal queries checked against a sequential scan (915 returned lines); source-retention revocation and database isolation verified. None of these checks measures token savings or production throughput. |

### Coverage and mutation gates

| Rust coverage scope | Locked workspace only | Workspace plus external verification |
|---|---:|---:|
| Port-owned source/build files, lines | 13,866/14,920 (92.94%) | 14,014/14,920 (93.93%) |
| Port-owned source/build files, branch outcomes | 3,532/4,624 (76.38%) | 3,650/4,624 (78.94%) |
| Port-owned excluding three test-only source modules, lines / branches | 12,798/13,844 (92.44%) / 3,522/4,614 (76.33%) | 12,946/13,844 (93.51%) / 3,640/4,614 (78.89%) |
| Original-derived Rust kernel, lines / branch outcomes | 14,937/17,247 (86.61%) / 4,111/6,140 (66.95%) | 14,960/17,247 (86.74%) / 4,136/6,140 (67.36%) |

[Workspace-only measurements](b9ab135/coverage-workspace.json) · [with external tests on the same binary and denominators](b9ab135/coverage-workspace-and-external.json) · [uncovered source locations](b9ab135/uncovered.json). The stricter row still includes inline test blocks in production files; it is not a pure runtime-instruction metric. External crates, generated grammars/scanners and non-Rust utilities are not in the Rust denominator. Uninstrumented files are listed, not assigned 100%. This is Linux coverage, not macOS/Windows certification.

**The 100% gate fails.** Run `python3 verification/quality/check_coverage.py verification/quality/b9ab135/coverage-workspace-and-external.json`. Separately, on commit [`27c04c4`](mutation-27c04c4.json) all 19 selected independent mutants were killed (zero survived, timed out, failed compilation or did not match). Real failing tests caught the origin guard and the impact-frontier lookahead after those survived on [an earlier build](mutation-b458fdf.json). [Repeated independently on the exact frozen product commit, b9ab135](b9ab135/mutations.json): 19/19 killed, none survived/timed out/failed compilation/were unmatched. Only the preselected faults are covered; it is not a whole-program mutation score.

### Check a candidate against pinned reference fixtures

Run `python3 verification/quality/check_reference.py verification/quality/b9ab135`. The current measured snapshot **fails**. To check a new candidate, point the command at a fresh directory with a manifest containing its binary SHA-256 and reports regenerated with `framework_matrix.py --all-static` and both `framework_integrations.py` modes. The gate rejects incomplete or duplicated fixture lists, changed inputs, a different binary/revision, failed publications and missing measured reference relationships. It does not award agreement for aborts. It checks inclusion of exact endpoint/kind pairs in three overlapping fixture sets, not extras, runtime equivalence, all upstream features, or absence of false positives. Conservative divergences are documented separately, not silently counted as matches. Passing this check alone does not qualify a release. To regenerate all three reports and check them in one command: `python3 verification/quality/run_reference.py --binary ./target/debug/codeweave --upstream /path/to/clean-built-reference --out /tmp/NEW-codeweave-evidence`. The output directory must not already exist. No network or Google credentials are used by the verifier.

### Additional checks on the identical frozen executable

- [Fourteen more literal original projects](b9ab135/native-and-app.json) exercise React Native, Expo, Fabric, React higher-order components, Vue stores and Gin. All indexed in both; 8/25 reference cross-file pairs agree and 0/14 specially tagged pairs agree. These categories overlap. Missing: native event-channel/bridge wiring and middleware chain evidence; ordinary graph edges can still agree. Drupal supplied no self-contained literal project in this sampler.
- [CLI runtime object only](b9ab135/coverage-runtime-binary.json): selecting the actual linked binary instead of test executables gives 12,166/13,419 instrumented port lines and 3,500/4,606 port branch outcomes with the same 695 input profiles. This removes inline test code as well as library-only and build-script code that did not link; it is **not** the whole-workspace denominator.

## Earlier measurements

- [Pinned upstream surface](upstream-surface.json): 25 explicit commands, 95 per-command option declarations, two global options, nine MCP tools, 32 grammar mappings, 31 visitor registrations, eight dedicated mixed/file extractors, 27 registered framework resolvers, 36 callback synthesis passes and two ordered Go prepasses. A parser registration or CLI spelling is not evidence that the upstream application behavior is reproduced.
- [15 upstream synthesis suites](framework-matrix-b458fdf.json): 56 literal fixture files, indexed independently. The unmodified reference at its pin produced **47 synthesized edge endpoint pairs** on these examples; Codeweave `b458fdf` matched **0/47**, including after ignoring declaration line ranges. Both named endpoint symbols already existed in the Rust graph in **45/47** cases. This isolates a project-wide resolution gap, not a syntax-support count. Fixtures, source hashes and a missing endpoint example per pass are included; not all original test assertions are rerun.
- [Measured cross-file counterexamples](framework-examples-baseline.json): the reference produced a Sidekiq enqueue-to-worker call, a Celery delay-to-task call, and a Nix option-write-to-declaration reference. At the measured stage Codeweave produced none of these three edges. Matching syntax or a complete-looking file inventory did not recover them. Regenerate on newer commits before treating them as current.
- [Real paired sessions](paired-mcp.json): two local SQLite graphs built from the same Python source. Seven semantic requests return the expected literal, and two inventory requests return nonempty responses on each server. On a 500-file graph, nine opted-in tools are callable in both. The original negotiates 2024-11-05 and emits explanatory text; in the same experiment the SDK port negotiates 2025-11-25 and emits JSON text. Neither identical response formats nor equivalent ranking are claimed.
- [Live service](sdk-live.json): real SDK stdio and authenticated HTTP bridge, missing-token denial, disabled tool, source read after moving the checkout, and 96 reads during 24 alternating publications. Every read returned matching source, symbol and revision. This tests one loopback Linux service, not an enterprise deployment.
- [Independent IaC differential](current-iac.json): on a six-file Nix/Terraform/OpenTofu fixture all 21 natural nodes and 26 edge sites matched; neither infrastructure nor the fixture code ran.
- [Point-in-time 95-call-site triage](../../crates/indexer/verification/call-triage.json): original-only sites are not necessarily missing functionality. At the recorded revision, the author classified 59 contradicted, 25 supported, 5 framework-encoded, 6 unverified. Review sampled all four classes and checked counts. These labels describe these source sites only.

## Coverage and mutations

[First clean baseline](coverage-baseline.json) (`26c6de5`, 59 Rust tests): handwritten Rust covered **4,172/5,075 instrumentable lines** and **930/1,472 LLVM branch outcomes**. The preexisting, upstream-derived Rust kernel was reported separately: **14,804/17,214 lines**, **4,023/6,116 branch outcomes**. [Uncovered positions](baseline-gaps.json) are sorted and deduplicated for authors; do not treat their count as the denominator.

[Baseline mutations](mutation-baseline.json): ten of twelve manually selected behavioral faults were killed. Relaxing the ambiguous incoming SCIP identity and doubling the source size cap both survived. This identified missing assertions, not a 0.83 whole-program mutation score. Later tests explicitly exercise both guards. [Intermediate LLVM measurement](coverage-stage.json) with official SDK and early lifecycle additions at `bcc821a`: 7,659/8,599 first-party lines (89.07%), 1,583/2,300 branch outcomes (68.83%); not a measurement of later source. A compile error, timeout or unmatched mutation location is **not** counted as a kill.

The denominator includes production Rust files and Rust build scripts. Embedded `#[cfg(test)]` modules still appear inside their production files. Test and example files are reported separately. Generated C parser/scanner data, external crate code and non-Rust utilities are outside the Rust instrumentation number. No dead production branches are omitted to make the percentage higher. LLVM branches are not MC/DC or a formal correctness proof. None of these checks measures token savings.

## Reproduce

Use the Rust compiler and matching bundled LLVM tools; tested with rustc 1.100.1, LLVM 23.1.5. The local Cargo cache must already contain the locked dependencies if building offline. Tests use disposable directories and never require a cloud project.

```sh
cargo test --locked --workspace
cargo build --locked -p spannercg --bin codeweave
python3 verification/quality/upstream_surface.py --help
python3 verification/quality/contracts.py target/debug/codeweave --output /tmp/contracts.json
python3 verification/service_smoke.py target/debug/codeweave
python3 verification/quality/paired_mcp.py /path/to/built-pinned-original target/debug/codeweave --adaptive
python3 verification/quality/framework_examples.py /path/to/built-pinned-original target/debug/codeweave
python3 verification/quality/framework_matrix.py /path/to/built-pinned-original --binary target/debug/codeweave --output /tmp/synthesis.json
rustup component add llvm-tools-preview
python3 verification/quality/coverage.py run --root "$PWD" --upstream /path/to/pinned-original \
  --work /absolute/new-test-directory --output /tmp/coverage.json --full-export /tmp/llvm.json
python3 verification/quality/gaps.py /tmp/llvm.json "$PWD" /tmp/gaps.json
python3 verification/quality/mutate.py --root "$PWD" --revision 26c6de5 --suite baseline \
  --work /absolute/new-scratch-clone --output /tmp/mutants.json
```

A sibling disposable clone is mandatory for mutations. History rewrites, a dirty destination and in-place mutation of the real working tree are rejected. Keep outputs generated by a candidate distinct from the original snapshots in [the previous report](../README.md).
