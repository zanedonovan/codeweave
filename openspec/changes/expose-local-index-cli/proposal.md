# Expose the local typed index catalog through the CLI

## Why

The published local SDK already provides exact source-free catalog selections and exact node-ID batches, including stored SCIP metadata. The previous ordinary CLI rejected a valid `inspect-index` request, while the existing SDK returned the requested metadata on real local archives. Coding agents can now query the existing SQLite snapshot directly without a custom helper, checkout, ranked search, or expanded remote tool catalog.

## What changes

- Add a local `codeweave inspect-index --db <archive> --repo <id> [--revision <expected-current>]` command. It accepts one bounded typed JSON request on stdin and returns one compact typed JSON result from the selected published revision.
- Delegate the six existing `LocalIndexRequest` operations unchanged to `ReadView::inspect_index`. Add a transport-only `nodesByIds` operation backed by the existing exact `ReadView::nodes_by_ids` API; preserve its metadata-only result and missing-ID behavior.
- Require explicit archive and repository selection, enforce request/encoded-output bounds before output, and refuse invalid, unindexed, mismatched-revision, or disallowed archives without writing graph data.

## Impact

This is an ordinary local CLI transport only: no new SQL, graph semantics, schema, derivation epoch, reindexing behavior, checkout access, or default MCP/HTTP registration. Focused native tests and direct comparison with the existing SDK confirm the local interface. No new original raw test credit or whole-graph parity is claimed.
