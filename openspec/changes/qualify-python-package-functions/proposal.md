## Why

Pinned SpannerCG documents module-qualified symbols, including ordinary Python __init__.py packages. Actual original MCP resolves pkg.handlers.persist to its source and caller trail; main204 returns no definition, callers or impact even though the exact function and its call graph are already indexed. Same-name functions in different packages require qualification rather than a global name guess.

## What changes

Add a bounded source-free Python regular-package fallback to the existing common symbol definition lookup only after existing exact ID/name/declared qualified-name and suffix qualified-name lookup misses. Preserve explicit file/line filters, native ambiguity, all graph relationships and read authority. Reject unproved source roots and incomplete or competing indexed package/module/stub candidates.

## Impact

Query-only CLI/MCP symbol navigation. No graph derivation, database schema, indexing, source retention, global search, Explore, runtime import or compiler parity change.
