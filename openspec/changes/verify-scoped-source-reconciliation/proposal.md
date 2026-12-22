## Why
A developer can save one module while unrelated buffers contain invalid work. Whole-checkout sync is not an implementation of path-selective publication; a source-backed unresolved import is not an interrupted index.

## What Changes
- Expose explicit selective sync for certified, source-free ordinary JS/TS snapshots and fail closed for opaque inputs.
- Derive constructor-receiver and export bindings from stored structured evidence; expose attempted vs unresolved status.
- Replay the remaining original sync bodies, retaining failures caused by unjustified cross-module global lookup.
## Capabilities
### Modified Capabilities
- graph-storage: selective, atomic updates and exact pending count.
- graph-semantics: ordinary ESM constructor receiver evidence.
- quality-parity: compare unchanged vs corrected source controls.
## Impact
Local Rust CLI/indexer and its SQLite-backed published facts. Full sync, watcher and external services are separate.
