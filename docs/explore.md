# Explore: bounded graph context

`codeweave --db graph.db --repo app --json explore PaymentService refund` returns the ranked definitions, indexed source snippets (if retained), static edges between returned nodes, and the revisions they came from. Via MCP call `spannercg_explore` with `{"query":"PaymentService refund","repo":"app"}`.

An exact definition name in a multi-term query outranks a coincidental substring among the search candidates. The graph expands one step in each direction from up to eight leading hits. Static evidence is not a guarantee of runtime behavior. A query with no matching symbols can return an empty graph rather than an unrelated fallback.

| Indexed files in the selected repo | Default distinct files | Source-byte budget | Complete compact JSON byte ceiling |
|---:|---:|---:|---:|
| 0–149 | 4 | 13,000 | 19,500 |
| 150–499 | 5 | 18,000 | 25,000 |
| 500+ | 8 | 24,000 | 25,000 |

The ceiling counts the entire UTF-8 compact JSON payload, including escaping, identifiers, edges and revisions. It does **not** count pretty-printed CLI whitespace or the outer SDK/HTTP envelope. `maxFiles` can change the file limit (up to 50) but not the byte ceiling. The highest-ranked three nodes keep their bodies in preference to lower-ranked snippets. If necessary we remove complete trailing nodes, dangling edges and unused cross-repo revision citations rather than cutting serialized JSON. `truncated` signals omitted context. Narrow the query or request a chosen node for more detail; turning off source retention never causes a live filesystem fallback.

The upstream renderer emits Markdown, groups nearby source ranges by file and uses budgets in JavaScript characters. We return structured JSON; our byte ceilings, ranking and counts are not a byte-for-byte reproduction. The [paired probe](../verification/mcp/explore_probe.py) measures real tool replies from both programs on pinned public TypeScript files. It does not measure tokens, model quality, latency or billing.


## One measured comparison

Decoded UTF-8 bytes from one real MCP call per query over **nine identical TypeScript files** from the original project (482,193 source bytes). Both engines had indexed source, no SCIP input, and no remote graph service. This is a fixed probe set, not a population-level benchmark.

| Query | Original | Previous Rust | Capped Rust | Returned Rust nodes |
|---|---:|---:|---:|---:|
| `getExploreOutputBudget` | 15,948 | 10,581 | 10,606 | 3 |
| `GraphTraverser` | 11,984 | 42,925 | 18,660 | 28 |
| `sqlite-adapter.ts` | 13,648 | 46,230 | 15,160 | 25 |
| `batch-budget.ts runBatchWriteChunkWithRetry` | 11,848 | 38,190 | 19,269 | 23 |
| `store` | 15,493 | 40,560 | 19,466 | 28 |
| `unmatched_4ab7912a` | 11,471 | 377 | 402 | 0 |

The four named probes in the fixed run still returned the expected source marker and file. The ceiling reduced the large Rust replies but **did not make Rust uniformly smaller than upstream**; exact and no-match Rust replies grew by 25 bytes because of explicit budget metadata. These checks do not grade answer quality or prove the ranking is right for unseen queries. [Original vs previous Rust](../verification/mcp/explore-before-subset.json) · [original vs capped Rust](../verification/mcp/explore-after-subset.json).

The broader **27-file** probe is reported separately. [Previous Rust](../verification/mcp/explore-before-full.json) failed during indexing of a real upstream TypeScript file, so there is no previous-Rust response size for it. The [updated Rust and original](../verification/mcp/explore-after-full.json) both indexed all 27 files and returned responses on all six probes. Do not treat the small successful subset as the full corpus.
