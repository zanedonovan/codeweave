## Why
Read-only Git metadata and immutable commit materialization have byte bounds but currently unbounded pipe and exit waits. A local stalled process must not freeze indexing or create misleading clean-state evidence.

## What Changes
Use bounded owned Git subprocess plumbing for metadata observations and immutable commit materialization. Share an absolute deadline across each operation and preserve existing byte/count/path bounds.

## Capabilities
- Modified: cli-mcp
- Modified: graph-storage

## Impact
Local Unix Git only, without new network, filters, hooks, checkout, user process supervision or remote authority. No claim of bounding arbitrary filesystem/device stalls outside Git subprocess plumbing.
