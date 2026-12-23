## Context

A 3,200-byte per-symbol ceiling does not bound repeated presentation of one indexed file. A result-file count must not count gathered but omitted hits, nor imply that every returned file was readable.

## Decisions

Retain separate scoped limits: 3,200 bytes per symbol, 4,800/6,400/8,000 UTF-8 bytes of numbered bodies across one (repo, path) at the existing <150 / <500 / larger tiers, and the unchanged complete compact-JSON and global source ceilings. Repeated or overlapping charged text still consumes bytes. This is not a line deduplicator. Keep node identity when its file allowance is exhausted. Classify file/import nodes separately from declarations. Recompute final counts from surviving nodes and nonempty shown text; do not treat signatures or placeholders as source. Avoid caching or leaking raw content. Public graph relationships require existing typed edges: no inference from file names or signatures.

## Non-goals

No token-cost estimate, UTF-16 renderer emulation, fabricated Markdown, call-budget recommendation, Redux name heuristic or change to retention/checkout fallback.

For the existing `redux-thunk` publisher only, persist the exact non-null heuristic call-shaped site as a dispatch qualifier during publication and return it through existing graph reads. It documents the static dispatch expression, not a runtime call. A legacy read-only archive cannot supply this new qualifier until republished; never infer it from a name or constant declaration.

The separate local `context` command still uses its explicitly requested block and byte options; this change does not alter that contract. A stored `calls` row plus a Redux dispatch qualifier is a source-derived graph relation, not evidence that the callback ran.
