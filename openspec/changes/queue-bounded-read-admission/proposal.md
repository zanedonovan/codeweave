## Why
Concurrent coding agents currently receive an immediate busy response when all eight read slots are occupied. A bounded waiting option helps brief bursts without increasing active work or access.
## What Changes
Add an explicit `--queue-reads` opt-in for local stdio, HTTP and the authenticated bridge. Keep the existing fail-fast default, active limits and tool grants. Each configured stage permits eight pending waiters and at most one second of waiting.
## Capabilities
- Modified: cli-mcp
## Impact
Read admission only. No automatic retries, writer lifecycle changes, authentication changes or upstream JavaScript fake-worker ABI claim.
