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
