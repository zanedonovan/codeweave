# Design: extend the existing local navigation adapter

The six-operation contracts in `expose-local-navigation-cli` and `expose-opt-in-local-mcp-navigation` remain the authority for selection, bounds and transport. This change supersedes only their enumerated operation set, adding eight inspection variants; it does not replace the grant or expand the underlying graph.

## Wire and dispatch

One strict shared request model serves both transports. Admit only fields belonging to the operation, without arbitrary inspection arguments.

| Operation | Fields beyond operation |
| --- | --- |
| context, ancestors, children, metrics | required exact nonblank, control-free node `id`, at most 4096 UTF-8 bytes |
| dependencies, dependents | required exact repository-relative `path`, nonblank/control-free text, at most 4096 UTF-8 bytes; no absolute path, colon, backslash, empty, dot or parent segments, or normalization fallback |
| cycles | none |
| unreferenced | optional `kinds`, maximum 64 nonempty control-free strings of at most 128 UTF-8 bytes; omission means function/method/class, explicit empty array remains empty |

Reject unknown, missing required, wrong-type or null fields. CLI encoded input retains duplicate decoded-key rejection; MCP receives an already decoded arguments map and cannot detect duplicates lost before the adapter. Discovery describes the exact branch shapes, not a generic object or caller-selected authority.

Route the eight variants to existing `LocalGraph::inspect`; retain the six existing `navigate` results. Do not prescribe new SDK semantics: missing nodes/files and malformed containment remain errors; dependencies are the existing file projection; cycles are bounded back-edge witnesses, not exhaustive elementary cycles; unreferenced means explicitly non-exported with no indexed non-containment incoming edge, not dead code; metrics count admitted graph edges, not runtime calls. Preserve exact SDK result fields, ordering, partial and truncation markers. No source body or arbitrary metadata retrieval.

## Publication, transport and limits

Keep one held, explicitly selected, existing archive and published repository. CLI optional `--revision` is an expected current revision, not historical retrieval. MCP requires exact `atRevision` with `request`; no alternate repo, checkout or DB in arguments. Reuse the same held read view and existing bounded cancellation/admission path. Preserve the 2 MiB input and 512 KiB complete compact output caps, and every existing SDK graph/load/result guard. Never turn a refusal into a partial success.

The existing local stdio flag is the only grant; normal/default/all/adaptive catalog, installer, HTTP, connect forwarding and worktree restrictions do not change. No graph publication, source reads or writes are added.

## Acceptance

Use a normal source-free multi-file private fixture. Compare each of the eight public results, through CLI and real official stdio MCP, against the independently invoked existing graph SDK inspection. Verify old public request refusal, exact shape and default/empty kinds distinction, missing identities, stale and absent authority, malformed transport input, bounded complete replies, partial/cycle/truncation evidence, cancellation discipline and unchanged non-opt-in discovery/refusal. Preserve existing six-operation behavior. A selected compiling mutation must fail its matching named regression, then pass after pristine restoration. Existing original helper results receive no new credit.

### Recorded Linux acceptance

The previous ordinary CLI refuses all eight new operation tags with empty stdout, and actual opt-in raw stdio exposes six branches and rejects the same requests. The existing BFS query succeeds on the normal authored two-file TypeScript cycle. The exact candidate passes 41 library and seven native integration tests, including independent direct `LocalGraph::inspect` oracle equality across the CLI and official Rust rmcp initialized duplex, source-free moved checkout, exact kinds, partial and 128-witness truncation controls, bounded errors and existing cancellation. Ten actual external CLI queries (eight operations plus explicit empty and explicit function filters) on the same old published SQLite revision match all ten actual opted-in real-stdio queries using the installed official Python MCP client 1.29.0. Default/all/adaptive stdio, loopback HTTP and connect deny the added tool; their existing catalog sizes stay unchanged. The SQLite main and authored source bytes stay unchanged. Forcing empty kinds in the runtime dispatcher while leaving discovery untouched compiles and fails the exact independent-oracle assertion; restoration passes that named test. No new historical original-case credit.
