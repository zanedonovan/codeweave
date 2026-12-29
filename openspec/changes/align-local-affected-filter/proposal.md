## Why

The explicit bound-checkout CLI accepts the original documented filter "e2e/*.spec.ts" but currently matches only a root-relative glob. On identical local graphs of a nested package the pinned SpannerCG implementation returns additional reachable tests that the existing compatibility profile silently misses.

## What changes

- Port the ordinary custom-filter matcher of the pinned SpannerCG CLI only for explicit affected -p <bound-root>.
- Preserve native/archive glob matching, default test-name classification, graph traversal, truncation, revision envelope, existing checkout authorization and source-free execution.
- Document and test the original unanchored regex behavior and its wildcard/quantifier caveats; do not claim full JavaScript regex-engine parity.

## Capabilities

- **cli-mcp**: explicit local compatibility profile, custom affected-test filter.

## Impact

Query-only change. No graph derivation, database schema, reindex requirement, dependency addition, MCP/API parameter, checkout source reads, or global ranking changes.
