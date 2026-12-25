## Context

The P46 comparison used the exact published source tree `82a1e29bb0b01f2549d09cb95ad241ec698da874` (public `aacdc80ba633f39472b23dfdffed4caf03ee40e4`), upstream `0be8aa41994daa80a3f2262bed4c6ff12dc4494b`, and 19 unchanged original declarations. The reference passed 19/19 with 47 executed assertion sites. Native JSON without/with retention passed 5/19 and 6/19 (25 calls each); explicit Markdown without/with retention passed 10/19 and 17/19 (36 and 46 calls). All native lanes used the full tool catalog. The independently accepted private P46 terminal and comparison evidence have SHA-256 `fc4f12352c242226046d0e9a6160466f3dd8bf400acc3a4c2b09356f59bdcf00` and `e5e6b09fac9089f01030faa2f1e6512f7277f719ee4e9edbc696378fa6c3563a`.

The retained Markdown lane leaves two failures. L76's first assertion fails because the existing renderer prints the count separately from `src/b.ts`, after source. L66 expects unfenced code; Codeweave deliberately uses complete numbered fences. Do not remove those fences to satisfy a reference-specific presentation test.

## Decisions

1. Use the existing pure file renderer. `core/query.rs` returns at most 64 local dependent paths with an explicit truncation flag; the graph query's scope and static meaning remain unchanged. Deduplicate in retrieval order as before. Do not run another query, infer transitive impact, imply runtime calls or read from the checkout.
2. Place the bounded summary immediately after the existing snapshot and file heading, before source or its disposition. Reserve the existing space for dependency metadata; decide the rendered count after source and symbol budgeting. An insertion offset or equivalent assembly avoids making the new ordering consume source capacity. The 128 KiB node ceiling and existing source priorities remain unchanged.
3. For exactly one distinct path and an explicit false truncation flag, use a compact summary such as `Indexed static dependency: used by 1 file: src/b.ts` when the entire path is safe and the heading fits the existing bounded metadata reservation. A conservative raw-path exception can allow at most 128 ASCII bytes, with slash-separated nonempty segments starting and ending alphanumerically and only interior alphanumerics or dots; no dot segments, injected markup, whitespace, control characters or URLs. Other compact paths may use existing safe code-span rendering where the whole escaped path fits. Do not duplicate the path in trailing dependency rows. The example is an output shape, not a hardcoded fixture path.
4. Otherwise preserve ordered, whole, escaped dependency rows after the body, preceded by the static summary at the heading. Use exact counts only when the typed result is explicitly complete and all distinct rows are shown. Prefix incomplete counts with a lower-bound indication when retrieval or rendering truncated the list. If no rows fit, describe the incomplete/omitted evidence rather than claiming exact zero. A missing or malformed truncation flag cannot establish completeness for singleton or exact-count formatting. Never truncate a path mid-row or expose raw Markdown-active/control characters to obtain a match.
5. Keep numbered fences, clipping, pagination, absent/withheld source, past-end handling, symbols-only behavior, snapshot citations and source-selection checks untouched. The file renderer is independent of the transport, so CLI and official MCP receive the same explicit presentation. Changing the graph response to include formatted paths would contaminate typed JSON and duplicating query/formatting logic in the transport would create divergent authority; neither is needed.

## Verification

Record the old and new exact source, tree, product binary and upstream declaration identities. Replay unchanged L76 and L66 via the actual original and native indexed surfaces and preserve separate JSON/no-retention/retained Markdown outcomes. L76 must reach and pass both original expectations only for retained Markdown; no-retention must not acquire source merely because the header passes. L66's no-fence difference stays explicit. A full P46 replay should compare all 19 existing identities and reached assertion sites; if only targeted replay is possible, report only those identities and leave the other 17 unverified. Keep the denominator unchanged and do not infer a default or aggregate gain.

Use real two-file indexes in default/explicit CLI and official MCP controls to prove unchanged typed JSON, retained source and no-retention absence. Add renderer controls for order, deduplication, complete and incomplete counts, safe/hostile/long paths, full bounded rows, near-ceiling source priority and unchanged source dispositions. Compile a selected mutation that moves the summary after the source or allows an incomplete singleton to be represented as exact; require a named test failure with the mutant and a clean restored-source pass. The independent read-only review must inspect the source and evidence before acceptance.

## Acceptance

The candidate renderer was tested at `1dbc76c4dedf9e0ab8a2ca83a8b7a62eaddcd078` (tree `f3461147f2f9839efbc845fef89fe2c7feadcb65`). The locked CLI library renderer suite passed 23/23 tests. Moving the dependency header below source was a compiling mutation: `file_dependency_header_precedes_source_and_deduplicates_singleton` failed against the mutant and passed after restoring the original source and byte-identical test binary. Independent read-only review accepted the implementation and execution evidence.

The 19 unchanged original declarations were replayed on the pinned reference and compiled native binary. Each cell reports passed declarations / executed assertions; all five lanes executed 19 declarations with the full native tool catalog where applicable.

| Mode | P46 | P47 |
| --- | ---: | ---: |
| Reference | 19 / 47 | 19 / 47 |
| JSON, no retention | 5 / 25 | 5 / 25 |
| JSON, retained | 6 / 25 | 6 / 25 |
| Markdown, no retention | 10 / 36 | 10 / 37 |
| Markdown, retained | 17 / 46 | 18 / 47 |

L76 now reaches both assertions in retained Markdown. Without retention only the header assertion is repaired; source remains unavailable. L66 still differs because the renderer intentionally uses numbered fences. Neither change adds a denominator row or earns aggregate default-mode parity credit.

Direct controls built four fresh indexes from the same two TypeScript files (old/new, retained/no-retention), using `--repo r`, `index --store-source` or `--no-store-source`, and `node --file src/a.ts --json` or `--markdown`. Eight official stdio MCP servers exercised `initialize`, `tools/list` and `spannercg_node` in JSON and explicit Markdown. Old/new CLI JSON stdout and MCP typed content matched exactly for each retention mode, with no excluded fields. CLI and MCP rendered identical Markdown within each configuration. No-retention did not reveal source; retained source and fences remained intact.

Execution evidence (SHA-256): focused tests `b2ea05c43b298db4ecb7da861ac961e7fd7fd81df71a9f122b8472bc6414e7d5`; mutation and restoration `b59a4b3215260313cd35ab9342043883a0105893ebfaa458ae5e56d48fcb9c41`; original comparison `1fc8fda79140088d11fcca8dacb0063910a95e9435ac034048874f2a1dd8cd46`; direct controls `6140f9e73c2413639ba3bf8518bf38fbc3faefe9dcf01bb157b287efcb63d11c`. Draft strict OpenSpec validated all 176 items; rerun strict validation on the final documentation before publication. This focused acceptance does not claim a fresh whole-workspace run or full coverage.
