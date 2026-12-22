# Frozen phase 7: parity and test evidence

**341/341 locked Linux workspace tests passed, with none ignored. The bounded public-project acceptance passes; full parity and the 100% Rust coverage gate do not.** No token or speed benchmark ran.

[Manifest](manifest.json): clean product `1d543ae6abe3919c5211a58a3115db1b43c10442`; executable SHA-256 `b92ac48c482c58c99d8243657877ef37ff0afd6c00783fc81ab68ed316c53a54`. Upstream `0be8aa4`, local SQLite; no Google service. Evidence-only runners frozen at `c8ca6d6`, including [policy](additional-source-controls.json) `71358349…`. Runtime source was unchanged between these two checkouts. Cloud setup/IAM and a TypeScript import-compatible API are not promised by this port. Unknown or untested local behavior is not exempt.

### Which upstream tests actually ran?

- **144 distinct original Vitest bodies** execute unchanged and pass on both engines. [14](portable-bodies.json) use a CLI/SQLite-backed adapter for corpus selection and config in four suites, including the formerly failing Android resource example. [130](extraction-bodies.json) use a different verified helper calling Rust extraction/detection APIs in two suites, including all 17 MyBatis/iBatis cases. These 130 are not CLI, resolver, deployment or operating-system tests. No skipped bodies count as passes.
- [Inventory](vitest-inventory.json): **443/2,915** pinned static declaration sites across 48/227 files link to at least one paired observation; 2,472 have no case-linked evidence here. Among the 130 source-local bodies, 82 already had a parser projection, so they add only 48 newly linked sites. An input or graph projection is not a pass of every assertion in its original test. Dynamic or parameterized declarations are not individual runtime rows.
- [Eight transcribed CLI scenarios](cli-assertions.json) are separate: original 8/8, native default 2/8, [explicit local checkout](cli-explicit.json) 8/8. No unauthorized checkout fallback was enabled.
- [14/14 OpenSpec items](openspec.json) validate (eight capabilities, six active changes); this checks specification consistency, not product completion.

### Compare behavior on the same input

| Acceptance | Result |
|---|---|
| [45 synthesis](synthesis-all-static.json), [22 framework](framework-integrations.json), [14 application projects](native-and-app.json) | Both products indexed all 81. Exact pairs: synthesis 72/75; framework cross-file 35/42, tagged 5/9, route 4/4; app cross-file 15/25, tagged 5/14, route 1/1. Domains overlap. Against the previous binary, [one newly matched labelled pair, none lost](witness-delta.json): `logout → SET_TOKEN`. |
| [Source truth](source-truth.json) | Raw reproduction and adjudicated gate both fail. Three previous controlled omissions plus five individually verified new ones were accepted; those five are a policy clarification, **not five new feature matches**. Sixteen remaining domain conditions represent [12 distinct pairs in eight projects](residual-pairs.json): six wrong direct-call labels, three insufficient bindings, two typed navigation links instead of direct calls, one contradicted callback identity. The ledger records site, range and source evidence; these are not automatic waivers. |
| [Vuex evidence](vuex.json) | Real Vuex 4.1.0 in an explicit app registers the literal store: normal commit reaches the namespaced mutation; spreading a root option reaches the root mutation instead. The port now recovers the first logical relation without asserting the second targets the local mutation. |
| [React navigation](jsx.json) and [RN events](rn-events.json) | The HOC and router navigation is visible in callers and impact through typed render references, not invented execution; 17 targeted controls pass. String-only event literals do not prove direct native→JS calls. An explicitly registered emitter/subscription receives a scoped potential relationship; removing registration retracts it. No device delivery was executed. |
| [Real public project](public-graph.json) | Same unmodified Git checkout `f8a0bbf`: 1,055 tracked files, 493 indexed by each; a 25-file scoped copy, 20 indexed by each. Both required imported walk sites, source-grounded test impact and string-method decoy pass in both scopes. Affected file lists: 43 original versus 32 Rust full, seven each scoped. Full cross-file call site overlap 663/6,619 reference; scoped 14/209. Not ground-truth recall. |
| [Declaration change, not hidden](public-declaration-delta.json) | Full public tree shares 8,021 natural declarations (was 8,023). Two constants remain present with identical names and spans. Their source uses `React.memo(ImportedComponent)` with undeclared argument, or an unbound `styled` factory; the port no longer calls them verified components. The same fixture in the [48-file corpus](polyglot.json) gives 1,291/1,293 shared spans; 1,581 shared edge sites, 236 original-only, 28 Rust-only. All ten hand-labelled positive symbol pairs, none of five negative pairs. |
| [Actual CLI and MCP; edit, sync, fresh rebuild](public-sync.json) | Both engines' real client queries pass before and after the edit. The complete normalized file/symbol/edge multisets after sync equal their own independent fresh rebuild. Cross-engine multiset equality is not claimed. |

### Coverage: below target

| Instrumented Rust | Workspace only (lines; branches) | Workspace + external exercises (lines; branches) |
|---|---|---|
| First-party, excluding five separately reported test-only modules | 23,207/25,033; 6,969/9,200 | **23,383/25,033; 7,125/9,200** |
| Original-derived kernel | 15,270/17,277; 4,295/6,158 | 15,321/17,277; 4,348/6,158 |

[Workspace](coverage-workspace.json) · [combined](coverage-workspace-and-external.json) · [external production executable only](coverage-runtime-binary.json) · [locations still uncovered](uncovered.json).
First-party combined still misses **1,650 lines and 2,075 branch outcomes**. Generated C grammars, dependencies and non-Rust utilities are outside these denominators. Five tracked Rust files have no instrumentable export; see manifest. Embedded unit-test code is retained in the workspace grouping. The external source-local helper is **not** counted in CLI LLVM coverage.

To reproduce, build the locked product in an isolated target; run `verification/quality/run_reference.py`, followed by `run_source_truth.py` on those raw outputs, then `public_graph.py --strict` and `public_sync.py` against the pinned public checkout. Replay the two separate sets of unchanged bodies with `verification/portable_bodies/run.py --strict` and `verification/extraction_bodies/run_extraction.py --strict` (the latter takes a separately built `portable_body_probe` example). Each runner's help defines its path arguments. Selected mutation receipts are recorded separately; unchanged reference observations do not establish exhaustive equivalence.
