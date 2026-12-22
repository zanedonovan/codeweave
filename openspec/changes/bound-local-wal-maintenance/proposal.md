## Why

A writer killed before SQLite closes its connection can leave a large committed WAL on disk. A native archive must retain committed data without turning every MCP read into a maintenance operation or hanging on an active reader.

## What changes

Checkpoint an oversized WAL only on validated, writable local archives. Add bounded explicit checkpoint helpers for embedders and maintenance diagnostics. Observe the actual pinned WAL helper and crash-recovery tests; no Spanner or remote maintenance API.
