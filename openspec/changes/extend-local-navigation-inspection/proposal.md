# Extend local navigation with existing graph inspection

## Why

The local graph already supports context, containment, file-dependency and diagnostic inspection, but neither public `navigate-index` nor its explicit stdio MCP grant exposes those operations. Agents otherwise need multiple calls or the private verification helper for this bounded metadata.

## What changes

- Add eight strict request variants to the existing shared CLI/MCP navigation adapter: `context`, `ancestors`, `children`, `dependencies`, `dependents`, `cycles`, `unreferenced`, `metrics`.
- Delegate to the existing `LocalGraph::inspect` on the same held publication, preserving its result, limits and failure semantics.
- Advertise the expanded typed schema only through the existing explicitly enabled local stdio navigation tool.

The six previous navigation operations, ordinary catalog, HTTP/connect permissions, archive authority, graph semantics, schema and derivation epoch remain unchanged. The private helper's existing passing cases are not new original-parity credit.

## Impact

CLI/MCP typed input, existing graph navigation dispatch, scoped regression tests and public local navigation documentation. No new graph algorithm, SQL query, source retrieval or runtime inference.
