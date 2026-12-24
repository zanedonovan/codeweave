# Expose local bounded graph navigation through the CLI

## Why

The existing local graph SDK implements bounded, revision-pinned static navigation, but its six traversal operations are exposed to verification helpers rather than an ordinary typed command. Coding agents should be able to follow exact indexed node identities and admitted graph relationships without a helper, checkout, ranked search, or remote tool grant. The previous ordinary CLI rejected a valid navigation request as an unknown command, with empty stdout.

## What changes

- Add a local `codeweave navigate-index --db <archive> --repo <id> [--revision <expected-current>]` command accepting one strict typed JSON request on stdin.
- Delegate `bfs`, `dfs`, `path`, `hierarchy`, `callGraph`, and `usages` to the existing `ReadView::local_graph` and `LocalGraph::navigate` APIs. Preserve the existing source-free result envelope, exact-ID behavior, graph normalization, evidence qualifiers, and partial/truncated signals.
- Require explicit existing archive, repository, and optional current-revision equality, with bounded complete compact JSON output. Retain all existing graph-load, traversal, and serialization limits.

## Impact

A small local CLI transport only: no new SQL, graph algorithm, extraction, schema, derivation epoch, indexing, repair, MCP/HTTP registration, or remote authority. The command was verified against the direct SDK on the same normally published local graph. All 135 focused native tests passed (122 library and 13 integration), and three selected compiling faults caused their exact named tests to fail before pristine restored passes. Prior helper-backed original cases are already credited; this change adds no original raw test credit or full parity or coverage claim.
