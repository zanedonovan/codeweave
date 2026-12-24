# Explore: bounded graph context

`codeweave --db graph.db --repo app --json explore PaymentService refund` returns the ranked definitions, indexed source snippets (if retained), static edges between returned nodes, and the revisions they came from. Via MCP call `spannercg_explore` with `{"query":"PaymentService refund","repo":"app"}`.

An exact definition name in a multi-term query outranks a coincidental substring among the search candidates. The graph expands one step in each direction from up to eight leading hits. Static evidence is not a guarantee of runtime behavior. A query with no matching symbols can return an empty graph rather than an unrelated fallback.

| Indexed files in the selected repo | Default distinct files | Source bytes per (repo, file) | Total source bytes | Complete compact JSON byte ceiling |
|---:|---:|---:|---:|---:|
| 0–149 | 4 | 4,800 | 13,000 | 19,500 |
| 150–499 | 5 | 6,400 | 18,000 | 25,000 |
| 500+ | 8 | 8,000 | 24,000 | 25,000 |

The ceiling counts the entire UTF-8 compact JSON payload, including escaping, identifiers, edges and revisions. It does **not** count pretty-printed CLI whitespace or the outer SDK/HTTP envelope. `maxFiles` can change the file limit (up to 50) but not the byte ceiling. The highest-ranked three nodes keep their bodies in preference to lower-ranked snippets. If necessary we remove complete trailing nodes, dangling edges and unused cross-repo revision citations rather than cutting serialized JSON. `truncated` signals omitted context. Narrow the query or request a chosen node for more detail; turning off source retention never causes a live filesystem fallback.

Read `counts.nodes` for returned node identities, `counts.declarations` for named declaration kinds, `counts.files` for distinct returned repository/path pairs, and `counts.filesWithSource` for those with nonempty displayed bodies. A path-only node, an import/export, a route or an unverified registration site is not counted as a declaration. Counts include neither omitted search candidates nor removed snippets. Signatures can remain even when a file no longer contributes source.

`fileSourceByteBudget` applies to the combined numbered UTF-8 snippets from one indexed file; overlapping lines still spend bytes when repeated. No single snippet exceeds 3,200 bytes. `sourceBytes` counts only displayed numbered text, not the surrounding JSON. The separate `context` command still uses its own block limits.

When a Redux Toolkit thunk dispatch is backed by an indexed publisher site, the call-shaped graph row carries `semantics: "redux-thunk-dispatch"` and the source coordinates. It does not assert runtime execution. Older archives opened read-only cannot supply this qualifier until republished; an unqualified heuristic row is not proof of a direct call.

The upstream renderer emits Markdown, groups nearby source ranges by file and uses budgets in JavaScript characters. We return structured JSON by default; our byte ceilings, ranking and counts are not a byte-for-byte reproduction. The [paired probe](../verification/mcp/explore_probe.py) measures real tool replies from both programs on pinned public TypeScript files. It does not measure tokens, model quality, latency or billing.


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


## Optional Markdown

```sh
codeweave --db graph.sqlite --repo app explore request --markdown
codeweave --db graph.sqlite --repo app node --file src/request.ts --offset 10 --limit 40 --markdown
codeweave --db graph.sqlite --repo app node request --include-code --markdown
```

The renderer uses the same held indexed query result, including revisions and source availability. File windows remain one-based and numbered; Markdown is not a new source grant. For `explore` alone, set `SPANNERCG_EXPLORE_LINENUMS=0` to omit numeric prefixes. `--markdown` and `--json` are mutually exclusive, as are node `--markdown` and the explicitly verified checkout `--path` compatibility mode.

The rendered reply has the same total byte ceiling as `explore` independently of the already bounded source snippets. It may omit whole lower-priority file groups or relationships and reports displayed source-backed symbols separately from metadata entries. Node output is capped at 128 KiB. File windows and snippets are literal fenced content; controls and metadata markup are neutralized. Source not retained or protected by configuration policy stays unavailable. Static qualified dispatch relations do not establish runtime execution. Use JSON for the complete typed relationship and query evidence.
