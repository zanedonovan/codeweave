# Structured symbol search and explore

The Rust primitive implements the pinned parser's canonical 22 node kinds and 42 languages; the native search grammar additionally recognizes `native_registration_site`. Imported custom snapshot kinds can be queried by the explicit `kind` argument. An unrecognized **inline** kind/language stays free text, not an accidental SQL constraint. Quoting groups whitespace and is unescaped, matching the source grammar. The public 4,096-byte limit and 32 alternatives per field are explicit: no silent partial filter. Distinct fields (including an explicitly provided kind argument) intersect; alternatives within each inline field form a union. SQLite's built-in text comparisons for these filters are ASCII case insensitive; this is not full Unicode folding. Literal source content search is a different API.

Exact symbol/qualified identity precedes FTS, then substring, then fuzzy only if the other stages are empty. Within a stage deterministic generated-file ranking is applied **before** limiting, including limit 1. Fuzzy ranks distance first, then generated status and stable location. It only attempts an alphabetic-led single identifier of 3–64 UTF-16 code units, with budget 1 for 3–4 and 2 otherwise. The scoped candidate set is at most 2,048 lexicographically first distinct names of up to 66 code points; this is not globally complete spell correction or a bound on SQLite's page reads. The metric is ordinary case-sensitive bounded Levenshtein on code units; the retrieval stage lowercases first. Rust returns budget+1 for any larger answer: the original implementation sometimes returns a larger out-of-band value. The pass/fail decision is the same. Arity stripping in explore is a search hint, not proof of an overload. Rewrites only whole whitespace-delimited tokens, not arbitrary punctuation, quotes, paths or URL segments.

* `original_bodies.py <pinned-upstream> <query_syntax-example> <out.json>`: 43 real original bodies on the source checkout. 26 byte-identical compatible bodies call actual Rust primitives with a JSON-only bridge. The 17 native-null renderer rows remain source-only checks. AST declaration lines + static expect-site counts are not dynamic assertion totals. Build the production bridge with `cargo build -p cg-core --locked --example query_syntax`.
* `explore_public.py <pinned-upstream> <codeweave> <out.json>`: execute the pinned original six-file fixture writer; index and call the actual Rust MCP server, then verify every numbered excerpt against the original file/line; also exercise an independent wrong-module decoy, typo with scope, and disabled source retention. Rust returns structured JSON nested in a text content block, not upstream Markdown. A content-block byte count is not total transport traffic, tokens, savings or model quality.
* `cargo test --locked -p cg-core --test contract_boundaries` checks the real local database including its read-only reopening. `cargo test --locked -p cg-core --lib explore_budget` checks the exact tier boundaries and JSON escaping/truncation/endpoint closure.

## Seven original end-to-end rendering behaviors

|Original behavior|Real native counterpart, not a byte-identical Markdown test|
|---|---|
|Small output cap|Measure actual compact MCP text UTF-8 bytes against the native 19,500-byte ceiling. Upstream counts JavaScript characters.|
|No small-project meta prose|Not applicable to JSON sections; do not score absence of unrelated English text as a pass.|
|Structural relationship section or source|Require real retained source and nonempty edges with both endpoints present.|
|Default cat-n source lines|Verify every returned snippet line prefix and contents against the indexed file, including start/end coordinates.|
|Disable line numbers via environment|Not implemented by native; its indexed snippets remain numbered.|
|Language-neutral gap markers|Native truncation uses structured flags/reasons instead of inserting omission comments. Check actual retained source provenance; there is no Markdown omission-marker parity claim.|
|Whole-file class does not hide methods|Require genuine method return statements from the class body, not the class or method names in metadata.|

One inherent spelling ambiguity remains: a bare `init/2` might mean a filename ending in a numeric segment, rather than Erlang arity. Use `path:init/2` or quote that spelling to search for a literal path. An ordinary multi-segment path is left unchanged.


`mutate.py <repository> <revision> <out.json>` archives the immutable source into a private workspace, builds an isolated test target, and mutates one guard per run. Compiles without a failed named assertion never count as a kill. Original standalone integration controls caught five of six; adding a case-only Unicode-matrix input caught six of six at a437253. See both receipts. This is intentionally a small fault set, not a global mutation score.
