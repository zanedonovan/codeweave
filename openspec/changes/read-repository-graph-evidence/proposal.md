## Why
The read API exposes caller/impact slices and only part of the reverse file graph. It cannot answer forward dependencies, containment context, cycles, per-node site metrics or unreferenced-candidate questions on one consistent local snapshot.

## What Changes
Add a budgeted source-free read model and native queries for these operations. Distinguish the versioned SQLite repository evidence from runtime reachability; do not broaden service authorization or assume a missing export flag means private.

## Capabilities
### Modified Capabilities
- graph-semantics: project and inspect a bounded, revision-pinned local graph.
