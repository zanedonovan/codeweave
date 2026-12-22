## Why

Prove local watcher and archive behavior at the same boundaries as the reference. Existing synthetic notifications and graph tests do not establish that a real edit reaches a long-running process, or what a competing SQLite reader observes.

## What changes

Honor explicit watch policies on macOS/Linux before opening the database. Diagnose the actual archive engine and effective per-connection settings. Replay 20 unchanged upstream tests; preserve a literal Node-backend mismatch rather than impersonating it.

## Capabilities

- Modified: cli-mcp, graph-storage, quality-parity. No cloud backend or JavaScript API.
