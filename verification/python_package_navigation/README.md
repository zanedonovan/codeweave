# Exact Python regular-package function navigation

The pinned original SpannerCG source (0be8aa41994daa80a3f2262bed4c6ff12dc4494b) explicitly describes Python package/file-derived qualifiers in src/mcp/tools.ts:5278–5293,5316–5327. The named symbol-lookup.test.ts suite at lines 10–20 documents Python packages, but its named executable qualifier cases concern Rust modules and dotted member names; this is a separate actual local Python fixture, not raw hosted test-body parity.

## Actual user-facing delta

Two ordinary Python packages each contain an indexed __init__.py, handlers.py with a top-level persist function and api.py with a real relative import and call. On the identical six files, the original shows pkg.handlers.persist and other.handlers.persist with the correct source bodies and callers; main204 returns an empty symbol result and callers/impact "symbol not found", despite having the exact bare/file-pinned declarations and their graph.

The compiled candidate restores all five missing qualified operations: both node queries, both caller queries and pkg impact. Its pkg result equals the main204 exact file-pinned node response; its caller edges exactly equal the pre-existing pinned node's graph (import line 1 and serve's call line 4). Existing bare ambiguity, missing qualifier, and pinned node JSON remain identical. No new graph edges, relation kinds, index derivation, database schema, search ranking or runtime import claims.

Fresh extended fixtures separately confirm an exact nested app package, indexed package-marker guards, an existing exact lexical class-method collision, line and file hints. The original sometimes selects a nested same-path suffix, reversed path order, unmarked namespace or unproved src layout, nested function, method without its class owner, or a wrong explicit file/line hint. The candidate intentionally abstains from these loose qualifiers. It preserves existing Session.request, outer.nested and the exact pkg::handlers::persist method; when explicitly pinned to the eligible real module file, package fallback selects that function only after the previous filtered exact lookup misses. Regular-package initializers, namespace modules, src-layout aliases and ambiguous/admitted competing modules or stubs are outside the first structural profile.

## Verification

- [main204-before.json](main204-before.json) is the original actual baseline saved before the executor reset, restored by its exact Library identity and verified SHA. It includes the pinned original and native MCP/CLI replies.
- [candidate-simple.json](candidate-simple.json), [candidate-guards.json](candidate-guards.json), [candidate-collision.json](candidate-collision.json) are fresh actual original/candidate receipts: 26 paired MCP requests, 25 CLI/MCP identical native parsed responses, two native file inventories, and 100 scoped checker assertions passed. The old extended raw receipts were lost; their historical observations are not substituted for raw before data.
- The focused actual Rust CLI suite passed 3/3 including exact package/caller navigation, duplicate declaration and exact qname/file/line controls, source-free marker drift and retraction, admitted module/package/stub competitors (explicit extension config and actual indexed inventory), and isolated repository markers. A compiled mutation disabling only the new fallback failed the expected one-node assertion (0 instead of 1), then pristine source restored with a fresh mtime, actual recompile and all 3 tests passing. The rebuilt binary is byte-identical to the frozen tested candidate. Independent final read-only review approved; strict OpenSpec 336/336 passed.
- [test-receipt.json](test-receipt.json) binds the actual before/candidate binaries, raw replies, focused tests and compiled mutation/restoration. No full workspace CI, global coverage, full parity or token-savings claim.

## Reproduce

On the exact original pin with its existing dist, and a compiled candidate:

    cargo test --locked -p spannercg --test qualified_python_lookup
    python3 probe.py CANDIDATE_BIN UPSTREAM/dist/bin/codegraph.js candidate-simple.json CANDIDATE_SHA
    python3 guards.py CANDIDATE_BIN UPSTREAM/dist/bin/codegraph.js candidate-guards.json CANDIDATE_SHA guard
    python3 guards.py CANDIDATE_BIN UPSTREAM/dist/bin/codegraph.js candidate-collision.json CANDIDATE_SHA collision
    python3 check.py main204-before.json candidate-simple.json candidate-guards.json candidate-collision.json

The contained fixtures are syntax-validated Python source, never executed. Probe scripts only build synthetic temporary local indexes and issue actual public JSON-RPC/CLI requests. Source reads stay within the explicitly retained indexed snapshot.
